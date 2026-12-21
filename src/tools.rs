//! The game for the other tools (the VS Code extension's Test Map, the MCP
//! server), which look for a program `wc3-run`: the launcher has it inside
//! itself (`wc3-launcher run <folder> [arguments]`: what wc3-run does, with
//! the launcher's settings: the game's options, its graphics), and where
//! the launcher is (an AppImage, an .app) nobody else knows. So at start it
//! leaves a script named `wc3-run` where they look (wc3-rs `find_wc3_run`):
//! `~/.local/share/wc3/wc3-run`, macOS `~/Library/Application
//! Support/wc3/wc3-run`, which calls it.

use std::path::Path;

/// The script's second line: how ours is known (a developer's link or
/// build there is never touched).
const MARK: &str = "# Written by wc3-launcher: the game run by it, with its settings.";

/// Is `file` the launcher's script (not wc3-run itself)?
pub fn is_ours(file: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 80];
    let n = std::fs::File::open(file).and_then(|mut f| f.read(&mut head)).unwrap_or(0);
    head[..n].windows(MARK.len()).any(|w| w == MARK.as_bytes())
}

/// The script's text for the launcher at `launcher`. An AppImage mounts
/// itself with FUSE, by `fusermount` (or `fusermount3`) on the PATH; where
/// there's none (VS Code's Flatpak: not in its sandbox) it can't, and its
/// runtime extracts it and runs that instead when told
/// (`APPIMAGE_EXTRACT_AND_RUN=1`; the caller's own value kept).
#[cfg(unix)]
fn script(launcher: &Path, appimage: bool) -> String {
    let path = launcher.to_string_lossy().replace('\'', r"'\''");
    let extract = if appimage { "command -v fusermount >/dev/null 2>&1 || command -v fusermount3 >/dev/null 2>&1 || export APPIMAGE_EXTRACT_AND_RUN=\"${APPIMAGE_EXTRACT_AND_RUN:-1}\"\n" } else { "" };
    format!("#!/bin/sh\n{MARK}\nlauncher='{path}'\n[ -x \"$launcher\" ] || {{ echo \"wc3-run: the launcher isn't at $launcher any more: start it once where it is now\" >&2; exit 127; }}\n{extract}exec \"$launcher\" run \"$@\"\n")
}

/// Puts the script at `file`, unless something not ours is there.
#[cfg(unix)]
fn put(file: &Path, launcher: &Path, appimage: bool) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let text = script(launcher, appimage);
    let there = std::fs::symlink_metadata(file);
    if there.as_ref().is_ok_and(|m| !m.is_file() || !is_ours(file)) || std::fs::read(file).is_ok_and(|t| t == text.as_bytes()) {
        return Ok(());
    }
    std::fs::create_dir_all(file.parent().unwrap_or(Path::new(".")))?;
    // Beside, then in its place: a game being started reads a whole one.
    let new = file.with_extension("new");
    std::fs::write(&new, text)?;
    std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755))?;
    std::fs::rename(&new, file)
}

/// At start: the script where the tools look. Not by a developer's build
/// (cargo's `release/`, `debug/`), nor with a test's settings. Windows needs none: the game runs itself.
#[cfg(unix)]
pub fn install() {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()).map(std::path::PathBuf::from) else { return };
    // macOS runs an app just downloaded from a place made for that run.
    if std::env::var_os("WC3_LAUNCHER_SETTINGS").is_some() || exe.parent().is_some_and(|d| d.ends_with("release") || d.ends_with("debug")) || exe.to_string_lossy().contains("/AppTranslocation/") {
        return;
    }
    // An AppImage by its own file: its mount is made anew each run.
    let image = std::env::var_os("APPIMAGE").map(std::path::PathBuf::from).filter(|p| p.is_file());
    let appimage = image.is_some();
    let launcher = image.unwrap_or(exe);
    let file = home.join(if cfg!(target_os = "macos") { "Library/Application Support/wc3" } else { ".local/share/wc3" }).join("wc3-run");
    if let Err(e) = put(&file, &launcher, appimage) {
        eprintln!("wc3-launcher: {} not written: {e}", file.display());
    }
}

#[cfg(windows)]
pub fn install() {}

