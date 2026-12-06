//! Updates from the repository's GitHub releases: the latest release
//! asked at start and every six hours; one newer than this launcher with
//! this system's file is downloaded (its SHA-256 the release's) and put in
//! place as each system allows:
//!
//! - macOS (`Warcraft III.app`, from `-macos.zip`) and Linux's AppImage
//!   (`-<arch>.AppImage`): the new one put over the old at once (a running
//!   program keeps its files): the next start is the new version.
//! - Windows (installed by the setup: `uninstall.exe` beside it): the
//!   setup kept in the settings folder, run at the next start (`/S /R`:
//!   silent, the launcher started again after), before the window opens.
//! - Linux's .deb (under `/usr`): no updating a package without root: the
//!   new version said, with where it is.
//!
//! A build that isn't one of these (a developer's) asks nothing.
//! `WC3_LAUNCHER_NO_UPDATE=1` turns it off.

use crate::lobby::Lobby;
use crate::text::{Key, t};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/WarRaft/wc3-launcher/releases/latest";

/// `0.0.4` (a `v` before it allowed) as numbers, compared as versions.
fn version(s: &str) -> Option<Vec<u64>> {
    s.trim().trim_start_matches('v').split('.').map(|p| p.parse().ok()).collect()
}

fn newer(release: &str, mine: &str) -> bool {
    matches!((version(release), version(mine)), (Some(r), Some(m)) if r > m)
}

/// How this launcher is installed: what it takes of a release.
#[derive(Debug, PartialEq)]
enum Install {
    /// The .app at this path.
    App(PathBuf),
    /// The AppImage file.
    AppImage(PathBuf),
    /// The setup's folder.
    Setup(PathBuf),
    /// A package: said only.
    Package,
}

fn install() -> Option<Install> {
    if std::env::var_os("WC3_LAUNCHER_NO_UPDATE").is_some_and(|v| v == "1") {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    if cfg!(target_os = "macos") {
        // …/Warcraft III.app/Contents/MacOS/wc3-launcher
        let app = exe.parent()?.parent()?.parent()?;
        return app.extension().is_some_and(|e| e == "app").then(|| Install::App(app.to_path_buf()));
    }
    if cfg!(windows) {
        let dir = exe.parent()?;
        return dir.join("uninstall.exe").is_file().then(|| Install::Setup(dir.to_path_buf()));
    }
    if let Some(a) = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(Install::AppImage(a));
    }
    exe.starts_with("/usr").then_some(Install::Package)
}

/// The release's file for `how` (by its name's end).
fn wanted(how: &Install, name: &str) -> bool {
    match how {
        Install::App(_) => name.ends_with("-macos.zip"),
        Install::Setup(_) => name.ends_with("-setup.exe"),
        Install::AppImage(_) => name.ends_with(&format!("-{}.AppImage", std::env::consts::ARCH)),
        Install::Package => false,
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(600))).build().into()
}

/// The Windows setup kept for the next start, and its version.
fn staged() -> Option<(PathBuf, PathBuf)> {
    let dir = crate::settings_folder()?.join("update");
    Some((dir.join("wc3-launcher-setup.exe"), dir.join("version")))
}

/// Checks now and every six hours, on a thread; what's done said in the
/// lobby's view (`update`).
pub fn start(lobby: Lobby) {
    let Some(how) = install() else { return };
    std::thread::spawn(move || {
        loop {
            match check(&how) {
                Ok(Some(said)) => {
                    lobby.updated(said);
                    // Done: one update a run.
                    return;
                }
                Ok(None) => {}
                Err(e) => eprintln!("wc3-launcher: update: {e}"),
            }
            std::thread::sleep(Duration::from_secs(6 * 3600));
        }
    });
}

/// The latest release asked; a newer one put in place. What to say, if
/// anything was done.
fn check(how: &Install) -> Result<Option<String>, String> {
    let mine = env!("CARGO_PKG_VERSION");
    let mut r = agent().get(LATEST).header("Accept", "application/vnd.github+json").call().map_err(|e| e.to_string())?;
    let release: Value = r.body_mut().read_json().map_err(|e| e.to_string())?;
    let tag = release["tag_name"].as_str().unwrap_or_default();
    if !newer(tag, mine) {
        return Ok(None);
    }
    let v = tag.trim_start_matches('v');
    if *how == Install::Package {
        let page = release["html_url"].as_str().unwrap_or("https://github.com/WarRaft/wc3-launcher/releases/latest");
        return Ok(Some(t(Key::UpdateOut).replace("{v}", v).replace("{url}", page)));
    }
    let Some(asset) = release["assets"].as_array().into_iter().flatten().find(|a| a["name"].as_str().is_some_and(|n| wanted(how, n))) else {
        return Ok(None);
    };
    if let Install::Setup(_) = how
        && let Some((file, ver)) = staged()
        && std::fs::read_to_string(&ver).is_ok_and(|s| s.trim() == v)
        && file.is_file()
    {
        return Ok(Some(t(Key::UpdateNextStart).replace("{v}", v)));
    }
    let bytes = download(asset)?;
    match how {
        Install::App(app) => put_app(app, &bytes)?,
        Install::AppImage(file) => put_file(file, &bytes)?,
        Install::Setup(_) => {
            let (file, ver) = staged().ok_or("no settings folder")?;
            std::fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::write(&file, &bytes).map_err(|e| e.to_string())?;
            std::fs::write(&ver, v).map_err(|e| e.to_string())?;
            return Ok(Some(t(Key::UpdateNextStart).replace("{v}", v)));
        }
        Install::Package => unreachable!(),
    }
    Ok(Some(t(Key::UpdateInstalled).replace("{v}", v)))
}

