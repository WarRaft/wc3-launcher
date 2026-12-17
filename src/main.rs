//! Warcraft III 1.26a's launcher: the game's folder chosen and checked,
//! the game started by wc3-run. Each system's own interface (`ui`); what
//! they share is here.

// Windows: a program with windows, no console.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod colors;
#[cfg(target_os = "linux")]
mod desktop;
mod drive;
mod game;
mod graphics;
mod lobby;
mod report;
mod signin;
mod text;
mod tools;
mod ui;
mod update;

use std::path::{Path, PathBuf};

/// The launcher's settings (`launcher.bni` in the user's settings folder
/// for wc3).
pub struct Settings {
    /// The game's folder.
    pub game: Option<PathBuf>,
    /// The site's token (signed in: lobby's Host).
    pub token: Option<String>,
    /// Sets of tags not wanted in the maps' list (a map whose post has
    /// all of a set's tags left out): `[maps] hide="UjAPI,changelog"`, a
    /// line a set. Kept here, not on the site's profile.
    pub hide: Vec<Vec<String>>,
    /// The game's graphics (`graphics.rs`): `[graphics]`, a key a setting
    /// not wc3-run's default.
    pub graphics: Vec<(String, String)>,
    /// The interface's language chosen (`[launcher] language`: en, ru,
    /// zh); none: the system's.
    pub language: Option<String>,
    /// The chat beside the game (`[launcher] chat_in_game`, 1 or 0); off:
    /// the game takes the whole window.
    pub chat_in_game: bool,
    /// The launcher's colours put in the signed-in account's theme on
    /// the site (`[launcher] colors_to_site`, 1 or 0: colors.rs).
    pub colors_to_site: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { game: None, token: None, hide: Vec::new(), graphics: Vec::new(), language: None, chat_in_game: true, colors_to_site: false }
    }
}