/// `wc3-launcher run <folder> [arguments]`: the game in this process, as
/// wc3-run's own `main` runs it, with the launcher's settings (a variable
/// the caller set stays the caller's). It ends as the game does.
/// [`crate::other_run`] instead when there's one.
pub fn run(args: &[String]) -> i32 {
    let Some(folder) = args.first() else {
        eprintln!("usage: wc3-launcher run <the game's folder, or its War3.exe> [the game's arguments]");
        return 2;
    };
    for (k, v) in crate::game_env(Vec::new()) {
        if std::env::var_os(k).is_none() {
            // SAFETY: the process's first thread, alone yet.
            unsafe { std::env::set_var(k, v) };
        }
    }
    if let Some(other) = crate::other_run() {
        return match std::process::Command::new(&other).args(args).status() {
            Ok(s) => s.code().unwrap_or(1),
            Err(e) => {
                eprintln!("wc3-launcher: {}: {e}", other.display());
                126
            }
        };
    }
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,cranelift_jit=warn,cranelift_codegen=warn")).format_timestamp_millis().init();
    // The guest's memory first: AppKit maps into the low 4 GB.
    let played = wc3_run::cpu::new().map_err(|e| e.to_string()).and_then(|mut cpu| {
        wc3_run::crash::install();
        wc3_run::game::assets::fetch_by(crate::lobby::fetch_assets);
        wc3_run::play(&mut cpu, Path::new(folder), &args[1..])
    });
    if let Err(e) = played {
        eprintln!("error: {e}");
        return 1;
    }
    0
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn the_script_calls_the_launcher() {
        let dir = std::env::temp_dir().join(format!("wc3-launcher-tools-{}", std::process::id()));
        let (file, launcher) = (dir.join("share/wc3/wc3-run"), dir.join("it's a launcher"));
        put(&file, &launcher, false).unwrap();
        assert!(is_ours(&file));
        // Gone: said. There: called with `run` and the arguments as given.
        assert_eq!(Command::new(&file).output().unwrap().status.code(), Some(127));
        std::fs::write(&launcher, "#!/bin/sh\nprintf '%s|' \"$@\"\n").unwrap();
        std::fs::set_permissions(&launcher, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let out = Command::new(&file).args(["/a b/War3.exe", "-loadfile", r"Maps\Test\x.w3x"]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), r"run|/a b/War3.exe|-loadfile|Maps\Test\x.w3x|");
        // The launcher moved: written again.
        put(&file, &dir.join("moved"), false).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains("/moved'"));
        // A developer's own, a link (to nothing too): left.
        std::fs::write(&file, "theirs").unwrap();
        put(&file, &launcher, false).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"theirs");
        std::fs::remove_file(&file).unwrap();
        std::os::unix::fs::symlink(dir.join("nothing"), &file).unwrap();
        put(&file, &launcher, false).unwrap();
        assert!(!dir.join("nothing").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// An AppImage's script: extracted and run where there's no
    /// `fusermount` to mount it (a sandbox's PATH), mounted where there is;
    /// a caller's own value kept.
    #[test]
    fn an_appimage_extracted_where_it_cant_be_mounted() {
        let dir = std::env::temp_dir().join(format!("wc3-launcher-appimage-{}", std::process::id()));
        let (file, launcher, bin) = (dir.join("wc3-run"), dir.join("launcher.AppImage"), dir.join("bin"));
        std::fs::create_dir_all(&bin).unwrap();
        put(&file, &launcher, true).unwrap();
        std::fs::write(&launcher, "#!/bin/sh\nprintf '%s' \"${APPIMAGE_EXTRACT_AND_RUN-unset}\"\n").unwrap();
        let exec = |p: &Path| std::fs::set_permissions(p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        exec(&launcher);
        let run = |extra: &[(&str, &str)]| {
            let out = Command::new("/bin/sh").arg(&file).env_clear().env("PATH", &bin).envs(extra.iter().copied()).output().unwrap();
            String::from_utf8_lossy(&out.stdout).into_owned()
        };
        assert_eq!(run(&[]), "1");
        assert_eq!(run(&[("APPIMAGE_EXTRACT_AND_RUN", "0")]), "0");
        std::fs::write(bin.join("fusermount3"), "#!/bin/sh\n").unwrap();
        exec(&bin.join("fusermount3"));
        assert_eq!(run(&[]), "unset");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
