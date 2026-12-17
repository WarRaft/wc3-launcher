//! The game in the launcher's window: wc3-run as a library, in the
//! launcher's process, drawing in its window: macOS a view of it (its
//! events taken from AppKit's queue: wc3-run's `host/embed.rs`), Linux a
//! Wayland subsurface or an X11 child window over a widget of GTK's (the
//! widget's events given to the game: `host/embed_linux.rs`), Windows a
//! child window of winit's (its events its own). One process from the
//! lobby to the game's end: the site's connection (the lobby, the game's
//! WebSocket) never handed over; the launcher's views can be laid over
//! the game (a chat).
//!
//! The game runs on the main thread (the window's events are taken there,
//! at the game's own pumps), from a timer of the window's. Its memory is
//! reserved first of all, before AppKit maps into the low 4 GB
//! ([`prepare`]). A game run leaves its state in the process: when it ends
//! the launcher starts itself again (the same window, as it was opened).

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    static CPU: RefCell<Option<wc3_run::cpu::Backend>> = const { RefCell::new(None) };
}

/// A window to play in: the launcher's (not `join` from a terminal).
static WINDOW: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
static ASKED: Mutex<Option<Asked>> = Mutex::new(None);
/// The variables set for the game: not the launcher's when it starts again.
static SET: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// A game asked for: its folder, wc3-run's settings (`WC3RUN_JOIN` ...).
pub struct Asked {
    pub folder: PathBuf,
    pub env: Vec<(&'static str, String)>,
}

/// The game's memory reserved and a log for it: on the main thread, before
/// the window.
pub fn prepare() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,cranelift_jit=warn,cranelift_codegen=warn")).init();
    match wc3_run::cpu::new() {
        Ok(c) => {
            CPU.with_borrow_mut(|x| *x = Some(c));
            WINDOW.store(true, Ordering::Relaxed);
        }
        Err(e) => eprintln!("wc3-launcher: no memory for the game ({e}): it runs in a process of its own"),
    }
}

/// Whether the game is played in the window.
pub fn in_window() -> bool {
    WINDOW.load(Ordering::Relaxed)
}

pub fn running() -> bool {
    RUNNING.load(Ordering::Relaxed)
}

/// The game asked for (any thread): the window's timer starts it.
pub fn ask(folder: PathBuf, env: Vec<(&'static str, String)>) {
    if !running() {
        *ASKED.lock().unwrap() = Some(Asked { folder, env });
    }
}

pub fn asked() -> Option<Asked> {
    ASKED.lock().unwrap().take()
}

/// The game run in the window (its place given to wc3-run first: `embed`),
/// on the main thread; it never returns: when the game ends the launcher
/// starts again.
pub fn run(a: Asked) -> ! {
    RUNNING.store(true, Ordering::Relaxed);
    *SET.lock().unwrap() = a.env.iter().map(|(k, _)| *k).collect();
    for (k, v) in &a.env {
        // SAFETY: set on the main thread before the game reads them; the
        // launcher's other threads don't read the environment.
        unsafe { std::env::set_var(k, v) };
    }
    let _ = std::env::set_current_dir(&a.folder);
    crate::report::in_process(&a.folder, &a.env);
    wc3_run::win::on_exit(|code| {
        log::info!("the game left ({code}): the launcher again");
        crate::report::in_process_ended(code);
        restart()
    });
    wc3_run::game::assets::fetch_by(crate::lobby::fetch_assets);
    match CPU.with_borrow_mut(|c| c.take()) {
        Some(mut cpu) => {
            if let Err(e) = wc3_run::play(&mut cpu, &a.folder, &[]) {
                eprintln!("wc3-launcher: the game: {e}");
            }
        }
        None => eprintln!("wc3-launcher: no memory for the game"),
    }
    restart()
}

/// The window's close or Quit while the game runs: the game asked (as its
/// own window's close: in a game it asks first).
pub fn close() {
    wc3_run::win::host::ask_close();
}

/// The launcher started again in this process (its arguments, not the
/// game's settings).
pub fn restart() -> ! {
    // An AppImage by its file (the one mounted may be older).
    let image = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file());
    let exe = image.or_else(|| std::env::current_exe().ok()).unwrap_or_else(|| PathBuf::from(std::env::args().next().unwrap_or_default()));
    let mut c = std::process::Command::new(&exe);
    c.args(std::env::args().skip(1)).env_remove("WC3_LAUNCHER_PLAY");
    for k in SET.lock().unwrap().iter() {
        c.env_remove(k);
    }
    #[cfg(unix)]
    let e = std::os::unix::process::CommandExt::exec(&mut c);
    // Windows: no exec; a new launcher, this one gone.
    #[cfg(windows)]
    let e = match c.spawn() {
        Ok(_) => std::process::exit(0),
        Err(e) => e,
    };
    eprintln!("wc3-launcher: not started again ({}): {e}", exe.display());
    std::process::exit(1)
}
