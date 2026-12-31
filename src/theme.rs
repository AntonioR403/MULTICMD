//! Colours, presets and the user's personal settings (saved between runs).

use eframe::egui::Color32;
use std::path::PathBuf;
use std::sync::{LazyLock, RwLock};

#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub bg: Color32,
    pub sidebar: Color32,
    pub hover: Color32,
    pub line: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub bad: Color32,
    pub selection: Color32,
    pub cursor: Color32,
    pub ansi: [Color32; 16],
}

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

const ANSI_DARK: [Color32; 16] = [
    c(24, 24, 27),
    c(222, 110, 110),
    c(126, 196, 150),
    c(222, 190, 120),
    c(118, 156, 222),
    c(190, 142, 214),
    c(112, 196, 200),
    c(200, 200, 204),
    c(92, 92, 100),
    c(240, 134, 134),
    c(150, 218, 172),
    c(240, 212, 144),
    c(144, 180, 240),
    c(210, 166, 230),
    c(140, 216, 220),
    c(244, 244, 246),
];

const ANSI_LIGHT: [Color32; 16] = [
    c(40, 40, 44),
    c(188, 56, 56),
    c(40, 128, 80),
    c(158, 112, 20),
    c(40, 90, 178),
    c(130, 70, 170),
    c(30, 130, 140),
    c(84, 84, 92),
    c(110, 110, 118),
    c(210, 76, 76),
    c(52, 150, 98),
    c(180, 130, 30),
    c(60, 112, 205),
    c(150, 90, 190),
    c(40, 150, 160),
    c(30, 30, 34),
];

pub struct Preset {
    pub name: &'static str,
    pub light: bool,
    pub pal: Palette,
}

pub fn presets() -> Vec<Preset> {
    let dark = |name, bg, side, hover, line, text, dim, accent, sel| Preset {
        name,
        light: false,
        pal: Palette { bg, sidebar: side, hover, line, text, dim, accent, bad: c(222, 110, 110), selection: sel, cursor: text, ansi: ANSI_DARK },
    };
    let light = |name, bg, side, hover, line, text, dim, accent, sel| Preset {
        name,
        light: true,
        pal: Palette { bg, sidebar: side, hover, line, text, dim, accent, bad: c(190, 60, 60), selection: sel, cursor: text, ansi: ANSI_LIGHT },
    };
    vec![
        dark("Graphite", c(14, 14, 16), c(18, 18, 20), c(28, 28, 31), c(36, 36, 40), c(230, 227, 220), c(128, 128, 136), c(216, 180, 126), c(70, 62, 48)),
        dark("Midnight", c(10, 14, 24), c(13, 18, 30), c(24, 32, 50), c(32, 42, 64), c(220, 228, 244), c(120, 134, 164), c(110, 168, 255), c(36, 56, 94)),
        dark("Forest", c(12, 17, 15), c(15, 22, 19), c(25, 36, 31), c(34, 48, 42), c(222, 234, 226), c(120, 144, 130), c(110, 214, 160), c(34, 72, 54)),
        dark("Plum", c(20, 14, 22), c(25, 18, 28), c(38, 28, 44), c(52, 38, 60), c(238, 226, 240), c(150, 128, 156), c(236, 136, 190), c(78, 40, 76)),
        dark("Black", c(0, 0, 0), c(8, 8, 8), c(22, 22, 22), c(40, 40, 40), c(240, 240, 240), c(130, 130, 130), c(255, 255, 255), c(60, 60, 60)),
        light("Paper", c(250, 248, 243), c(241, 238, 231), c(230, 226, 217), c(218, 213, 203), c(40, 38, 34), c(118, 112, 102), c(190, 98, 58), c(232, 214, 190)),
        light("Snow", c(255, 255, 255), c(244, 246, 249), c(232, 236, 242), c(220, 225, 233), c(28, 32, 40), c(104, 112, 128), c(38, 100, 220), c(200, 220, 250)),
        light("Mint", c(247, 252, 249), c(236, 246, 240), c(222, 238, 229), c(207, 226, 215), c(26, 40, 34), c(96, 122, 108), c(24, 150, 104), c(190, 232, 210)),
        light("Sand", c(244, 237, 224), c(234, 225, 209), c(222, 211, 192), c(208, 196, 174), c(52, 44, 34), c(128, 114, 94), c(160, 108, 40), c(226, 204, 160)),
    ]
}

