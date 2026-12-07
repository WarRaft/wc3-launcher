//! The game in the launcher's window (macOS): wc3-run as a library, in
//! the launcher's process, drawing in a view of its window and taking its
//! events from there (wc3-run's `host/embed.rs`). One process from the
//! lobby to the game's end: the site's connection (the lobby, the game's
//! WebSocket) never handed over; the launcher's views can be laid over
//! the game (a chat).
//!
//! The game runs on the main thread (AppKit's events are taken there, at
//! the game's own pumps), from a timer of the window's. Its memory is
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

/// A game asked for: War3.exe, wc3-run's settings (`WC3RUN_JOIN` ...).
pub struct Asked {
    pub exe: PathBuf,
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
        Err(e) => eprintln!("wc3-launcher: no memory for the game ({e}): it runs by wc3-run"),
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
pub fn ask(exe: PathBuf, env: Vec<(&'static str, String)>) {
    if !running() {
        *ASKED.lock().unwrap() = Some(Asked { exe, env });
    }
}

pub fn asked() -> Option<Asked> {
    ASKED.lock().unwrap().take()
}

/// The game run in `view` (an `NSView` of the window), on the main thread;
/// it never returns: when the game ends the launcher starts again.
pub fn run(a: Asked, view: *mut std::ffi::c_void) -> ! {
    RUNNING.store(true, Ordering::Relaxed);
    for (k, v) in &a.env {
        // SAFETY: set on the main thread before the game reads them; the
        // launcher's other threads don't read the environment.
        unsafe { std::env::set_var(k, v) };
    }
    if let Some(dir) = a.exe.parent() {
        let _ = std::env::set_current_dir(dir);
    }
    crate::report::in_process(&a.exe, &a.env);
    wc3_run::win::host::embed(view);
    wc3_run::win::on_exit(|code| {
        log::info!("the game left ({code}): the launcher again");
        crate::report::in_process_ended(code);
        restart()
    });
    match CPU.with_borrow_mut(|c| c.take()) {
        Some(mut cpu) => {
            if let Err(e) = wc3_run::play(&mut cpu, &a.exe, &[]) {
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
fn restart() -> ! {
    use std::os::unix::process::CommandExt;
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from(std::env::args().next().unwrap_or_default()));
    let mut c = std::process::Command::new(&exe);
    c.args(std::env::args().skip(1)).env_remove("WC3RUN_JOIN").env_remove("WC3RUN_UDP_PORT");
    let e = c.exec();
    eprintln!("wc3-launcher: not started again ({}): {e}", exe.display());
    std::process::exit(1)
}
