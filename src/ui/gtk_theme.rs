//! The desktop's look on Linux: what GTK 4 alone doesn't take of it (the
//! theme, the font and the icons it does itself).
//!
//! - **Light or dark** (`color-scheme`, by the settings portal, as it
//!   changes): libadwaita follows it, GTK 4 before 4.20 doesn't.
//! - **The colours of `~/.config/gtk-4.0/gtk.css`**: the tools that colour
//!   a desktop (yami, matugen, pywal's templates, Gradience) write them
//!   under libadwaita's names (`window_bg_color`, `accent_bg_color` ...),
//!   which GTK 4's own theme doesn't read: laid over it here, each where
//!   it's defined. The user's own rules there still win (their priority is
//!   higher). libadwaita 1.6's way (`--window-bg-color`, `@media
//!   (prefers-color-scheme: dark)`), which GTK before 4.16 doesn't read,
//!   is read by the launcher itself (colors.rs `css_colors`) and given to
//!   GTK under the old names; GTK's complaints of it said as one line.

use gtk::prelude::*;
use gtk4 as gtk;

/// libadwaita's names and what each colours here; a rule is used when the
/// desktop defines all its names.
const RULES: &[(&[&str], &str)] = &[
    (&["window_bg_color", "window_fg_color"], "window { background-color: @window_bg_color; color: @window_fg_color; }
button { background-image: none; background-color: alpha(@window_fg_color, 0.08); color: @window_fg_color; text-shadow: none; box-shadow: none; }
button:hover { background-color: alpha(@window_fg_color, 0.14); }
button:active, button:checked { background-color: alpha(@window_fg_color, 0.22); }
switch { background-image: none; background-color: alpha(@window_fg_color, 0.2); }"),
    (&["view_bg_color", "view_fg_color"], "textview, textview text, list, listview, columnview, entry { background-image: none; background-color: @view_bg_color; color: @view_fg_color; }"),
    (&["sidebar_bg_color", "sidebar_fg_color"], ".navigation-sidebar { background-color: @sidebar_bg_color; color: @sidebar_fg_color; }"),
    (&["headerbar_bg_color", "headerbar_fg_color"], "headerbar { background-image: none; background-color: @headerbar_bg_color; color: @headerbar_fg_color; }"),
    (&["popover_bg_color", "popover_fg_color"], "popover > contents, popover > arrow { background-image: none; background-color: @popover_bg_color; color: @popover_fg_color; }"),
    (&["card_bg_color", "card_fg_color"], ".card { background: @card_bg_color; color: @card_fg_color; }
.card:hover { background: mix(@card_bg_color, @card_fg_color, 0.08); }"),
    (&["borders"], "separator { background-color: @borders; }
button, entry, textview, switch, popover > contents { border-color: @borders; }"),
    (&["accent_bg_color", "accent_fg_color"], "button.suggested-action { background-image: none; background-color: @accent_bg_color; color: @accent_fg_color; }
button.suggested-action:hover { background-color: mix(@accent_bg_color, @accent_fg_color, 0.1); }
switch:checked { background-image: none; background-color: @accent_bg_color; }
checkbutton check:checked, checkbutton radio:checked { background-image: none; background-color: @accent_bg_color; border-color: @accent_bg_color; color: @accent_fg_color; }
row:selected, .navigation-sidebar > row:selected { background-color: alpha(@accent_bg_color, 0.5); color: inherit; }
selection, text > selection { background-color: @accent_bg_color; color: @accent_fg_color; }
.going-on { color: @accent_bg_color; }"),
];

/// The rules whose names are all `defined`.
fn css(defined: impl Fn(&str) -> bool) -> String {
    RULES.iter().filter(|(names, _)| names.iter().all(|n| defined(n))).map(|(_, rules)| format!("{rules}\n")).collect()
}

/// The portal's `color-scheme` answer: 1 dark, 2 light, 0 no preference.
/// `Read` wraps the value in a variant of its own.
fn scheme(v: gtk::glib::Variant) -> Option<u32> {
    let mut v = v;
    while v.type_() == gtk::glib::VariantTy::VARIANT {
        v = v.as_variant()?;
    }
    v.get::<u32>()
}

/// GTK told; no preference leaves `settings.ini`'s.
fn prefer(scheme: Option<u32>) {
    if let (Some(s), Some(n @ (1 | 2))) = (gtk::Settings::default(), scheme) {
        s.set_gtk_application_prefer_dark_theme(n == 1);
    }
}

/// The user's theme CSS (`$XDG_CONFIG_HOME/gtk-4.0/gtk.css`, its
/// `@import`s from its folder): its colours by name (colors.rs
/// `css_colors`), the scheme GTK's in.
fn desktop_colors() -> std::collections::HashMap<String, [u8; 3]> {
    let dir = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))).map(|c| c.join("gtk-4.0"));
    let Some(dir) = dir else { return Default::default() };
    let Ok(css) = std::fs::read_to_string(dir.join("gtk.css")) else { return Default::default() };
    let dark = gtk::Settings::default().is_some_and(|s| s.is_gtk_application_prefer_dark_theme());
    crate::colors::css_colors(&css, dark, &|p: &str| std::fs::read_to_string(dir.join(p.trim_start_matches("file://"))).ok())
}

/// A colour of the theme by the first of `names` it has: the user's CSS
/// as the launcher reads it, else as GTK does.
fn named(window: &gtk::ApplicationWindow, desktop: &std::collections::HashMap<String, [u8; 3]>, names: &[&str]) -> Option<[u8; 3]> {
    #[allow(deprecated)]
    let ctx = window.style_context();
    names.iter().find_map(|n| {
        #[allow(deprecated)]
        let gtk = || ctx.lookup_color(n).map(|c| [c.red(), c.green(), c.blue()].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
        desktop.get(*n).copied().or_else(gtk)
    })
}

/// The launcher's look (colors.rs): the window's background, the panels',
/// the text, the accent and the borders as its theme has them
/// (libadwaita's names, a desktop's own colours among them, else GTK's own
/// theme's), dark or light by the background.
pub fn look(window: &gtk::ApplicationWindow) -> crate::colors::Look {
    let d = desktop_colors();
    let c = |names: &[&str]| named(window, &d, names);
    crate::colors::Look::of_colors(
        c(&["window_bg_color", "theme_bg_color"]).unwrap_or([0xf6, 0xf5, 0xf4]),
        c(&["accent_color", "accent_bg_color", "theme_selected_bg_color"]).unwrap_or([0x35, 0x84, 0xe4]),
        c(&["sidebar_bg_color", "view_bg_color", "card_bg_color", "theme_base_color"]),
        c(&["window_fg_color", "theme_fg_color"]),
        c(&["borders", "border_color", "unfocused_borders"]),
    )
}

/// GTK's complaints of the user's theme CSS (newer libadwaita's syntax it
/// doesn't read): counted, said once as one line (`install`), not each.
static THEME_ERRORS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Before GTK starts: its "Theme parser error" warnings counted, the rest
/// written as GLib does.
pub fn count_theme_errors() {
    gtk::glib::log_set_writer_func(|level, fields| {
        let message = fields.iter().find(|f| f.key() == "MESSAGE").and_then(|f| f.value_str());
        if level == gtk::glib::LogLevel::Warning && message.is_some_and(|m| m.starts_with("Theme parser error")) {
            THEME_ERRORS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return gtk::glib::LogWriterOutput::Handled;
        }
        gtk::glib::log_writer_default(level, fields)
    });
}

/// The desktop's look taken by `window`'s display, after the launcher's
/// own style (`install`ed once).
pub fn install(window: &gtk::ApplicationWindow) {
    use gtk::gio;
    const NAMESPACE: &str = "org.freedesktop.appearance";
    // A theme given by hand (`GTK_THEME=Adwaita:dark`) says it itself.
    if std::env::var_os("GTK_THEME").is_none()
        && let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
    {
        let (name, path, interface) = ("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings");
        let ask = (NAMESPACE, "color-scheme").to_variant();
        if let Ok(a) = bus.call_sync(Some(name), path, interface, "Read", Some(&ask), None, gio::DBusCallFlags::NONE, 1000, gio::Cancellable::NONE) {
            prefer(a.try_child_value(0).and_then(scheme));
        }
        #[allow(deprecated)]
        bus.signal_subscribe(Some(name), Some(interface), Some("SettingChanged"), Some(path), Some(NAMESPACE), gio::DBusSignalFlags::NONE, |_, _, _, _, _, v| {
            if v.try_child_value(1).and_then(|k| k.get::<String>()).as_deref() == Some("color-scheme") {
                prefer(v.try_child_value(2).and_then(scheme));
            }
        });
    }
    // The colours GTK didn't take of the user's CSS (libadwaita 1.6's
    // `--window-bg-color` ...) given to it under libadwaita's old names.
    let desktop = desktop_colors();
    #[allow(deprecated)]
    let known = |n: &str| window.style_context().lookup_color(n).is_some();
    let mut defined: Vec<&String> = desktop.keys().filter(|n| !known(n)).collect();
    defined.sort();
    let mut rules: String = defined.iter().map(|n| {
        let c = desktop[*n];
        format!("@define-color {n} #{:02x}{:02x}{:02x};\n", c[0], c[1], c[2])
    }).collect();
    rules += &css(|n| known(n) || desktop.contains_key(n));
    let errors = THEME_ERRORS.swap(0, std::sync::atomic::Ordering::Relaxed);
    if errors > 0 {
        eprintln!("gtk.css: {errors} rules this GTK ({}.{}) can't read (a newer libadwaita's); its colours read by the launcher: {}", gtk::major_version(), gtk::minor_version(), desktop.len());
    }
    if !rules.is_empty() {
        let p = gtk::CssProvider::new();
        p.load_from_data(&rules);
        gtk::style_context_add_provider_for_display(&WidgetExt::display(window), &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_colours_defined() {
        assert_eq!(css(|_| false), "");
        let c = css(|n| n == "borders" || n == "view_bg_color");
        assert!(c.contains("@borders") && !c.contains("@view_bg_color"));
        // Each rule names only the colours it waits for.
        for (names, rules) in RULES {
            for at in rules.split('@').skip(1) {
                let name: String = at.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                assert!(names.contains(&name.as_str()), "{name}");
            }
        }
    }

    #[test]
    fn the_portals_answer() {
        assert_eq!(scheme(1u32.to_variant().to_variant().to_variant()), Some(1));
        assert_eq!(scheme("x".to_variant()), None);
    }
}