pub fn default_palette(light: bool) -> Palette {
    presets().into_iter().find(|p| p.light == light).unwrap().pal
}

static PAL: LazyLock<RwLock<Palette>> = LazyLock::new(|| RwLock::new(default_palette(false)));

pub fn pal() -> Palette {
    *PAL.read().unwrap()
}

pub fn set_pal(p: Palette) {
    *PAL.write().unwrap() = p;
}

// ------------------------------------------------------------ settings

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CursorStyle {
    Block,
    Bar,
    Underline,
}

#[derive(Clone, PartialEq)]
pub struct Settings {
    pub light: bool,
    pub dark_pal: Palette,
    pub light_pal: Palette,
    pub font_size: f32,
    pub line_h: f32,
    pub ui_scale: f32,
    pub sidebar_w: f32,
    pub radius: u8,
    pub cursor: CursorStyle,
    pub mono_path: String, // empty = default terminal font
    pub custom_fonts: Vec<String>, // fonts added by the user
    pub pane_lines: bool,
    pub focus_bar: bool,
    pub lang: crate::i18n::Lang,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            light: false,
            dark_pal: default_palette(false),
            light_pal: default_palette(true),
            font_size: 14.0,
            line_h: 1.32,
            ui_scale: 1.0,
            sidebar_w: 220.0,
            radius: 6,
            cursor: CursorStyle::Block,
            mono_path: String::new(),
            custom_fonts: vec![],
            lang: crate::i18n::Lang::En,
            pane_lines: true,
            focus_bar: true,
        }
    }
}

impl Settings {
    pub fn pal(&self) -> Palette {
        if self.light { self.light_pal } else { self.dark_pal }
    }
    pub fn pal_mut(&mut self) -> &mut Palette {
        if self.light { &mut self.light_pal } else { &mut self.dark_pal }
    }
    pub fn clamp(&mut self) {
        self.font_size = self.font_size.clamp(9.0, 28.0);
        self.line_h = self.line_h.clamp(1.0, 2.0);
        self.ui_scale = self.ui_scale.clamp(0.7, 1.8);
        self.sidebar_w = self.sidebar_w.clamp(150.0, 360.0);
        self.radius = self.radius.min(16);
        self.custom_fonts.retain(|p| !p.is_empty());
    }
}

fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

fn parse_hex(s: &str) -> Option<Color32> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

fn fields(p: &mut Palette) -> Vec<(String, &mut Color32)> {
    let Palette { bg, sidebar, hover, line, text, dim, accent, bad, selection, cursor, ansi } = p;
    let mut v: Vec<(String, &mut Color32)> = vec![
        ("bg".into(), bg),
        ("sidebar".into(), sidebar),
        ("hover".into(), hover),
        ("line".into(), line),
        ("text".into(), text),
        ("dim".into(), dim),
        ("accent".into(), accent),
        ("bad".into(), bad),
        ("selection".into(), selection),
        ("cursor".into(), cursor),
    ];
    for (i, a) in ansi.iter_mut().enumerate() {
        v.push((format!("ansi{i}"), a));
    }
    v
}

impl Settings {
    pub fn to_text(&self) -> String {
        let mut s = String::new();
        let mut add = |k: &str, v: String| s.push_str(&format!("{k}={v}\n"));
        add("mode", if self.light { "light" } else { "dark" }.into());
        add("font_size", self.font_size.to_string());
        add("line_h", self.line_h.to_string());
        add("ui_scale", self.ui_scale.to_string());
        add("sidebar_w", self.sidebar_w.to_string());
        add("radius", self.radius.to_string());
        add("cursor", format!("{:?}", self.cursor));
        add("lang", self.lang.code().into());
        add("mono_path", self.mono_path.clone());
        add("custom_fonts", self.custom_fonts.join("|"));
        add("pane_lines", self.pane_lines.to_string());
        add("focus_bar", self.focus_bar.to_string());
        for (prefix, mut p) in [("dark", self.dark_pal), ("light", self.light_pal)] {
            for (k, c) in fields(&mut p) {
                add(&format!("{prefix}.{k}"), hex(*c));
            }
        }
        s
    }

