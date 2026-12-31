//! A small notepad whose notes are saved on disk, to leave reminders for the next day.
//! Everything stays on this computer: nothing is sent anywhere.

use std::path::PathBuf;
use std::time::Instant;

#[derive(Clone, PartialEq, Debug)]
pub struct Note {
    pub id: u64,
    pub stamp: String,
    pub title: String,
    pub text: String,
}

pub struct NotesState {
    pub notes: Vec<Note>,
    /// the note whose body is open for writing
    /// the notes that are open (showing their body); the others show only their title
    pub open: std::collections::HashSet<u64>,
    pub dirty: bool,
    pub last_edit: Instant,
    pub persist: bool,
    pub search: String,
    /// the title being typed for a note that is about to be created
    pub creating: Option<String>,
    pub focus_title: bool,
}

const REC: char = '\u{1e}';
const FLD: char = '\u{1f}';

pub fn stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
}

pub fn serialize(notes: &[Note]) -> String {
    let clean = |s: &str| s.replace([REC, FLD], " ");
    notes
        .iter()
        .map(|n| format!("{}{FLD}{}{FLD}{}{FLD}{}", n.id, n.stamp, clean(&n.title), clean(&n.text)))
        .collect::<Vec<_>>()
        .join(&REC.to_string())
}

pub fn parse(s: &str) -> Vec<Note> {
    s.split(REC)
        .filter_map(|rec| {
            let parts: Vec<&str> = rec.splitn(4, FLD).collect();
            let id = parts.first()?.trim().parse().ok()?;
            match parts.len() {
                4 => Some(Note { id, stamp: parts[1].to_string(), title: parts[2].to_string(), text: parts[3].to_string() }),
                // notes saved by an older version had no title: use the first line
                3 => {
                    let text = parts[2].to_string();
                    let title: String = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(40).collect();
                    Some(Note { id, stamp: parts[1].to_string(), title: if title.is_empty() { "Note".to_string() } else { title }, text })
                }
                _ => None,
            }
        })
        .collect()
}

pub fn path() -> PathBuf {
    crate::theme::data_dir().join("notes.dat")
}

impl NotesState {
    pub fn load(persist: bool) -> Self {
        let notes = if persist { std::fs::read_to_string(path()).map(|t| parse(&t)).unwrap_or_default() } else { vec![] };
        NotesState { notes, open: Default::default(), dirty: false, last_edit: Instant::now(), persist, search: String::new(), creating: None, focus_title: false }
    }

    /// Creates a note with this title and opens it for writing. Returns false when the title is empty.
    pub fn add(&mut self, title: &str) -> bool {
        let title = title.trim();
        if title.is_empty() {
            return false;
        }
        let id = self.notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
        self.notes.insert(0, Note { id, stamp: stamp(), title: title.chars().take(80).collect(), text: String::new() });
        self.open.insert(id);
        self.touch();
        true
    }

    pub fn delete(&mut self, index: usize) {
        if index < self.notes.len() {
            let gone = self.notes.remove(index);
            self.open.remove(&gone.id);
        }
        self.touch();
    }

    pub fn touch(&mut self) {
        self.dirty = true;
        self.last_edit = Instant::now();
    }

    pub fn save(&mut self) {
        if !self.persist {
            return;
        }
        let p = path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if std::fs::write(p, serialize(&self.notes)).is_ok() {
            self.dirty = false;
        }
    }

    /// Saves shortly after the last keystroke.
    pub fn autosave(&mut self) {
        if self.dirty && self.last_edit.elapsed().as_millis() > 700 {
            self.save();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_round_trip() {
        let notes = vec![
            Note { id: 2, stamp: "2026-12-31 10:00".into(), title: "Call Ana".into(), text: "call Ana\nbuy milk — ação é\n".into() },
            Note { id: 1, stamp: "2026-12-30 09:30".into(), title: "Empty".into(), text: String::new() },
        ];
        assert_eq!(parse(&serialize(&notes)), notes);
        assert!(parse("").is_empty());
        assert!(parse("garbage").is_empty());
    }

    #[test]
    fn notes_from_the_older_version_still_open() {
        let old = format!("1{FLD}2026-12-30 09:30{FLD}Buy bread\nand milk");
        let n = parse(&old);
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].title, "Buy bread");
        assert_eq!(n[0].text, "Buy bread\nand milk");
    }

    #[test]
    fn a_note_needs_a_title_and_opens_for_writing() {
        let mut s = NotesState::load(false);
        assert!(s.notes.is_empty() && s.open.is_empty());
        assert!(!s.add("   "));
        assert!(s.notes.is_empty());
        assert!(s.add("  Groceries "));
        assert_eq!(s.notes[0].title, "Groceries");
        assert!(s.open.contains(&s.notes[0].id), "a new note is open for writing");
        assert!(s.add("Phone calls"));
        assert_eq!(s.notes.len(), 2);
        assert_eq!(s.notes[0].title, "Phone calls");
        assert_ne!(s.notes[0].id, s.notes[1].id);
    }

    #[test]
    fn deleting_a_note_forgets_that_it_was_open() {
        let mut s = NotesState::load(false);
        s.add("a");
        s.add("b");
        s.add("c"); // order: c, b, a — all three open
        let (a_id, c_id) = (s.notes[2].id, s.notes[0].id);
        s.open.remove(&a_id); // "a" is collapsed
        s.delete(0); // removes c
        assert!(!s.open.contains(&c_id));
        assert_eq!(s.notes.len(), 2);
        assert!(s.open.contains(&s.notes[0].id), "b stays open");
        assert!(!s.open.contains(&s.notes[1].id), "a stays collapsed");
    }
}
