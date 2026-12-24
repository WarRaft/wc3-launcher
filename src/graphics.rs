//! The game's graphics, chosen on the Settings page: wc3-run's own
//! (`WC3RUN_MSAA` ...), kept in `launcher.bni`'s `[graphics]` (a value
//! only where it isn't wc3-run's default) and given to the game as its
//! environment when it starts (`wc3_run::user::env`).

/// One of the game's settings: its key in `[graphics]` (wc3-run's
/// variable for it: `wc3_run::user::GRAPHICS`), its words (English, Russian), its choices.
pub struct Setting {
    pub key: &'static str,
    pub title: (&'static str, &'static str, &'static str),
    pub kind: Kind,
}

pub enum Kind {
    /// On (wc3-run's default: nothing given) or off (`0`).
    Switch,
    /// Choices: their words and the value given; `""` is wc3-run's
    /// default (nothing given), the one chosen when none is kept.
    Choice(&'static [(&'static str, &'static str, &'static str, &'static str)]),
}

/// The settings, in the page's order.
pub const SETTINGS: &[Setting] = &[
    Setting {
        key: SCREEN,
        title: ("The game", "Игра", "游戏"),
        kind: Kind::Choice(&[("In a window", "В окне", "窗口", ""), ("Full screen (Alt+Enter)", "На весь экран (Alt+Enter)", "全屏 (Alt+Enter)", "1")]),
    },
    Setting {
        key: "antialiasing",
        title: ("Antialiasing", "Сглаживание", "抗锯齿"),
        kind: Kind::Choice(&[("Off", "Выкл.", "关", "1"), ("2×", "2×", "2×", "2"), ("4×", "4×", "4×", ""), ("8×", "8×", "8×", "8")]),
    },
    Setting {
        key: "texture_filtering",
        title: ("Texture filtering", "Фильтрация текстур", "纹理过滤"),
        kind: Kind::Choice(&[("Bilinear", "Билинейная", "双线性", "1"), ("Anisotropic 4×", "Анизотропная 4×", "各向异性 4×", "4"), ("Anisotropic 8×", "Анизотропная 8×", "各向异性 8×", "8"), ("Anisotropic 16×", "Анизотропная 16×", "各向异性 16×", "")]),
    },
    Setting {
        key: "sharpness",
        title: ("Sharpening", "Повышение резкости", "锐化"),
        kind: Kind::Choice(&[("Off", "Выкл.", "关", "0"), ("Low", "Низкое", "低", "0.25"), ("Medium", "Среднее", "中", ""), ("High", "Высокое", "高", "0.75"), ("Highest", "Максимальное", "最高", "1")]),
    },
    Setting { key: "shadows", title: ("Shadows from the sun", "Тени от солнца", "阳光阴影"), kind: Kind::Switch },
    Setting {
        key: "shadow_strength",
        title: ("Shadow darkness", "Плотность теней", "阴影浓度"),
        kind: Kind::Choice(&[("As the map sets", "Как задано в карте", "按地图设定", ""), ("Light", "Светлые", "浅", "0.3"), ("Medium", "Средние", "中", "0.5"), ("Dark", "Тёмные", "深", "0.7")]),
    },
    Setting { key: "contact_shadows", title: ("Contact shadows", "Контактные тени", "接触阴影"), kind: Kind::Switch },
    Setting { key: "ambient_occlusion", title: ("Ambient occlusion", "Затенение окружения (SSAO)", "环境光遮蔽 (SSAO)"), kind: Kind::Switch },
    Setting { key: "reflections", title: ("Reflections in water", "Отражения в воде", "水面反射"), kind: Kind::Switch },
    Setting { key: "pixel_lights", title: ("Per-pixel lighting", "Попиксельное освещение", "逐像素光照"), kind: Kind::Switch },
    Setting { key: "all_lights", title: ("Every light source at once", "Все источники света сразу", "同时显示所有光源"), kind: Kind::Switch },
    Setting { key: "smooth_foliage", title: ("Smooth foliage edges", "Сглаживание краёв листвы", "平滑树叶边缘"), kind: Kind::Switch },
];

/// The launcher's own among them (not the game's environment): the window
/// on the whole screen while the game's in it.
const SCREEN: &str = "screen";

/// Whether the game is played on the whole screen.
pub fn full_screen(kept: &[(String, String)]) -> bool {
    kept.iter().any(|(k, v)| k == SCREEN && v == "1")
}

/// The whole screen taken or left while playing: kept for the next game.
pub fn set_full_screen(settings: &mut crate::Settings, on: bool) {
    if full_screen(&settings.graphics) != on {
        choose(&mut settings.graphics, 0, usize::from(on));
        if let Err(e) = settings.save() {
            log::warn!("the settings not saved: {e}");
        }
    }
}

/// Words in the interface's language (English, Russian, Chinese).
pub fn words(w: (&'static str, &'static str, &'static str)) -> &'static str {
    crate::text::pick(w.0, w.1, w.2)
}

impl Setting {
    /// The choices' words (a switch: none).
    pub fn choices(&self) -> Vec<&'static str> {
        match self.kind {
            Kind::Switch => Vec::new(),
            Kind::Choice(c) => c.iter().map(|&(en, ru, zh, _)| words((en, ru, zh))).collect(),
        }
    }

    /// The choice shown for the value kept (`None`: the default).
    pub fn chosen(&self, kept: Option<&str>) -> usize {
        match self.kind {
            Kind::Switch => usize::from(kept != Some("0")),
            Kind::Choice(c) => c.iter().position(|x| Some(x.3) == kept).or_else(|| c.iter().position(|x| x.3.is_empty())).unwrap_or(0),
        }
    }

    /// The value kept for choice `i` (a switch: 1 on, 0 off); `None`:
    /// the default, nothing kept.
    pub fn value(&self, i: usize) -> Option<&'static str> {
        match self.kind {
            Kind::Switch => (i == 0).then_some("0"),
            Kind::Choice(c) => c.get(i).map(|x| x.3).filter(|v| !v.is_empty()),
        }
    }
}

/// Setting `at` chosen as `i` (on the page): kept, or taken out for the
/// default.
pub fn choose(kept: &mut Vec<(String, String)>, at: usize, i: usize) {
    let Some(s) = SETTINGS.get(at) else { return };
    kept.retain(|(k, _)| k != s.key);
    if let Some(v) = s.value(i) {
        kept.push((s.key.to_string(), v.to_string()));
    }
}

/// The choice shown for setting `at`.
pub fn shown(kept: &[(String, String)], at: usize) -> usize {
    let s = &SETTINGS[at];
    s.chosen(kept.iter().find(|(k, _)| k == s.key).map(|(_, v)| v.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_give_nothing() {
        let mut kept = Vec::new();
        for (at, s) in SETTINGS.iter().enumerate() {
            let i = shown(&kept, at);
            choose(&mut kept, at, i);
            assert!(kept.is_empty(), "{}", s.key);
        }
        // Each one but the launcher's own is known to wc3-run.
        assert!(SETTINGS.iter().skip(1).map(|s| s.key).eq(wc3_run::user::GRAPHICS.iter().map(|g| g.0)));
    }

    #[test]
    fn chosen_given() {
        let mut kept = Vec::new();
        choose(&mut kept, 1, 0); // antialiasing off
        choose(&mut kept, 4, 0); // shadows off
        assert_eq!(kept, vec![("antialiasing".to_string(), "1".to_string()), ("shadows".to_string(), "0".to_string())]);
        assert_eq!(shown(&kept, 1), 0);
        assert_eq!(shown(&kept, 4), 0);
        choose(&mut kept, 4, 1);
        assert_eq!(kept, vec![("antialiasing".to_string(), "1".to_string())]);
        assert!(!full_screen(&kept));
        choose(&mut kept, 0, 1);
        assert!(full_screen(&kept));
    }
}