    pub fn from_text(t: &str) -> Settings {
        let mut st = Settings::default();
        for line in t.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "mode" => st.light = v == "light",
                "font_size" => st.font_size = v.parse().unwrap_or(st.font_size),
                "line_h" => st.line_h = v.parse().unwrap_or(st.line_h),
                "ui_scale" => st.ui_scale = v.parse().unwrap_or(st.ui_scale),
                "sidebar_w" => st.sidebar_w = v.parse().unwrap_or(st.sidebar_w),
                "radius" => st.radius = v.parse().unwrap_or(st.radius),
                "cursor" => {
                    st.cursor = match v {
                        "Bar" => CursorStyle::Bar,
                        "Underline" => CursorStyle::Underline,
                        _ => CursorStyle::Block,
                    }
                }
                "lang" => st.lang = crate::i18n::Lang::from_code(v),
                "mono_path" => st.mono_path = v.to_string(),
                "custom_fonts" => st.custom_fonts = v.split('|').filter(|s| !s.is_empty()).map(String::from).collect(),
                "pane_lines" => st.pane_lines = v == "true",
                "focus_bar" => st.focus_bar = v == "true",
                _ => {
                    if let Some((prefix, name)) = k.split_once('.') {
                        let pal = match prefix {
                            "dark" => &mut st.dark_pal,
                            "light" => &mut st.light_pal,
                            _ => continue,
                        };
                        if let Some(col) = parse_hex(v) {
                            for (n, slot) in fields(pal) {
                                if n == name {
                                    *slot = col;
                                }
                            }
                        }
                    }
                }
            }
        }
        st.clamp();
        st
    }
}

/// Where the app keeps its own files (settings, notes, extra languages). Always on this computer.
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("MULTICMD")
}

pub fn settings_path() -> PathBuf {
    data_dir().join("settings.ini")
}

pub fn load() -> Settings {
    std::fs::read_to_string(settings_path()).map(|t| Settings::from_text(&t)).unwrap_or_default()
}

pub fn save(s: &Settings) {
    let p = settings_path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, s.to_text());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lum(c: Color32) -> f32 {
        0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32
    }

    #[test]
    fn settings_round_trip() {
        let mut s = Settings::default();
        s.light = true;
        s.font_size = 17.0;
        s.radius = 11;
        s.cursor = CursorStyle::Bar;
        s.dark_pal.accent = Color32::from_rgb(1, 2, 3);
        s.light_pal.ansi[5] = Color32::from_rgb(9, 8, 7);
        let back = Settings::from_text(&s.to_text());
        assert!(back == s);
    }

    #[test]
    fn garbage_settings_are_safe() {
        let s = Settings::from_text("font_size=abc\nui_scale=99\nnonsense\ndark.bg=zzz\n=\n");
        assert!(s.ui_scale <= 1.8);
        assert_eq!(s.font_size, 14.0);
    }

    #[test]
    fn presets_are_readable() {
        for p in presets() {
            let diff = (lum(p.pal.text) - lum(p.pal.bg)).abs();
            assert!(diff > 120.0, "{} has weak text contrast", p.name);
            assert_eq!(p.light, lum(p.pal.bg) > 128.0, "{} is on the wrong side", p.name);
            // every terminal colour must be visible on the background
            for (i, a) in p.pal.ansi.iter().enumerate().skip(1) {
                assert!((lum(*a) - lum(p.pal.bg)).abs() > 50.0, "{} ansi {} too faint", p.name, i);
            }
        }
    }
}
