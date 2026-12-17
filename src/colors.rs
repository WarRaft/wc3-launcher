//! The site's colours in the launcher (`[launcher] colors=site`): the
//! theme a signed-in user keeps with their account (website-rs theme.js:
//! light, dark or the system's; each theme's background and accent), made
//! into the same colours the site's pages are (website-rs main.css's
//! OKLCH: the background's lightness held in a band, its chroma low; the
//! text the background's hue; muted text a mix; links the accent's hue at
//! the theme's lightness).

use serde_json::Value;

/// The theme as the account keeps it (`/api/me`'s `theme`).
#[derive(Clone, Debug, PartialEq)]
pub struct SiteTheme {
    /// `light`, `dark`, `auto` (the system's).
    pub mode: String,
    pub light: [u8; 3],
    pub dark: [u8; 3],
    pub accent_light: [u8; 3],
    pub accent_dark: [u8; 3],
}

/// `#rrggbb`.
fn hex(v: &Value) -> Option<[u8; 3]> {
    let s = v.as_str()?.strip_prefix('#').filter(|s| s.len() == 6)?;
    let b = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    Some([b(0)?, b(2)?, b(4)?])
}

impl SiteTheme {
    pub fn of(v: &Value) -> Option<SiteTheme> {
        Some(SiteTheme {
            mode: v["mode"].as_str().filter(|m| matches!(*m, "light" | "dark" | "auto"))?.to_string(),
            light: hex(&v["light"])?,
            dark: hex(&v["dark"])?,
            accent_light: hex(&v["accent-light"])?,
            accent_dark: hex(&v["accent-dark"])?,
        })
    }

    /// Dark or not: its mode, `auto` the system's (`system_dark`).
    pub fn dark(&self, system_dark: bool) -> bool {
        match self.mode.as_str() {
            "dark" => true,
            "light" => false,
            _ => system_dark,
        }
    }

    /// The colours shown, dark or light.
    pub fn palette(&self, dark: bool) -> Palette {
        let (base, accent) = if dark { (self.dark, self.accent_dark) } else { (self.light, self.accent_light) };
        let [l, c, h] = oklch(base);
        // As main.css's :root.light / :root.dark.
        let (back, block, text, muted, link) = if dark {
            let back = [l.clamp(0.14, 0.32), c.min(0.06), h];
            let block = [back[0] + 0.06, back[1], h];
            let text = [0.93, back[1].min(0.02), h];
            let [_, ac, ah] = oklch(accent);
            (back, block, text, mix(text, block, 0.62), [0.78, ac.clamp(0.06, 0.13), ah])
        } else {
            let back = [l.clamp(0.78, 0.96), c.min(0.08), h];
            let block = [back[0] + 0.05, back[1], h];
            let text = [0.2, back[1].min(0.03), h];
            let [_, ac, ah] = oklch(accent);
            (back, block, text, mix(text, block, 0.54), [0.45, ac.clamp(0.06, 0.16), ah])
        };
        Palette { dark, back: srgb(back), block: srgb(block), text: srgb(text), muted: srgb(muted), link: srgb(link) }
    }
}

/// The colours a window is drawn in (sRGB).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    /// The window's background (the site's page).
    pub back: [u8; 3],
    /// A block on it (the site's posts, here lists and fields).
    pub block: [u8; 3],
    pub text: [u8; 3],
    pub muted: [u8; 3],
    /// The accent: links, what's chosen, what's going on.
    pub link: [u8; 3],
}

impl Palette {
    /// `#rrggbb` of one (GTK's CSS).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn css(c: [u8; 3]) -> String {
        format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
    }
}

/// CSS's `color-mix(in oklch, a p, b)`: the hue the shorter way.
fn mix(a: [f64; 3], b: [f64; 3], p: f64) -> [f64; 3] {
    let mut dh = b[2] - a[2];
    if dh > 180.0 {
        dh -= 360.0;
    } else if dh < -180.0 {
        dh += 360.0;
    }
    let q = 1.0 - p;
    [a[0] * p + b[0] * q, a[1] * p + b[1] * q, (a[2] + dh * q).rem_euclid(360.0)]
}

fn to_linear(c: u8) -> f64 {
    let c = c as f64 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn from_linear(c: f64) -> u8 {
    let c = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (c.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// sRGB → OKLCH (L 0–1, C, H degrees): Björn Ottosson's OKLab.
fn oklch(c: [u8; 3]) -> [f64; 3] {
    let [r, g, b] = c.map(to_linear);
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    let ll = 0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s;
    let a = 1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s;
    let bb = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s;
    [ll, a.hypot(bb), bb.atan2(a).to_degrees().rem_euclid(360.0)]
}

/// OKLCH → sRGB, out of gamut clipped (as browsers draw it).
fn srgb([ll, c, h]: [f64; 3]) -> [u8; 3] {
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let l = (ll + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m = (ll - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s = (ll - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
    [
        from_linear(4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s),
        from_linear(-1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s),
        from_linear(-0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701 * s),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklch_both_ways() {
        for c in [[0x18, 0x19, 0x1a], [0xcc, 0xcc, 0xcc], [0x25, 0x63, 0xeb], [0x60, 0xa5, 0xfa], [255, 0, 0]] {
            let back = srgb(oklch(c));
            assert!(c.iter().zip(back).all(|(a, b)| a.abs_diff(b) <= 1), "{c:?} {back:?}");
        }
    }

    #[test]
    fn the_sites_default_dark() {
        let t = SiteTheme::of(&serde_json::json!({"mode": "auto", "light": "#cccccc", "dark": "#18191a", "accent-light": "#2563eb", "accent-dark": "#60a5fa"})).unwrap();
        assert!(t.dark(true) && !t.dark(false));
        let p = t.palette(true);
        // A dark background, light text, a blue link.
        assert!(p.text.iter().all(|&v| v > 220), "{p:?}");
        assert!(p.back.iter().all(|&v| v < 60), "{p:?}");
        assert!(p.link[2] > p.link[0], "blue: {p:?}");
        assert!(!t.palette(false).text.iter().any(|&v| v > 60));
        assert_eq!(SiteTheme::of(&serde_json::json!({"mode": "x"})), None);
    }
}
