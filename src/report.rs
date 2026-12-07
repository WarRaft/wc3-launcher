//! A report of each run of the game, to send when it stops: a file in
//! `<the settings folder>/logs` (`game-<UTC time>.txt`, the newest 20
//! kept), the run's facts at its top (the launcher, the system, the game's
//! folder and Game.dll's version, wc3-run, its settings), then everything
//! wc3-run says (its log, and when guest code faults its report:
//! `wc3_run::crash`), then how the game ended.
//!
//! wc3-run in a process of its own: its output read through pipes (also
//! written to the launcher's own stderr: a terminal sees it as before),
//! its end waited for; ended by a signal or an error code, the window says
//! so with the report's path ([`stopped`]). The game in the launcher's
//! process (macOS's window, `game.rs`): its output (the process's stderr
//! and stdout) goes to the report alone, as a crash there ends the
//! launcher too; the next launcher finds the report unfinished
//! ([`check_last`]).

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The reports kept.
const KEEP: usize = 20;
/// The line a report ends with when the game's end was seen.
const ENDED: &str = "wc3-launcher: the game ended";
/// The line of a report of a game in the launcher's process.
const IN_PROCESS: &str = "the game in the launcher's process";

/// A game that stopped, said once to the window: why, the report.
static STOPPED: Mutex<Option<(String, PathBuf)>> = Mutex::new(None);

/// The reports' folder.
pub fn folder() -> Option<PathBuf> {
    crate::settings_folder().map(|f| f.join("logs"))
}

/// `YYYY-MM-DD-HHMMSS`, UTC, of now (names sort as times).
fn stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = ((secs / 86400) as i64, secs % 86400);
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}-{:02}{:02}{:02}", rest / 3600, rest / 60 % 60, rest % 60)
}

/// The reports in `dir`, oldest first.
fn reports(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| r.flatten().map(|e| e.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("game-") && n.ends_with(".txt"))).collect())
        .unwrap_or_default();
    all.sort();
    all
}

/// The system as a report says it.
fn system() -> String {
    let mut s = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    if cfg!(target_os = "linux") {
        let pretty = std::fs::read_to_string("/etc/os-release").ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_string())));
        if let Some(p) = pretty {
            s += &format!(", {p}");
        }
        if let Ok(v) = std::fs::read_to_string("/proc/version") {
            s += &format!(", {}", v.trim());
        }
        for k in ["XDG_SESSION_TYPE", "XDG_CURRENT_DESKTOP", "WAYLAND_DISPLAY", "DISPLAY"] {
            if let Some(v) = std::env::var_os(k) {
                s += &format!(", {k}={}", v.to_string_lossy());
            }
        }
    }
    s
}

/// A new report of a run of `exe` with `env`, its facts written: its path
/// and file.
fn new(exe: &Path, env: &[(&str, String)], in_process: bool) -> Option<(PathBuf, File)> {
    let dir = folder()?;
    std::fs::create_dir_all(&dir).ok()?;
    let old = reports(&dir);
    for p in old.iter().take((old.len() + 1).saturating_sub(KEEP)) {
        let _ = std::fs::remove_file(p);
    }
    let path = dir.join(format!("game-{}.txt", stamp()));
    let mut f = File::create(&path).ok()?;
    let game = exe.parent().unwrap_or(Path::new("."));
    let version = crate::file_in(game, "Game.dll").and_then(|d| crate::file_version(&d)).map_or("none".into(), |v| format!("{}.{}.{}.{}", v[0], v[1], v[2], v[3]));
    let _ = writeln!(f, "wc3-launcher {} on {}", env!("CARGO_PKG_VERSION"), system());
    let _ = writeln!(f, "the game: {} (Game.dll {version})", exe.display());
    if in_process {
        let _ = writeln!(f, "{IN_PROCESS}");
    } else {
        let _ = writeln!(f, "wc3-run: {}", crate::wc3_run().map_or("not found".into(), |p| p.display().to_string()));
    }
    for (k, v) in env {
        let _ = writeln!(f, "{k}={v}");
    }
    let _ = writeln!(f, "----");
    Some((path, f))
}

/// Why a process ended, in words.
fn why(status: std::process::ExitStatus) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            let name = match sig {
                4 => " SIGILL",
                6 => " SIGABRT",
                7 if cfg!(target_os = "linux") => " SIGBUS",
                10 if cfg!(target_os = "macos") => " SIGBUS",
                8 => " SIGFPE",
                9 => " SIGKILL",
                11 => " SIGSEGV",
                _ => "",
            };
            return format!("signal {sig}{name}");
        }
    }
    match status.code() {
        #[cfg(windows)]
        Some(c) if c < 0 => format!("code {:#010x}", c as u32),
        Some(c) => format!("code {c}"),
        None => "ended".into(),
    }
}

