//! The game's graphics, chosen on the Settings page: wc3-run's own
//! (`WC3RUN_MSAA` ...), kept in `launcher.bni`'s `[graphics]` (a value
//! only where it isn't wc3-run's default) and given to the game as its
//! environment when it starts.

/// One of the game's settings: its key in `[graphics]`, wc3-run's
/// variable, its words (English, Russian), its choices.
pub struct Setting {
    pub key: &'static str,
    pub env: &'static str,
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
        key: "antialiasing",
        env: "WC3RUN_MSAA",
        title: ("Antialiasing", "Сглаживание", "抗锯齿"),
        kind: Kind::Choice(&[("Off", "Выкл.", "关", "1"), ("2×", "2×", "2×", "2"), ("4×", "4×", "4×", ""), ("8×", "8×", "8×", "8")]),
    },
    Setting {
        key: "texture_filtering",
        env: "WC3RUN_ANISO",
        title: ("Texture filtering", "Фильтрация текстур", "纹理过滤"),
        kind: Kind::Choice(&[("Bilinear", "Билинейная", "双线性", "1"), ("Anisotropic 4×", "Анизотропная 4×", "各向异性 4×", "4"), ("Anisotropic 8×", "Анизотропная 8×", "各向异性 8×", "8"), ("Anisotropic 16×", "Анизотропная 16×", "各向异性 16×", "")]),
    },
    Setting {
        key: "sharpness",
        env: "WC3RUN_SHARPEN",
        title: ("Sharpening", "Повышение резкости", "锐化"),
        kind: Kind::Choice(&[("Off", "Выкл.", "关", "0"), ("Low", "Низкое", "低", "0.25"), ("Medium", "Среднее", "中", ""), ("High", "Высокое", "高", "0.75"), ("Highest", "Максимальное", "最高", "1")]),
    },
    Setting { key: "shadows", env: "WC3RUN_SHADOWS", title: ("Shadows from the sun", "Тени от солнца", "阳光阴影"), kind: Kind::Switch },
    Setting {
        key: "shadow_strength",
        env: "WC3RUN_SHADOW_STRENGTH",
        title: ("Shadow darkness", "Плотность теней", "阴影浓度"),
        kind: Kind::Choice(&[("As the map sets", "Как задано в карте", "按地图设定", ""), ("Light", "Светлые", "浅", "0.3"), ("Medium", "Средние", "中", "0.5"), ("Dark", "Тёмные", "深", "0.7")]),
    },
    Setting { key: "contact_shadows", env: "WC3RUN_CONTACT", title: ("Contact shadows", "Контактные тени", "接触阴影"), kind: Kind::Switch },
    Setting { key: "ambient_occlusion", env: "WC3RUN_SSAO", title: ("Ambient occlusion", "Затенение окружения (SSAO)", "环境光遮蔽 (SSAO)"), kind: Kind::Switch },
    Setting { key: "reflections", env: "WC3RUN_REFLECTIONS", title: ("Reflections in water", "Отражения в воде", "水面反射"), kind: Kind::Switch },
    Setting { key: "pixel_lights", env: "WC3RUN_PIXEL_LIGHTS", title: ("Per-pixel lighting", "Попиксельное освещение", "逐像素光照"), kind: Kind::Switch },
    Setting { key: "smooth_foliage", env: "WC3RUN_A2C", title: ("Smooth foliage edges", "Сглаживание краёв листвы", "平滑树叶边缘"), kind: Kind::Switch },
];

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

/// The game's environment for the settings kept: a variable each one not
/// wc3-run's default.
pub fn env(kept: &[(String, String)]) -> Vec<(&'static str, String)> {
    SETTINGS.iter().filter_map(|s| kept.iter().find(|(k, _)| k == s.key).map(|(_, v)| (s.env, v.clone()))).collect()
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
        assert!(env(&kept).is_empty());
    }

    #[test]
    fn chosen_given() {
        let mut kept = Vec::new();
        choose(&mut kept, 0, 0); // antialiasing off
        choose(&mut kept, 3, 0); // shadows off
        assert_eq!(env(&kept), vec![("WC3RUN_MSAA", "1".to_string()), ("WC3RUN_SHADOWS", "0".to_string())]);
        assert_eq!(shown(&kept, 0), 0);
        assert_eq!(shown(&kept, 3), 0);
        choose(&mut kept, 3, 1);
        assert_eq!(env(&kept), vec![("WC3RUN_MSAA", "1".to_string())]);
    }
}
