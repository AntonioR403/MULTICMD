//! Finds the fonts installed on the computer (and any the user adds) so one can be chosen.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub struct FontEntry {
    pub name: String,
    pub path: String,
    pub mono: bool,
    regular: bool,
}

/// Reads the family name and whether the font has fixed-width letters.
pub fn describe_file(path: &Path) -> Option<FontEntry> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > 40_000_000 {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    let face = ttf_parser::Face::parse(&data, 0).ok()?;
    let mut family = None;
    let mut sub = None;
    for n in face.names() {
        if !n.is_unicode() {
            continue;
        }
        match n.name_id {
            ttf_parser::name_id::TYPOGRAPHIC_FAMILY => {
                if let Some(s) = n.to_string() {
                    family = Some(s)
                }
            }
            ttf_parser::name_id::FAMILY => {
                if family.is_none() {
                    family = n.to_string();
                }
            }
            ttf_parser::name_id::SUBFAMILY => sub = n.to_string(),
            _ => {}
        }
    }
    let name = family.or_else(|| path.file_stem().map(|s| s.to_string_lossy().to_string()))?;
    let regular = sub.as_deref().map(|s| s.eq_ignore_ascii_case("Regular") || s.eq_ignore_ascii_case("Normal")).unwrap_or(true);
    Some(FontEntry { name, path: path.to_string_lossy().to_string(), mono: face.is_monospaced(), regular })
}

fn font_dirs() -> Vec<PathBuf> {
    let mut v = vec![];
    if let Some(w) = std::env::var_os("WINDIR") {
        v.push(PathBuf::from(w).join("Fonts"));
    }
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        v.push(PathBuf::from(l).join("Microsoft").join("Windows").join("Fonts"));
    }
    if v.is_empty() {
        v.push(PathBuf::from("C:/Windows/Fonts"));
    }
    v
}

pub fn scan() -> Vec<FontEntry> {
    let mut all: Vec<FontEntry> = vec![];
    for dir in font_dirs() {
        let Ok(rd) = std::fs::read_dir(dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            if matches!(ext.as_str(), "ttf" | "otf" | "ttc") {
                if let Some(f) = describe_file(&p) {
                    all.push(f);
                }
            }
        }
    }
    // one entry per family, preferring the plain "Regular" style
    all.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(b.regular.cmp(&a.regular)));
    all.dedup_by(|b, a| a.name.eq_ignore_ascii_case(&b.name));
    all
}

/// Background scan shared with the interface.
#[derive(Clone, Default)]
pub struct FontList {
    pub entries: Arc<Mutex<Option<Vec<FontEntry>>>>,
    started: Arc<Mutex<bool>>,
}

impl FontList {
    pub fn start(&self, ctx: &eframe::egui::Context) {
        let mut s = self.started.lock().unwrap();
        if *s {
            return;
        }
        *s = true;
        let (slot, ctx) = (self.entries.clone(), ctx.clone());
        std::thread::spawn(move || {
            let list = scan();
            *slot.lock().unwrap() = Some(list);
            ctx.request_repaint();
        });
    }
    pub fn get(&self) -> Option<Vec<FontEntry>> {
        self.entries.lock().unwrap().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_installed_fonts() {
        let list = scan();
        if cfg!(windows) {
            assert!(list.len() > 10, "only {} fonts found", list.len());
            let mono: Vec<_> = list.iter().filter(|f| f.mono).collect();
            assert!(mono.iter().any(|f| f.name.contains("Consolas") || f.name.contains("Cascadia") || f.name.contains("Courier")), "no terminal font found");
            // no duplicated family names
            let mut names: Vec<_> = list.iter().map(|f| f.name.to_lowercase()).collect();
            let n = names.len();
            names.dedup();
            assert_eq!(n, names.len());
        }
    }
}
