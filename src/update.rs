//! Updates from the repository's GitHub releases, shown in the strip over
//! the window's first two columns: this launcher's version, what's being
//! done, a button. The latest release is asked once a run (at start), and
//! by the button; one newer than this launcher with this system's file is
//! downloaded (its SHA-256 the release's) and put in place as each system
//! allows, then the launcher starts again as the new version (at once; by
//! the button when that would interrupt: in a lobby, in a game, signing in):
//!
//! - macOS (`Warcraft III.app`, from `-macos.zip`) and Linux's AppImage
//!   (`-<arch>.AppImage`): the new one put over the old (a running program
//!   keeps its files).
//! - Windows (installed by the setup: `uninstall.exe` beside it): the
//!   setup kept in the settings folder, run as the launcher ends (`/S /R`:
//!   silent, the launcher started again after), or at the next start.
//! - Linux's .deb (under `/usr`) and a build that's none of these (a
//!   developer's): said that it's out, the button opens its page. A
//!   developer's asks only by the button.
//!
//! One version is tried by itself once (`<settings>/update/tried`): one
//! that didn't take isn't tried at each start, the button tries again.
//! `WC3_LAUNCHER_NO_UPDATE=1`: not asked at start.
//! `WC3_LAUNCHER_RELEASES=<url>`: asked there instead of GitHub (tests).

use crate::lobby::Lobby;
use crate::text::{Key, t};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/WarRaft/wc3-launcher/releases/latest";
const PAGE: &str = "https://github.com/WarRaft/wc3-launcher/releases/latest";
const MINE: &str = env!("CARGO_PKG_VERSION");

/// Where the update is.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Update {
    /// Not asked yet.
    #[default]
    Idle,
    Asking,
    /// This version is the latest.
    Latest,
    /// The version downloaded, how much of it (%).
    Loading(String, u64),
    /// In place: the launcher to be started again.
    Ready(String),
    /// Out, for the user to take (its page).
    Out(String, String),
    /// What went wrong.
    Failed(String),
}

impl Update {
    /// The strip's line.
    pub fn text(&self) -> String {
        let (key, v, why) = match self {
            Update::Idle => (Key::UpdateIdle, "", ""),
            Update::Asking => (Key::UpdateAsking, "", ""),
            Update::Latest => (Key::UpdateLatest, "", ""),
            Update::Loading(v, p) => return t(Key::UpdateLoading).replace("{m}", MINE).replace("{v}", v).replace("{p}", &p.to_string()),
            Update::Ready(v) => (Key::UpdateReady, v.as_str(), ""),
            Update::Out(v, _) => (Key::UpdateOut, v.as_str(), ""),
            Update::Failed(e) => (Key::UpdateFailed, "", e.as_str()),
        };
        t(key).replace("{m}", MINE).replace("{v}", v).replace("{why}", why)
    }

    /// Its button, and whether it can be pressed.
    pub fn button(&self) -> (&'static str, bool) {
        match self {
            Update::Ready(_) => (t(Key::UpdateRestart), true),
            Update::Out(..) => (t(Key::UpdateGet), true),
            u => (t(Key::UpdateCheck), !matches!(u, Update::Asking | Update::Loading(..))),
        }
    }
}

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

/// `<settings>/update/tried`: the version last put in place.
fn tried() -> Option<PathBuf> {
    Some(crate::settings_folder()?.join("update").join("tried"))
}

fn was_tried(v: &str) -> bool {
    tried().and_then(|f| std::fs::read_to_string(f).ok()).is_some_and(|s| s.trim() == v)
}

/// The Windows setup kept for the next start, and its version.
fn staged() -> Option<(PathBuf, PathBuf)> {
    let dir = crate::settings_folder()?.join("update");
    Some((dir.join("wc3-launcher-setup.exe"), dir.join("version")))
}

/// Asked by itself, not by the button: a version tried before isn't again.
static BY_ITSELF: AtomicBool = AtomicBool::new(false);

/// At the launcher's start: the latest asked.
pub fn start(lobby: Lobby) {
    let off = std::env::var_os("WC3_LAUNCHER_NO_UPDATE").is_some_and(|v| v == "1");
    if !off && install().is_some() {
        ask(lobby, true);
    }
}

/// The strip's button pressed.
pub fn pressed(lobby: &Lobby) {
    match lobby.view().update {
        Update::Asking | Update::Loading(..) => {}
        Update::Ready(_) => again(lobby),
        Update::Out(_, page) => {
            if let Err(e) = crate::signin::open(&page) {
                lobby.updated(Update::Failed(e));
            }
        }
        _ => ask(lobby.clone(), false),
    }
}

/// On the window's timer: one put in place started, if that interrupts
/// nothing.
pub fn step(lobby: &Lobby) {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if !matches!(lobby.view().update, Update::Ready(_)) || STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    // (Decided once: later, leaving a lobby, it's the user's button.)
    if lobby.idle() && !crate::game::running() {
        again(lobby);
    }
}

