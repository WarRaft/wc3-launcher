//! Each system's own interface: one window in three columns (the menu,
//! its page, the chat), what it shows worked out in `common` and drawn by
//! the system's file.

mod common;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::run;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::run;

#[cfg(target_os = "linux")]
mod gtk;
#[cfg(target_os = "linux")]
mod gtk_theme;
#[cfg(target_os = "linux")]
pub use gtk::run;
