//! Interface languages. The English text in the code is the key; the tables translate it.
//! Each table row is [English, Portuguese, Spanish, French, German, Italian].
//! Anyone can add another language with a simple text file (see `template`): it is kept on
//! this computer, in the app's own folder, and is never sent anywhere.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::RwLock;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    En,
    Pt,
    Es,
    Fr,
    De,
    It,
    /// a language added by the user (index in the list of added languages)
    Custom(u8),
}

struct CustomLang {
    name: &'static str,
    stem: String,
    map: HashMap<&'static str, &'static str>,
    removed: bool,
}

static CUSTOM: RwLock<Vec<CustomLang>> = RwLock::new(Vec::new());

const BUILTIN: [Lang; 6] = [Lang::En, Lang::Pt, Lang::Es, Lang::Fr, Lang::De, Lang::It];

impl Lang {
    /// Every language that can be chosen: the built-in ones, then the ones the user added.
    pub fn all() -> Vec<Lang> {
        let mut v = BUILTIN.to_vec();
        for (i, c) in CUSTOM.read().unwrap().iter().enumerate() {
            if !c.removed {
                v.push(Lang::Custom(i as u8));
            }
        }
        v
    }

    pub fn code(self) -> String {
        match self {
            Lang::En => "en".into(),
            Lang::Pt => "pt".into(),
            Lang::Es => "es".into(),
            Lang::Fr => "fr".into(),
            Lang::De => "de".into(),
            Lang::It => "it".into(),
            Lang::Custom(i) => CUSTOM.read().unwrap().get(i as usize).map(|c| format!("custom:{}", c.stem)).unwrap_or_else(|| "en".into()),
        }
    }

    /// The language's own name for itself.
    pub fn native(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Pt => "Português",
            Lang::Es => "Español",
            Lang::Fr => "Français",
            Lang::De => "Deutsch",
            Lang::It => "Italiano",
            Lang::Custom(i) => CUSTOM.read().unwrap().get(i as usize).map(|c| c.name).unwrap_or("?"),
        }
    }

    pub fn is_custom(self) -> bool {
        matches!(self, Lang::Custom(_))
    }

    pub fn from_code(c: &str) -> Lang {
        if let Some(stem) = c.strip_prefix("custom:") {
            let list = CUSTOM.read().unwrap();
            if let Some(i) = list.iter().position(|l| l.stem == stem && !l.removed) {
                return Lang::Custom(i as u8);
            }
            return Lang::En;
        }
        BUILTIN.into_iter().find(|l| l.code() == c).unwrap_or(Lang::En)
    }

    fn slot(self) -> u8 {
        match self {
            Lang::Custom(i) => 6u8.saturating_add(i),
            other => BUILTIN.iter().position(|l| *l == other).unwrap_or(0) as u8,
        }
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(l: Lang) {
    LANG.store(l.slot(), Ordering::Relaxed);
}

pub fn lang() -> Lang {
    let s = LANG.load(Ordering::Relaxed);
    if s >= 6 { Lang::Custom(s - 6) } else { BUILTIN.get(s as usize).copied().unwrap_or(Lang::En) }
}

include!("i18n_a.rs");
include!("i18n_b.rs");

/// The text in the current language (English when no translation exists).
pub fn t(en: &'static str) -> &'static str {
    let l = lang();
    if l == Lang::En {
        return en;
    }
    if let Lang::Custom(i) = l {
        return CUSTOM.read().unwrap().get(i as usize).and_then(|c| c.map.get(en).copied()).unwrap_or(en);
    }
    let col = l.slot() as usize;
    TABLE_A
        .iter()
        .chain(TABLE_B.iter())
        .find(|row| row[0] == en)
        .map(|row| row[col])
        .filter(|s| !s.is_empty())
        .unwrap_or(en)
}

// ------------------------------------------------------------------ languages added by the user

pub fn languages_dir() -> PathBuf {
    crate::theme::data_dir().join("languages")
}

/// A file the user can translate: every English text followed by " = " and the text again.
pub fn template() -> String {
    let mut s = String::new();
    s.push_str("# MULTICMD language file\n");
    s.push_str("# 1. Write the name of your language and a short code below.\n");
    s.push_str("# 2. On each line, replace the text AFTER \" = \" with your translation.\n");
    s.push_str("#    Leave the text BEFORE \" = \" exactly as it is. Lines you do not translate stay in English.\n");
    s.push_str("# 3. Save the file (UTF-8) and add it in Settings > General > Add a language.\n");
    s.push_str("@name = My language\n");
    s.push_str("@code = xx\n\n");
    for row in TABLE_A.iter().chain(TABLE_B.iter()) {
        s.push_str(&format!("{} = {}\n", row[0], row[0]));
    }
    s
}

/// Reads a language file: its name and the translations (English text, translation).
pub fn parse_language_file(text: &str) -> Option<(String, Vec<(String, String)>)> {
    let mut name = String::new();
    let mut pairs = vec![];
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once(" = ") else { continue };
        if let Some(meta) = k.strip_prefix('@') {
            if meta.trim() == "name" {
                name = v.trim().to_string();
            }
            continue;
        }
        let (k, v) = (k.trim(), v.trim());
        if !k.is_empty() && !v.is_empty() && k != v {
            pairs.push((k.to_string(), v.to_string()));
        }
    }
    if name.is_empty() || pairs.is_empty() {
        None
    } else {
        Some((name, pairs))
    }
}

fn register(stem: &str, name: String, pairs: Vec<(String, String)>) -> Lang {
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let map: HashMap<&'static str, &'static str> = pairs.into_iter().map(|(k, v)| (leak(k), leak(v))).collect();
    let entry = CustomLang { name: leak(name), stem: stem.to_string(), map, removed: false };
    let mut list = CUSTOM.write().unwrap();
    if let Some(i) = list.iter().position(|c| c.stem == stem) {
        list[i] = entry;
        Lang::Custom(i as u8)
    } else {
        list.push(entry);
        Lang::Custom((list.len() - 1) as u8)
    }
}

/// Loads the languages the user added earlier (called once at start-up).
pub fn load_custom() {
    let Ok(rd) = std::fs::read_dir(languages_dir()) else { return };
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "lang")).collect();
    files.sort();
    for p in files {
        if let (Some(stem), Ok(text)) = (p.file_stem().map(|s| s.to_string_lossy().to_string()), std::fs::read_to_string(&p)) {
            if let Some((name, pairs)) = parse_language_file(&text) {
                register(&stem, name, pairs);
            }
        }
    }
}