/// The user's settings folder for wc3: `~/Library/Application Support/wc3`,
/// `%APPDATA%\wc3`, `$XDG_CONFIG_HOME/wc3` (`~/.config/wc3`).
/// `WC3_LAUNCHER_SETTINGS`: another (tests: not the user's own).
pub fn settings_folder() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(f) = var("WC3_LAUNCHER_SETTINGS") {
        Some(f)
    } else if cfg!(target_os = "macos") {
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
        let value = |sec: &str, key: &str| doc.section(sec).and_then(|s| s.get(key).next()).and_then(|i| i.fields.first()).and_then(|f| bni_rs::string::unquote(f).ok()).filter(|v| !v.is_empty());
        let hide = doc
            .section("maps")
            .map(|s| s.get("hide").filter_map(|i| i.fields.first()).filter_map(|f| bni_rs::string::unquote(f).ok()).map(|v| v.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect::<Vec<_>>()).filter(|s| !s.is_empty()).collect())
            .unwrap_or_default();
        let graphics = graphics::SETTINGS.iter().filter_map(|g| value("graphics", g.key).map(|v| (g.key.to_string(), v))).collect();
        Settings { game: value("game", "folder").map(PathBuf::from), token: value("site", "token"), hide, graphics, language: value("launcher", "language"), chat_in_game: doc.section("launcher").and_then(|s| s.get("chat_in_game").next()).map(|i| i.value_text()).as_deref().map(str::trim) != Some("0"), colors_to_site: doc.section("launcher").and_then(|s| s.get("colors_to_site").next()).map(|i| i.value_text()).as_deref().map(str::trim) == Some("1") }
    }

    /// Writes the settings, the token the file's: a page's settings, loaded
    /// when it opened, never put back a token signed in or out since (only
    /// [`Settings::set_token`] changes it).
    pub fn save(&self) -> std::io::Result<()> {
        self.write(Settings::load().token.as_deref())
    }

    /// The site's token kept (signed in), or forgotten (signed out).
    pub fn set_token(token: Option<&str>) -> std::io::Result<()> {
        Settings::load().write(token)
    }

    fn write(&self, token: Option<&str>) -> std::io::Result<()> {
        let file = settings_file().ok_or_else(|| std::io::Error::other("no settings folder"))?;
        std::fs::create_dir_all(file.parent().unwrap())?;
        let mut text = String::from("[game]\n");
        if let Some(g) = &self.game {
            text += &format!("folder={}\n", bni_rs::string::quote(&g.to_string_lossy()));
        }
        if self.language.is_some() || !self.chat_in_game || self.colors_to_site {
            text += "\n[launcher]\n";
        }
        if let Some(l) = &self.language {
            text += &format!("language={}\n", bni_rs::string::quote(l));
        }
        if !self.chat_in_game {
            text += "chat_in_game=0\n";
        }
        if self.colors_to_site {
            text += "colors_to_site=1\n";
        }
        if let Some(t) = token {
            text += &format!("\n[site]\ntoken={}\n", bni_rs::string::quote(t));
        }
        if !self.hide.is_empty() {
            text += "\n[maps]\n";
            for set in &self.hide {
                text += &format!("hide={}\n", bni_rs::string::quote(&set.join(",")));
            }
        }
        if !self.graphics.is_empty() {
            text += "\n[graphics]\n";
            for (k, v) in &self.graphics {
                text += &format!("{k}={}\n", bni_rs::string::quote(v));
            }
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
    /// 1.26a: Game.dll's file version, the folder.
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
    // Game.dll and Storm.dll are all of the game's programs wc3-run runs
    // (War3.exe, ijl15.dll, mss32.dll: ours).
    if version[..2] == [1, 26] { Game::Ready(version, folder.to_path_buf()) } else { Game::Other(version) }
}

/// Another wc3-run to play by instead of the launcher's own: `WC3_RUN` (a
/// developer's build). Not our script of that name: it calls the launcher.
pub fn other_run() -> Option<PathBuf> {
    std::env::var_os("WC3_RUN").map(PathBuf::from).filter(|w| w.is_file() && !tools::is_ours(w))
}

/// The game in `folder` in a process of its own: the launcher itself
/// (`wc3-launcher run`), or [`other_run`].
fn game_process(folder: &Path, env: &[(&'static str, String)]) -> Result<std::process::Command, String> {
    let mut c = match other_run() {
        Some(w) => std::process::Command::new(w),
        None => {
            let mut c = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
            c.arg("run");
            c
        }
    };
    c.arg(folder).envs(env.iter().map(|(k, v)| (*k, v))).current_dir(folder);
    Ok(c)
}

/// The game's environment: `own` (the lobby's) and the graphics chosen
/// on the Settings page.
fn game_env(own: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    let mut env = own;
    env.extend(graphics::env(&Settings::load().graphics));
    // The game's own options (sound, video, keys ...) kept between runs:
    // wc3-run keeps its registry key there.
    if let Some(f) = settings_folder() {
        env.push(("WC3RUN_REGISTRY", f.join("game.bni").to_string_lossy().into_owned()));
    }
    env
}

/// The game started: in the window, else in a process of its own (the
/// launcher stays).
pub fn play(folder: &Path) -> Result<(), String> {
    let env = game_env(Vec::new());
    if game::in_window() {
        game::ask(folder.to_path_buf(), env);
        return Ok(());
    }
    let c = game_process(folder, &env)?;
    report::spawn(c, folder, &env).map(|_| ()).map_err(|e| e.to_string())
}

/// The game started for the lobby, joining its game with no menu as
/// `name` (wc3-run's `WC3RUN_JOIN`), its UDP 6112 at `udp` (two games on
/// one machine apart), unless the one started before still runs.
pub fn play_once(folder: &Path, name: &str, udp: u16) -> Result<(), String> {
    let env = game_env(vec![("WC3RUN_JOIN", name.to_string()), ("WC3RUN_UDP_PORT", udp.to_string()), ("WC3RUN_WAITING", text::t(text::Key::WaitingInGame).to_string())]);
    if game::in_window() {
        game::ask(folder.to_path_buf(), env);
        return Ok(());
    }
    static GAME: std::sync::Mutex<Option<std::sync::Arc<std::sync::atomic::AtomicBool>>> = std::sync::Mutex::new(None);
    let mut g = GAME.lock().unwrap();
    if g.as_ref().is_some_and(|r| r.load(std::sync::atomic::Ordering::Relaxed)) {
        return Ok(());
    }
    let c = game_process(folder, &env)?;
    *g = Some(report::spawn(c, folder, &env).map_err(|e| e.to_string())?);
    Ok(())
}

/// What the lobby starts the game with: the settings' folder's, if it's
/// the game (`WC3_GAME` instead, to try), and the folder (the map
/// downloaded there).
pub fn lobby_game() -> (Option<PathBuf>, impl FnOnce(&str, u16) -> Result<(), String> + Send + 'static) {
    let game = std::env::var_os("WC3_GAME").map(PathBuf::from).or(Settings::load().game);
    let dir = game.clone().filter(|g| matches!(check(g), Game::Ready(..)));
    (dir, move |name: &str, udp: u16| match game.as_deref().map(check) {
        Some(Game::Ready(_, folder)) => play_once(&folder, name, udp),
        _ => Err(text::t(text::Key::ChooseFolder).to_string()),
    })
}

/// The joined game's lobby as text: its players, the countdown, the chat's
/// last lines.
pub fn room_text(r: &lobby::Room) -> String {
    use text::Key;
    let players: Vec<String> = r.members.iter().map(|(n, owner)| if *owner { format!("{n} ★") } else { n.clone() }).collect();
    let mut out = format!("{}: {}", r.name, players.join(", "));
    // The slots taken (a player's, a computer's), as the game's lobby lists them.
    for (i, s) in r.slots.iter().enumerate().filter(|(_, s)| s.kind == "player" || s.kind == "computer") {
        let who = if s.kind == "player" { s.name.clone() } else { text::computer_name(s.ai).to_string() };
        let team = match r.teams.get(s.team as usize) {
            Some(t) => t.clone(),
            None => text::t(Key::Team).replace("{n}", &(s.team as u32 + 1).to_string()),
        };
        out += &format!("\n{}. {who} — {team}, {}, {}, {}%", i + 1, text::color_name(s.color), text::race_name(&s.race), s.handicap);
    }
    match r.lobby.as_str() {
        "countdown" => out += &format!("\n{}", text::t(Key::StartsIn).replace("{n}", &r.left.to_string())),
        "go" => out += &format!("\n{}", text::t(Key::GameStarting)),
        _ => {}
    }
    for line in r.chat.iter().rev().take(6).rev() {
        out += "\n";
        out += line;
    }
    out
}

/// The status line for a folder (or none chosen).
pub fn status(game: Option<&Path>) -> (String, bool) {
    use text::Key;
    let v = |v: [u16; 4]| format!("{}.{}.{}.{}", v[0], v[1], v[2], v[3]);
    match game.map(check) {
        None => (text::t(Key::ChooseFolder).to_string(), false),
        Some(Game::NotTheGame) => (text::t(Key::NotTheGame).to_string(), false),
        Some(Game::Other(ver)) => (text::t(Key::OtherVersion).replace("{v}", &v(ver)), false),
        Some(Game::Ready(ver, _)) => (text::t(Key::Ready).replace("{v}", &v(ver)), true),
    }
}

fn main() {
    // The game runs on the main thread (game.rs): its stack 64 MB (Linux:
    // the limit raised, started again once; macOS and Windows: build.rs).
    wc3_run::os::big_stack();
    // `wc3-launcher run <folder> [arguments]`: the game alone, as wc3-run
    // plays it, with the launcher's settings (`tools.rs`).
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("run") {
        std::process::exit(tools::run(&args[2..]));
    }
    // `wc3-launcher join <game> [--start]`: a site's game joined without
    // the window, as its Join does (`WARRAFT_TOKEN`; the game's folder the
    // settings', or `WC3_GAME`): the lobby printed as it changes, the game
    // started after the countdown; `--start` (the owner) starts it.
    // `wc3-launcher sign-in`: Sign in without the window, the page's
    // address printed (to open in any browser); the token kept in the
    // settings as the window's.
    if args.get(1).map(String::as_str) == Some("sign-in") {
        match signin::sign_in(|page, opened| println!("{page}{}", opened.err().map(|e| format!("\n({e})")).unwrap_or_default())) {
            Ok(token) => {
                match Settings::set_token(Some(&token)) {
                    Ok(()) => println!("signed in{}", signin::me(&token).ok().flatten().map(|m| format!(" as {}", m.name)).unwrap_or_default()),
                    Err(e) => eprintln!("the settings: {e}"),
                }
            }
            Err(e) => eprintln!("{e}"),
        }
        return;
    }
    // `wc3-launcher drive ...`: a command to one started for tests.
    if args.get(1).map(String::as_str) == Some("drive") {
        std::process::exit(drive::client(&args[2..]));
    }
    if args.get(1).map(String::as_str) == Some("join") {
        let Some(token) = std::env::var("WARRAFT_TOKEN").ok().filter(|t| !t.is_empty()) else {
            return eprintln!("WARRAFT_TOKEN: the site's token");
        };
        let id = args.get(2).cloned().unwrap_or_default();
        let start = args.iter().any(|a| a == "--start");
        let l = lobby::Lobby::start(Some(token));
        let (dir, play) = lobby_game();
        l.join(&id, dir, play);
        let (mut last, mut was_in, mut started) = (String::new(), false, false);
        loop {
            let v = l.view();
            let now = format!("{}\n{}", v.said, v.room.as_ref().map(room_text).unwrap_or_default());
            if now != last {
                println!("--\n{now}");
                last = now;
            }
            if let Some(r) = &v.room {
                was_in = true;
                if start && !started && r.owner && r.lobby == "open" && r.map_ready && r.members.len() >= 2 {
                    started = true;
                    l.start_mine();
                }
            }
            if was_in && v.joined.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        return;
    }
    // Windows: an update downloaded last time installed first.
    update::at_start();
    #[cfg(target_os = "linux")]
    desktop::install();
    tools::install();
    game::prepare();
    drive::start();
    ui::run();
}

/// The tests that set the environment (HOME ...): one at a time.
#[cfg(test)]
pub static TEST_ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip() {
        let _env = TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("wc3-launcher-test-{}", std::process::id()));
        // SAFETY: the test's own process, one thread reading it.
        unsafe {
            std::env::set_var("HOME", &dir);
            std::env::set_var("APPDATA", &dir);
            std::env::set_var("XDG_CONFIG_HOME", &dir);
        }
        let path = PathBuf::from(r#"C:\Games\Warcraft III "1.26a", ру"#);
        let hide = vec![vec!["UjAPI".to_string(), "changelog".to_string()], vec!["Карта".to_string()]];
        let graphics = vec![("antialiasing".to_string(), "1".to_string()), ("shadows".to_string(), "0".to_string())];
        // A page's settings, loaded before signing in, saved after: the
        // token stays (the launcher signed out on its next start).
        let page = Settings::load();
        Settings::set_token(Some("t0k")).unwrap();
        page.save().unwrap();
        assert_eq!(Settings::load().token.as_deref(), Some("t0k"));
        Settings { game: Some(path.clone()), token: None, hide: hide.clone(), graphics: graphics.clone(), language: Some("zh".into()), chat_in_game: false, colors_to_site: true }.save().unwrap();
        assert_eq!(Settings::load().language.as_deref(), Some("zh"));
        assert!(Settings::load().colors_to_site);
        assert!(!Settings::load().chat_in_game);
        assert_eq!(Settings::load().graphics, graphics);
        assert_eq!(graphics::env(&Settings::load().graphics), vec![("WC3RUN_MSAA", "1".to_string()), ("WC3RUN_SHADOWS", "0".to_string())]);
        assert_eq!(Settings::load().token.as_deref(), Some("t0k"));
        assert_eq!(Settings::load().hide, hide);
        assert_eq!(Settings::load().game, Some(path));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn not_the_game() {
        assert_eq!(check(&std::env::temp_dir()), Game::NotTheGame);
    }
}
