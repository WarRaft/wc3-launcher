//! Warcraft III 1.26a's launcher: the game's folder chosen and checked,
//! the game started by wc3-run. Each system's own interface (`ui`); what
//! they share is here.

// Windows: a program with windows, no console.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
mod desktop;
mod text;
mod ui;

use std::path::{Path, PathBuf};

/// The launcher's settings (`launcher.bni` in the user's settings folder
/// for wc3).
#[derive(Default)]
pub struct Settings {
    /// The game's folder.
    pub game: Option<PathBuf>,
}

/// The user's settings folder for wc3: `~/Library/Application Support/wc3`,
/// `%APPDATA%\wc3`, `$XDG_CONFIG_HOME/wc3` (`~/.config/wc3`).
fn settings_folder() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support/wc3"))
    } else if cfg!(windows) {
        var("APPDATA").map(|a| a.join("wc3"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config"))).map(|c| c.join("wc3"))
    }
}

fn settings_file() -> Option<PathBuf> {
    settings_folder().map(|f| f.join("launcher.bni"))
}

impl Settings {
    pub fn load() -> Settings {
        let Some(text) = settings_file().and_then(|f| std::fs::read_to_string(f).ok()) else { return Settings::default() };
        let doc = bni_rs::parse_text(&text);
        let game = doc.section("game").and_then(|s| s.get("folder").next()).and_then(|i| i.fields.first()).and_then(|f| bni_rs::string::unquote(f).ok());
        Settings { game: game.filter(|g| !g.is_empty()).map(PathBuf::from) }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let file = settings_file().ok_or_else(|| std::io::Error::other("no settings folder"))?;
        std::fs::create_dir_all(file.parent().unwrap())?;
        let mut text = String::from("[game]\n");
        if let Some(g) = &self.game {
            text += &format!("folder={}\n", bni_rs::string::quote(&g.to_string_lossy()));
        }
        std::fs::write(file, text)
    }
}

/// What's in a folder chosen as the game's.
#[derive(Clone, PartialEq, Debug)]
pub enum Game {
    /// No Game.dll: not the game.
    NotTheGame,
    /// The game, a version wc3-run doesn't run (Game.dll's file version).
    Other([u16; 4]),
    /// 1.26a: Game.dll's file version, War3.exe.
    Ready([u16; 4], PathBuf),
}

/// A file in `folder` by name, any case (the game's files are named in
/// different cases by different installers).
fn file_in(folder: &Path, name: &str) -> Option<PathBuf> {
    std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)))
}

/// The version of a PE file (its `VS_FIXEDFILEINFO`'s file version:
/// 1.26.0.6401 for 1.26a's Game.dll).
fn file_version(file: &Path) -> Option<[u16; 4]> {
    let b = std::fs::read(file).ok()?;
    let at = b.windows(4).position(|w| w == [0xBD, 0x04, 0xEF, 0xFE])?;
    let word = |o: usize| b.get(at + o..at + o + 4).map(|v| u32::from_le_bytes(v.try_into().unwrap()));
    let (ms, ls) = (word(8)?, word(12)?);
    Some([(ms >> 16) as u16, ms as u16, (ls >> 16) as u16, ls as u16])
}

/// The game in `folder`, as wc3-run sees it.
pub fn check(folder: &Path) -> Game {
    let Some(version) = file_in(folder, "Game.dll").and_then(|d| file_version(&d)) else { return Game::NotTheGame };
    match file_in(folder, "War3.exe") {
        Some(exe) if version[..2] == [1, 26] => Game::Ready(version, exe),
        _ => Game::Other(version),
    }
}

/// wc3-run: `WC3_RUN`, beside the launcher (they ship together), on
/// `PATH`, in the settings folder for wc3 (where a developer links their
/// build).
pub fn wc3_run() -> Option<PathBuf> {
    let name = if cfg!(windows) { "wc3-run.exe" } else { "wc3-run" };
    if let Some(w) = std::env::var_os("WC3_RUN").map(PathBuf::from).filter(|w| w.is_file()) {
        return Some(w);
    }
    let mut places: Vec<PathBuf> = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).into_iter().collect();
    places.extend(std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default());
    places.extend(settings_folder());
    places.into_iter().map(|d| d.join(name)).find(|w| w.is_file())
}

/// The game started by wc3-run (its own process: the launcher stays).
pub fn play(exe: &Path) -> Result<(), String> {
    let run = wc3_run().ok_or_else(|| text::t(text::Key::NoWc3Run).to_string())?;
    std::process::Command::new(run).arg(exe).current_dir(exe.parent().unwrap_or(Path::new("."))).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// The status line for a folder (or none chosen).
pub fn status(game: Option<&Path>) -> (String, bool) {
    use text::Key;
    let v = |v: [u16; 4]| format!("{}.{}.{}.{}", v[0], v[1], v[2], v[3]);
    match game.map(check) {
        None => (text::t(Key::ChooseFolder).to_string(), false),
        Some(Game::NotTheGame) => (text::t(Key::NotTheGame).to_string(), false),
        Some(Game::Other(ver)) => (text::t(Key::OtherVersion).replace("{v}", &v(ver)), false),
        Some(Game::Ready(ver, _)) if wc3_run().is_none() => (format!("{} {}", text::t(Key::Ready).replace("{v}", &v(ver)), text::t(Key::NoWc3Run)), false),
        Some(Game::Ready(ver, _)) => (text::t(Key::Ready).replace("{v}", &v(ver)), true),
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    desktop::install();
    ui::run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip() {
        let dir = std::env::temp_dir().join(format!("wc3-launcher-test-{}", std::process::id()));
        // SAFETY: the test's own process, one thread reading it.
        unsafe {
            std::env::set_var("HOME", &dir);
            std::env::set_var("APPDATA", &dir);
            std::env::set_var("XDG_CONFIG_HOME", &dir);
        }
        let path = PathBuf::from(r#"C:\Games\Warcraft III "1.26a", ру"#);
        Settings { game: Some(path.clone()) }.save().unwrap();
        assert_eq!(Settings::load().game, Some(path));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn not_the_game() {
        assert_eq!(check(&std::env::temp_dir()), Game::NotTheGame);
    }
}