/// `cmd` (wc3-run with the game `exe`, `env` its settings) started, its
/// output in a report and on the launcher's stderr, its end written there:
/// a stop not by the game's own leave kept for the window ([`stopped`]).
/// What it gives: whether it still runs.
pub fn spawn(mut cmd: std::process::Command, exe: &Path, env: &[(&str, String)]) -> std::io::Result<Arc<AtomicBool>> {
    let report = new(exe, env, false);
    cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn()?;
    let running = Arc::new(AtomicBool::new(true));
    let path = report.as_ref().map(|(p, _)| p.clone());
    let file = Arc::new(Mutex::new(report.map(|(_, f)| f)));
    let pipes: Vec<Box<dyn Read + Send>> = [child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>), child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>)].into_iter().flatten().collect();
    let readers: Vec<_> = pipes
        .into_iter()
        .map(|mut pipe| {
            let file = file.clone();
            std::thread::spawn(move || {
                let mut buf = [0u8; 8192];
                while let Ok(n) = pipe.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    if let Some(f) = file.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                        let _ = f.write_all(&buf[..n]);
                    }
                    let _ = std::io::stderr().write_all(&buf[..n]);
                }
            })
        })
        .collect();
    let still = running.clone();
    std::thread::spawn(move || {
        let status = child.wait();
        for r in readers {
            let _ = r.join();
        }
        let failed = status.as_ref().is_ok_and(|s| !s.success());
        let said = status.map_or_else(|e| format!("not waited for: {e}"), why);
        if let Some(f) = file.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            let _ = writeln!(f, "\n{ENDED}: {said}");
        }
        if failed
            && let Some(p) = path
        {
            *STOPPED.lock().unwrap_or_else(|e| e.into_inner()) = Some((said, p));
        }
        still.store(false, Ordering::Relaxed);
    });
    Ok(running)
}

/// The game about to run in the launcher's process: the process's stdout
/// and stderr (wc3-run's log, its crash report) into a new report; on a
/// terminal, the report's path said there first.
pub fn in_process(exe: &Path, env: &[(&str, String)]) {
    let Some((path, f)) = new(exe, env, true) else { return };
    if std::io::IsTerminal::is_terminal(&std::io::stderr()) {
        eprintln!("wc3-launcher: the game's output: {}", path.display());
    }
    into(f);
}

#[cfg(unix)]
fn into(f: std::fs::File) {
    use std::os::fd::AsRawFd;
    let fd = f.as_raw_fd();
    // SAFETY: the report's descriptor made the process's 1 and 2; it stays
    // open (leaked) for the process's life.
    unsafe {
        libc::dup2(fd, 1);
        libc::dup2(fd, 2);
    }
    std::mem::forget(f);
}

/// Windows: the report the process's standard output and error (Rust's
/// `stdout`/`stderr` ask for the handle at each write).
#[cfg(windows)]
fn into(f: std::fs::File) {
    use std::os::windows::io::IntoRawHandle;
    use windows::Win32::System::Console::{STD_ERROR_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle};
    let h = windows::Win32::Foundation::HANDLE(f.into_raw_handle());
    // SAFETY: the report's handle, open (leaked) for the process's life.
    unsafe {
        let _ = SetStdHandle(STD_OUTPUT_HANDLE, h);
        let _ = SetStdHandle(STD_ERROR_HANDLE, h);
    }
}

/// The game in the launcher's process ended by its own leave: its report
/// finished (before the launcher starts again).
pub fn in_process_ended(code: i32) {
    eprintln!("\n{ENDED}: left ({code})");
}

/// At the launcher's start: the newest report a game in the launcher's
/// process left unfinished (that game crashed the launcher) said to the
/// window.
pub fn check_last() {
    let Some(last) = folder().map(|d| reports(&d)).and_then(|r| r.last().cloned()) else { return };
    let Ok(text) = std::fs::read_to_string(&last) else { return };
    if text.lines().any(|l| l == IN_PROCESS) && !text.contains(ENDED) {
        // Marked as seen: said once.
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&last) {
            let _ = writeln!(f, "\n{ENDED}: the launcher stopped with it");
        }
        *STOPPED.lock().unwrap_or_else(|e| e.into_inner()) = Some(("crashed".into(), last));
    }
}

/// A game that stopped (said once): the window's words for it.
pub fn stopped() -> Option<String> {
    let (why, path) = STOPPED.lock().unwrap_or_else(|e| e.into_inner()).take()?;
    Some(crate::text::t(crate::text::Key::GameStopped).replace("{why}", &why).replace("{path}", &path.display().to_string()))
}

/// A report as the Reports page lists it.
pub struct Report {
    pub path: PathBuf,
    /// `2026-12-07 03:41 UTC · stopped: signal 11 SIGSEGV`.
    pub title: String,
}

/// How a report's run ended, from its last line: `None` while it runs
/// (or the launcher stopped before it), else whether by the game's own
/// leave and the words.
fn ending(text: &str) -> Option<(bool, String)> {
    let why = text.lines().rev().find_map(|l| l.strip_prefix(ENDED).and_then(|r| r.strip_prefix(": ")))?;
    let ok = why == "code 0" || why.starts_with("left (");
    Some((ok, why.to_string()))
}