/// A release's file, checked against its SHA-256 (`digest`), when the
/// release gives one.
fn download(asset: &Value) -> Result<Vec<u8>, String> {
    let url = asset["browser_download_url"].as_str().ok_or("no download address")?;
    let mut r = agent().get(url).call().map_err(|e| e.to_string())?;
    let bytes = r.body_mut().with_config().limit(512 << 20).read_to_vec().map_err(|e| e.to_string())?;
    if let Some(want) = asset["size"].as_u64()
        && want != bytes.len() as u64
    {
        return Err(format!("{url}: {} bytes, {want} expected", bytes.len()));
    }
    if let Some(want) = asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")) {
        let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        if !got.eq_ignore_ascii_case(want) {
            return Err(format!("{url}: SHA-256 {got}, {want} expected"));
        }
    }
    Ok(bytes)
}

/// `file` made `bytes`: written beside it, then put in its place.
fn put_file(file: &Path, bytes: &[u8]) -> Result<(), String> {
    let new = file.with_extension("new");
    std::fs::write(&new, bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&new, file).map_err(|e| e.to_string())
}

/// The .app made the zip's: unpacked beside it (`ditto`, as it was
/// packed), the old one moved aside and removed.
fn put_app(app: &Path, zip: &[u8]) -> Result<(), String> {
    let parent = app.parent().ok_or("no folder")?;
    let work = parent.join(format!(".wc3-launcher-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let done = (|| {
        let file = work.join("new.zip");
        std::fs::write(&file, zip).map_err(|e| e.to_string())?;
        let out = std::process::Command::new("ditto").arg("-x").arg("-k").arg(&file).arg(&work).status().map_err(|e| e.to_string())?;
        if !out.success() {
            return Err(format!("ditto: {out}"));
        }
        let new = std::fs::read_dir(&work).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "app")).ok_or("no .app in the zip")?;
        let old = work.join("old.app");
        std::fs::rename(app, &old).map_err(|e| e.to_string())?;
        if let Err(e) = std::fs::rename(&new, app) {
            let _ = std::fs::rename(&old, app);
            return Err(e.to_string());
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&work);
    done
}

/// Windows, before the window: a setup kept for a version newer than this
/// one run (silent, starting the launcher again), this one ended. One
/// that's not newer (installed meanwhile) removed.
pub fn at_start() {
    if !cfg!(windows) || !matches!(install(), Some(Install::Setup(_))) {
        return;
    }
    let Some((file, ver)) = staged() else { return };
    let Ok(v) = std::fs::read_to_string(&ver) else { return };
    if file.is_file() && newer(&v, env!("CARGO_PKG_VERSION")) {
        // Removed by the next start, the installed one being as new.
        if std::process::Command::new(&file).args(["/S", "/R"]).spawn().is_ok() {
            std::process::exit(0);
        }
    }
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(&ver);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("v0.0.5", "0.0.4"));
        assert!(newer("v0.1.0", "0.0.9"));
        assert!(newer("0.0.10", "0.0.9"));
        assert!(!newer("v0.0.4", "0.0.4"));
        assert!(!newer("v0.0.3", "0.0.4"));
        assert!(!newer("latest", "0.0.4"));
    }

    #[test]
    fn files() {
        let app = Install::App(PathBuf::new());
        assert!(wanted(&app, "wc3-launcher-0.0.5-macos.zip"));
        assert!(!wanted(&app, "wc3-launcher-0.0.5-setup.exe"));
        assert!(wanted(&Install::Setup(PathBuf::new()), "wc3-launcher-0.0.5-setup.exe"));
        let image = Install::AppImage(PathBuf::new());
        assert!(wanted(&image, &format!("wc3-launcher-0.0.5-{}.AppImage", std::env::consts::ARCH)));
        assert!(!wanted(&image, "wc3-launcher_0.0.5_amd64.deb"));
        assert!(!wanted(&Install::Package, "wc3-launcher_0.0.5_amd64.deb"));
    }
}