/// The new version started, this one ended.
fn again(lobby: &Lobby) {
    if matches!(install(), Some(Install::Setup(_))) {
        if let Err(e) = run_setup() {
            lobby.updated(Update::Failed(e));
        }
        return;
    }
    crate::game::restart();
}

fn ask(lobby: Lobby, by_itself: bool) {
    BY_ITSELF.store(by_itself, Ordering::Relaxed);
    lobby.updated(Update::Asking);
    std::thread::spawn(move || {
        let now = check(&lobby).unwrap_or_else(|e| {
            eprintln!("wc3-launcher: update: {e}");
            Update::Failed(e)
        });
        lobby.updated(now);
    });
}

/// The latest release asked; a newer one put in place. What came of it.
fn check(lobby: &Lobby) -> Result<Update, String> {
    let how = install();
    let url = std::env::var("WC3_LAUNCHER_RELEASES").unwrap_or_else(|_| LATEST.into());
    let mut r = agent().get(&url).header("Accept", "application/vnd.github+json").call().map_err(|e| e.to_string())?;
    let release: Value = r.body_mut().read_json().map_err(|e| e.to_string())?;
    let tag = release["tag_name"].as_str().ok_or("no release")?;
    if !newer(tag, MINE) {
        return Ok(Update::Latest);
    }
    let v = tag.trim_start_matches('v').to_string();
    let out = || Update::Out(v.clone(), release["html_url"].as_str().unwrap_or(PAGE).to_string());
    let Some(how) = how.filter(|h| *h != Install::Package) else { return Ok(out()) };
    // (A release without this system's file yet: its page.)
    let Some(asset) = release["assets"].as_array().into_iter().flatten().find(|a| a["name"].as_str().is_some_and(|n| wanted(&how, n))) else {
        return Ok(out());
    };
    if BY_ITSELF.load(Ordering::Relaxed) && was_tried(&v) {
        return Err(t(Key::UpdateNotTaken).replace("{v}", &v));
    }
    let bytes = download(asset, |p| lobby.updated(Update::Loading(v.clone(), p)))?;
    match &how {
        Install::App(app) => put_app(app, &bytes)?,
        Install::AppImage(file) => put_file(file, &bytes)?,
        Install::Setup(_) => {
            let (file, ver) = staged().ok_or("no settings folder")?;
            std::fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::write(&file, &bytes).map_err(|e| e.to_string())?;
            std::fs::write(&ver, &v).map_err(|e| e.to_string())?;
        }
        Install::Package => unreachable!(),
    }
    let file = tried().ok_or("no settings folder")?;
    std::fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&file, &v).map_err(|e| e.to_string())?;
    Ok(Update::Ready(v))
}

/// A release's file, checked against its SHA-256 (`digest`), when the
/// release gives one; `so_far` told the percents.
fn download(asset: &Value, so_far: impl Fn(u64)) -> Result<Vec<u8>, String> {
    let url = asset["browser_download_url"].as_str().ok_or("no download address")?;
    let mut r = agent().get(url).call().map_err(|e| e.to_string())?;
    let size = asset["size"].as_u64().unwrap_or(0);
    let (mut bytes, mut part, mut shown) = (Vec::new(), vec![0; 1 << 16], None);
    let mut body = r.body_mut().with_config().limit(512 << 20).reader();
    loop {
        let percent = (bytes.len() as u64 * 100).checked_div(size).unwrap_or(0).min(100);
        if shown.replace(percent) != Some(percent) {
            so_far(percent);
        }
        match body.read(&mut part).map_err(|e| e.to_string())? {
            0 => break,
            n => bytes.extend_from_slice(&part[..n]),
        }
    }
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

/// Windows: the setup kept run (silent, starting the launcher again), this
/// launcher ended. Its version no longer kept: a setup that fails isn't run
/// at each start.
fn run_setup() -> Result<(), String> {
    let (file, ver) = staged().ok_or("no settings folder")?;
    let _ = std::fs::remove_file(&ver);
    std::process::Command::new(&file).args(["/S", "/R"]).spawn().map_err(|e| e.to_string())?;
    std::process::exit(0)
}

/// Windows, before the window: a setup kept for a version newer than this
/// one run. One that's not newer (installed meanwhile) removed.
pub fn at_start() {
    if !cfg!(windows) || !matches!(install(), Some(Install::Setup(_))) {
        return;
    }
    let Some((file, ver)) = staged() else { return };
    if file.is_file()
        && std::fs::read_to_string(&ver).is_ok_and(|v| newer(&v, MINE))
        && let Err(e) = run_setup()
    {
        eprintln!("wc3-launcher: update: {e}");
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
