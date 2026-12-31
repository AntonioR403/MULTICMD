//! The Notes page as a list: a button to create a note (its title is asked right then), the
//! list of notes, and the body of the note you open — only an existing note can be written in.

use crate::i18n::t;
use crate::notes::NotesState;
use crate::theme::Settings;
use crate::widgets::{pill, rad};
use eframe::egui::{self, FontId, Rect, RichText, Stroke, Vec2};

fn word_count(s: &str) -> usize {
    s.split_whitespace().count()
}

pub fn notes_content(ui: &mut egui::Ui, st: &Settings, notes: &mut NotesState) {
    let p = st.pal();

    // top: "new note" and the search box (a compact "＋" when the space is narrow)
    let wide = ui.available_width() > 300.0;
    ui.horizontal(|ui| {
        let label = if wide { t("＋  New note") } else { "＋" };
        if pill(ui, st, label, false, true).on_hover_text(t("New note")).clicked() {
            notes.creating = Some(String::new());
            notes.focus_title = true;
        }
        ui.add(egui::TextEdit::singleline(&mut notes.search).hint_text(t("Search notes…")).desired_width(f32::INFINITY));
    });
    ui.add_space(8.0);

    // creating a note: the title comes first
    if let Some(mut draft) = notes.creating.clone() {
        let mut create = false;
        let mut cancel = false;
        egui::Frame::new()
            .fill(p.hover.gamma_multiply(0.6))
            .stroke(Stroke::new(1.0, p.accent))
            .corner_radius(rad(st))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label(RichText::new(t("Title of the note")).size(12.0).color(p.dim));
                let r = ui.add(egui::TextEdit::singleline(&mut draft).hint_text(t("Give your note a title…")).desired_width(f32::INFINITY).font(FontId::proportional(15.0)));
                if notes.focus_title {
                    r.request_focus();
                    notes.focus_title = false;
                }
                let blank = draft.trim().is_empty();
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !blank {
                    create = true;
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    cancel = true;
                }
                ui.horizontal(|ui| {
                    if pill(ui, st, t("Create"), false, !blank).clicked() && !blank {
                        create = true;
                    }
                    if pill(ui, st, t("Cancel"), false, false).clicked() {
                        cancel = true;
                    }
                });
            });
        if create {
            notes.add(&draft);
            notes.creating = None;
            notes.search.clear();
        } else if cancel {
            notes.creating = None;
        } else {
            notes.creating = Some(draft);
        }
        ui.add_space(8.0);
    }

    // the list of notes (hover a row to delete it with the ×)
    let q = notes.search.to_lowercase();
    let visible: Vec<usize> = (0..notes.notes.len())
        .filter(|i| q.is_empty() || notes.notes[*i].title.to_lowercase().contains(&q) || notes.notes[*i].text.to_lowercase().contains(&q))
        .collect();
    let mut select = None;
    let mut delete = None;
    let pointer = ui.input(|i| i.pointer.hover_pos());
    if notes.notes.is_empty() && notes.creating.is_none() {
        ui.add(egui::Label::new(RichText::new(t("No notes yet. Press “New note” to create one.")).size(13.5).color(p.dim)).wrap());
    } else {
        let has_open = notes.selected.is_some();
        let list_h = if has_open { (ui.available_height() * 0.38).clamp(90.0, 190.0) } else { ui.available_height().max(90.0) };
        egui::ScrollArea::vertical().id_salt("notes_list").max_height(list_h).auto_shrink([false, true]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            if visible.is_empty() {
                ui.label(RichText::new(t("No notes found.")).size(13.0).color(p.dim));
            }
            for &i in &visible {
                let n = &notes.notes[i];
                let on = notes.selected == Some(i);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 48.0), egui::Sense::click());
                let over = pointer.is_some_and(|q| rect.contains(q));
                let fill = if on { p.hover } else if over { p.hover.gamma_multiply(0.6) } else { p.hover.gamma_multiply(0.25) };
                ui.painter().rect_filled(rect, rad(st), fill);
                if on {
                    let bar = Rect::from_min_size(rect.min + Vec2::new(0.0, 8.0), Vec2::new(3.0, rect.height() - 16.0));
                    ui.painter().rect_filled(bar, 2.0, p.accent);
                }
                let title: String = n.title.chars().take(36).collect();
                ui.painter().text(rect.min + Vec2::new(14.0, 16.0), egui::Align2::LEFT_CENTER, title, FontId::proportional(14.0), p.text);
                ui.painter().text(rect.min + Vec2::new(14.0, 34.0), egui::Align2::LEFT_CENTER, &n.stamp, FontId::proportional(11.0), p.dim);
                if over {
                    let xr = Rect::from_center_size(rect.right_center() - Vec2::new(18.0, 0.0), Vec2::splat(24.0));
                    let xresp = ui.interact(xr, ui.id().with(("del_note", n.id)), egui::Sense::click());
                    if xresp.hovered() {
                        ui.painter().circle_filled(xr.center(), 12.0, p.line);
                    }
                    ui.painter().text(xr.center(), egui::Align2::CENTER_CENTER, "×", FontId::proportional(17.0), if xresp.hovered() { p.text } else { p.dim });
                    if xresp.on_hover_text(t("Delete this note")).clicked() {
                        delete = Some(i);
                    }
                }
                if resp.clicked() {
                    select = Some(i);
                }
            }
        });
    }
    if let Some(i) = delete {
        notes.delete(i);
    } else if let Some(i) = select {
        notes.selected = Some(i);
    }

    // the body: only for a note that exists and is open
    match notes.selected.filter(|i| *i < notes.notes.len()) {
        None => {
            if !notes.notes.is_empty() {
                ui.add_space(8.0);
                ui.add(egui::Label::new(RichText::new(t("Pick a note from the list to read it or write in it.")).size(13.0).color(p.dim)).wrap());
            }
        }
        Some(sel) => {
            ui.add_space(8.0);
            let footer = 22.0;
            let h = (ui.available_height() - footer).max(90.0);
            egui::Frame::new()
                .fill(p.hover.gamma_multiply(0.3))
                .stroke(Stroke::new(1.0, p.line))
                .corner_radius(rad(st))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_height(h - 24.0);
                    ui.label(RichText::new(&notes.notes[sel].title).size(16.0).strong().color(p.accent));
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().id_salt("note_editor").auto_shrink([false, false]).show(ui, |ui| {
                        let r = ui.add(
                            egui::TextEdit::multiline(&mut notes.notes[sel].text)
                                .frame(egui::Frame::NONE)
                                .desired_width(f32::INFINITY)
                                .desired_rows(((h - 70.0) / 22.0).max(3.0) as usize)
                                .font(FontId::proportional(15.0))
                                .hint_text(t("Write here… everything is saved automatically.")),
                        );
                        if r.changed() {
                            notes.touch();
                        }
                    });
                });
            let words = word_count(&notes.notes[sel].text);
            ui.label(
                RichText::new(format!("{} {} · {} {}", t("Created"), notes.notes[sel].stamp, words, if words == 1 { t("word") } else { t("words") }))
                    .size(11.5)
                    .color(p.dim),
            );
        }
    }
}
