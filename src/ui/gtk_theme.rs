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
//!   higher).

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

thread_local! {
    /// The desktop's dark or light (the portal's last word), and the
    /// site's colours laid over everything when they're chosen.
    static SCHEME: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    static SITE: std::cell::RefCell<Option<gtk::CssProvider>> = const { std::cell::RefCell::new(None) };
    static SITE_DARK: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// GTK told; no preference leaves `settings.ini`'s. The site's colours,
/// when chosen, say it themselves.
fn prefer(scheme: Option<u32>) {
    SCHEME.set(scheme.or(SCHEME.get()));
    if SITE_DARK.get().is_some() {
        return;
    }
    if let (Some(s), Some(n @ (1 | 2))) = (gtk::Settings::default(), scheme) {
        s.set_gtk_application_prefer_dark_theme(n == 1);
    }
}

/// The desktop is dark (its portal's word, else GTK's setting).
pub fn system_dark() -> bool {
    match SCHEME.get() {
        Some(1) => true,
        Some(2) => false,
        _ => SITE_DARK.get().is_none() && gtk::Settings::default().is_some_and(|s| s.is_gtk_application_prefer_dark_theme()),
    }
}

/// The site's colours (colors.rs) as libadwaita's names, `RULES` laid
/// with them over the desktop's and the user's own; none: those again.
pub fn site(window: &gtk::ApplicationWindow, palette: Option<crate::colors::Palette>) {
    use crate::colors::Palette;
    let display = WidgetExt::display(window);
    if let Some(old) = SITE.take() {
        gtk::style_context_remove_provider_for_display(&display, &old);
    }
    let Some(p) = palette else {
        SITE_DARK.set(None);
        prefer(SCHEME.get());
        return;
    };
    SITE_DARK.set(Some(p.dark));
    if let Some(s) = gtk::Settings::default() {
        s.set_gtk_application_prefer_dark_theme(p.dark);
    }
    let c = Palette::css;
    let mut text = String::new();
    for (names, color) in [
        (&["window_bg_color"][..], c(p.back)),
        (&["view_bg_color", "sidebar_bg_color", "headerbar_bg_color", "popover_bg_color", "card_bg_color"], c(p.block)),
        (&["window_fg_color", "view_fg_color", "sidebar_fg_color", "headerbar_fg_color", "popover_fg_color", "card_fg_color"], c(p.text)),
        (&["borders"], format!("alpha({}, 0.25)", c(p.muted))),
        (&["accent_bg_color"], c(p.link)),
        (&["accent_fg_color"], c(p.back)),
    ] {
        for n in names {
            text += &format!("@define-color {n} {color};\n");
        }
    }
    text += &css(|_| true);
    text += &format!(".dim-label {{ color: {}; opacity: 1; }}\n", c(p.muted));
    let provider = gtk::CssProvider::new();
    provider.load_from_data(&text);
    // Over the user's gtk.css too: chosen here.
    gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_USER + 1);
    SITE.set(Some(provider));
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
    #[allow(deprecated)]
    let rules = css(|n| window.style_context().lookup_color(n).is_some());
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