/// The reports, newest first.
pub fn list() -> Vec<Report> {
    use crate::text::{Key, t};
    let Some(dir) = folder() else { return Vec::new() };
    let mut all = reports(&dir);
    all.reverse();
    all.into_iter()
        .map(|path| {
            let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or("").trim_start_matches("game-").to_string();
            // `2026-12-07-034101` → `2026-12-07 03:41 UTC`.
            let when = if name.len() == 17 { format!("{} {}:{} UTC", &name[..10], &name[11..13], &name[13..15]) } else { name };
            let state = match std::fs::read_to_string(&path).ok().as_deref().and_then(ending) {
                Some((true, _)) => t(Key::ReportEnded).to_string(),
                Some((false, why)) => t(Key::ReportStopped).replace("{why}", &why),
                None => t(Key::ReportRunning).to_string(),
            };
            Report { title: format!("{when} · {state}"), path }
        })
        .collect()
}

/// A report's text (empty when it can't be read).
pub fn text(path: &Path) -> String {
    std::fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// The report `path` shown in the system's file manager, chosen there
/// (to drag it into a chat, attach it): Finder's `open -R`, Explorer's
/// `/select,`, on Linux the file manager's `org.freedesktop.FileManager1`
/// (Nautilus, Dolphin, Thunar ...), else its folder opened. No report:
/// the folder.
pub fn show(path: Option<&Path>) -> Result<(), String> {
    let dir = folder().ok_or("no settings folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let run = |program: &str, args: &[&std::ffi::OsStr]| std::process::Command::new(program).args(args).spawn().map(|_| ()).map_err(|e| format!("{program}: {e}"));
    let Some(file) = path.filter(|p| p.is_file()) else {
        let program = if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else if cfg!(windows) {
            "explorer"
        } else {
            "xdg-open"
        };
        return run(program, &[dir.as_os_str()]);
    };
    if cfg!(target_os = "macos") {
        run("/usr/bin/open", &["-R".as_ref(), file.as_os_str()])
    } else if cfg!(windows) {
        let mut select = std::ffi::OsString::from("/select,");
        select.push(file.as_os_str());
        run("explorer", &[select.as_os_str()])
    } else {
        let uri = format!("array:string:file://{}", file.display());
        let shown = std::process::Command::new("dbus-send")
            .args(["--session", "--print-reply", "--dest=org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1.ShowItems", &uri, "string:"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if shown { Ok(()) } else { run("xdg-open", &[dir.as_os_str()]) }
    }
}

#[cfg(test)]
mod tests {
    /// A run that crashes (SIGSEGV after a line on each pipe): its report
    /// has the facts, both lines and the end; the window told once.
    #[cfg(unix)]
    #[test]
    fn a_crash_is_reported() {
        let _env = crate::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let home = std::env::temp_dir().join(format!("wc3-launcher-report-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        // SAFETY: the environment's tests one at a time (TEST_ENV).
        unsafe {
            std::env::set_var("XDG_CONFIG_HOME", &home);
            std::env::set_var("HOME", &home);
        }
        let mut c = std::process::Command::new("sh");
        c.args(["-c", "echo out; echo err >&2; kill -SEGV $$"]);
        let running = super::spawn(c, std::path::Path::new("/nowhere/War3.exe"), &[("WC3RUN_JOIN", "me".into())]).unwrap();
        while running.load(std::sync::atomic::Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let all = super::list();
        assert_eq!(all.len(), 1);
        let text = super::text(&all[0].path);
        assert!(text.starts_with("wc3-launcher "), "{text}");
        assert!(text.contains("WC3RUN_JOIN=me") && text.contains("out\n") && text.contains("err\n"), "{text}");
        assert!(text.ends_with("wc3-launcher: the game ended: signal 11 SIGSEGV\n"), "{text}");
        let said = super::stopped().unwrap();
        assert!(said.contains("signal 11 SIGSEGV") && said.contains(&all[0].path.display().to_string()), "{said}");
        assert!(super::stopped().is_none());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn how_a_run_ended() {
        assert_eq!(super::ending("a\nwc3-launcher: the game ended: code 0\n"), Some((true, "code 0".into())));
        assert_eq!(super::ending("wc3-launcher: the game ended: signal 11 SIGSEGV"), Some((false, "signal 11 SIGSEGV".into())));
        assert_eq!(super::ending("wc3-launcher: the game ended: left (0)"), Some((true, "left (0)".into())));
        assert_eq!(super::ending("still going"), None);
    }

    #[test]
    fn stamps_sort_as_times() {
        let s = super::stamp();
        assert_eq!(s.len(), 17);
        assert!(s.starts_with("20"), "{s}");
        assert_eq!(&s[4..5], "-");
    }
}