fn clean_stem(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "language".into() } else { s }
}

/// Adds a language from a file the user chose: it is copied to the app's own folder.
pub fn add_from_file(path: &Path) -> Result<Lang, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let (name, pairs) = parse_language_file(&text).ok_or_else(|| "no name or no translations".to_string())?;
    let stem = clean_stem(&name);
    let dir = languages_dir();
    let _ = std::fs::create_dir_all(&dir);
    std::fs::write(dir.join(format!("{stem}.lang")), &text).map_err(|e| e.to_string())?;
    Ok(register(&stem, name, pairs))
}

/// Forgets a language that was added by the user (and deletes its file from the app's folder).
pub fn remove_custom(l: Lang) {
    if let Lang::Custom(i) = l {
        let mut list = CUSTOM.write().unwrap();
        if let Some(c) = list.get_mut(i as usize) {
            c.removed = true;
            c.map.clear();
            let _ = std::fs::remove_file(languages_dir().join(format!("{}.lang", c.stem)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> impl Iterator<Item = &'static [&'static str; 6]> {
        TABLE_A.iter().chain(TABLE_B.iter())
    }

    #[test]
    fn table_is_clean() {
        let mut seen = std::collections::HashSet::new();
        for row in rows() {
            assert!(seen.insert(row[0]), "duplicate translation key: {}", row[0]);
            assert_eq!(row[0], row[0].trim(), "key with spaces around it: {:?}", row[0]);
            assert!(!row[0].contains(" = "), "key contains the separator: {}", row[0]);
            for (c, cell) in row.iter().enumerate() {
                assert!(!cell.is_empty(), "empty cell {c} in row {}", row[0]);
            }
        }
    }

    #[test]
    fn language_codes_round_trip() {
        for l in BUILTIN {
            assert_eq!(Lang::from_code(&l.code()), l);
        }
        assert_eq!(Lang::from_code("xx"), Lang::En);
        assert_eq!(Lang::from_code("custom:nothing"), Lang::En);
    }

    #[test]
    fn translations_switch_with_the_language() {
        set_lang(Lang::Pt);
        assert_eq!(t("Notes"), "Notas");
        set_lang(Lang::Es);
        assert_eq!(t("Notes"), "Notas");
        set_lang(Lang::Fr);
        assert_eq!(t("Settings"), "Paramètres");
        set_lang(Lang::De);
        assert_eq!(t("Settings"), "Einstellungen");
        set_lang(Lang::It);
        assert_eq!(t("Settings"), "Impostazioni");
        set_lang(Lang::En);
        assert_eq!(t("Settings"), "Settings");
    }

    #[test]
    fn a_language_added_by_the_user_works() {
        let file = "# my file\n@name = Nederlands\n@code = nl\n\nSettings = Instellingen\nNotes = Notities\nCancel = Cancel\nHome = \n";
        let (name, pairs) = parse_language_file(file).expect("valid file");
        assert_eq!(name, "Nederlands");
        // untranslated or empty lines are skipped
        assert_eq!(pairs.len(), 2);
        let l = register("test-nederlands", name, pairs);
        assert!(Lang::all().contains(&l));
        assert_eq!(l.native(), "Nederlands");
        assert_eq!(Lang::from_code(&l.code()), l);
        set_lang(l);
        assert_eq!(t("Settings"), "Instellingen");
        assert_eq!(t("Notes"), "Notities");
        // what is not translated stays in English
        assert_eq!(t("Dark"), "Dark");
        set_lang(Lang::En);
        assert!(parse_language_file("Settings = x").is_none(), "a file needs a name");
        assert!(parse_language_file("@name = Empty\n").is_none(), "a file needs translations");
    }

    #[test]
    fn the_template_can_be_translated_and_read_back() {
        let tpl = template();
        let keys = rows().count();
        // a translator changes the text after " = " on some lines
        let edited = tpl.replace("@name = My language", "@name = Test").replace("Settings = Settings", "Settings = Configuración");
        let (name, pairs) = parse_language_file(&edited).expect("template with a name");
        assert_eq!(name, "Test");
        // untouched lines (translation equal to the English text) are not counted as translated
        assert_eq!(pairs.len(), 1, "of {keys} lines only the edited one differs");
        assert_eq!(pairs[0], ("Settings".to_string(), "Configuración".to_string()));
    }

    #[test]
    fn useful_commands_are_translated() {
        use crate::term::Shell;
        let has = |k: &str| rows().any(|r| r[0] == k);
        for shell in [Shell::Cmd, Shell::PowerShell] {
            for g in crate::cheats::groups(shell) {
                assert!(has(g.title), "group not translated: {}", g.title);
                for (_, d) in g.items {
                    assert!(has(d), "command description not translated: {d}");
                }
            }
        }
        for key in ["Went quiet after working — it may need you", "Called for your attention", "Finished", "mine"] {
            assert!(has(key), "{key}");
        }
        for p in crate::theme::presets() {
            assert!(has(p.name), "theme name not translated: {}", p.name);
        }
    }

    /// Every `t("...")` in the code must have a translation.
    #[test]
    fn every_text_is_translated() {
        let sources = [
            include_str!("main.rs"),
            include_str!("panels.rs"),
            include_str!("pages.rs"),
            include_str!("notes_ui.rs"),
            include_str!("windows.rs"),
            include_str!("settings.rs"),
            include_str!("uninstall.rs"),
            include_str!("widgets.rs"),
            include_str!("pane.rs"),
        ];
        let mut missing = vec![];
        for src in sources {
            let mut rest = src;
            while let Some(i) = rest.find("t(\"") {
                // skip names like `set(\"` or `format(\"`: the character before must not be a letter, digit or underscore
                let prev = rest[..i].chars().last().unwrap_or(' ');
                let after = &rest[i + 3..];
                let Some(end) = after.find("\")") else { break };
                let key = &after[..end];
                if !(prev.is_alphanumeric() || prev == '_') && !key.contains('"') {
                    let key = key.replace("\\\"", "\"").replace("\\n", "\n");
                    if !rows().any(|r| r[0] == key) {
                        missing.push(key);
                    }
                }
                rest = &after[end..];
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "missing translations:\n{}", missing.join("\n"));
    }
}
