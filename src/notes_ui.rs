//! The Notes page as a list: a button to create a note (its title is asked right then), and the
//! notes below it, each one folded to just its title. Click a title to open the note and write
//! in it; click again to fold it. Only a note that exists can be written in.

use crate::i18n::t;
use crate::notes::NotesState;
use crate::theme::{Palette, Settings};
use crate::widgets::{pill, rad};
use eframe::egui::{self, FontId, Pos2, Rect, RichText, Stroke, Vec2};

fn word_count(s: &str) -> usize {
    s.split_whitespace().count()
}

/// A small triangle: pointing right when the note is folded, down when it is open.
fn paint_chevron(painter: &egui::Painter, center: Pos2, open: bool, color: egui::Color32) {
    let pts = if open {
        vec![center + Vec2::new(-5.0, -2.5), center + Vec2::new(5.0, -2.5), center + Vec2::new(0.0, 3.5)]
    } else {
        vec![center + Vec2::new(-2.5, -5.0), center + Vec2::new(3.5, 0.0), center + Vec2::new(-2.5, 5.0)]
    };
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn paint_cross(painter: &egui::Painter, p: &Palette, rect: Rect, hovered: bool) {
    if hovered {
        painter.circle_filled(rect.center(), 12.0, p.line);
    }
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, "×", FontId::proportional(17.0), if hovered { p.text } else { p.dim });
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

    if notes.notes.is_empty() {
        if notes.creating.is_none() {
            ui.add(egui::Label::new(RichText::new(t("No notes yet. Press “New note” to create one.")).size(13.5).color(p.dim)).wrap());
        }
        return;
    }

    // the notes: each one is folded to its title; a click opens it right there
    let q = notes.search.to_lowercase();
    let visible: Vec<usize> = (0..notes.notes.len())
        .filter(|i| q.is_empty() || notes.notes[*i].title.to_lowercase().contains(&q) || notes.notes[*i].text.to_lowercase().contains(&q))
        .collect();
    if visible.is_empty() {
        ui.label(RichText::new(t("No notes found.")).size(13.0).color(p.dim));
        return;
    }
    if notes.open.is_empty() {
        ui.add(egui::Label::new(RichText::new(t("Pick a note from the list to read it or write in it.")).size(12.5).color(p.dim)).wrap());
        ui.add_space(4.0);
    }
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let mut toggle: Option<u64> = None;
    let mut delete: Option<usize> = None;
    let mut edited = false;
    egui::ScrollArea::vertical().id_salt("notes_list").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        for &i in &visible {
            let (id, is_open) = (notes.notes[i].id, notes.open.contains(&notes.notes[i].id));
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), egui::Sense::click());
            let over = pointer.is_some_and(|q| rect.contains(q));
            let fill = if is_open { p.hover } else if over { p.hover.gamma_multiply(0.7) } else { p.hover.gamma_multiply(0.35) };
            ui.painter().rect_filled(rect, rad(st), fill);
            if is_open {
                ui.painter().rect_stroke(rect, rad(st), Stroke::new(1.0, p.accent.gamma_multiply(0.6)), egui::StrokeKind::Inside);
            }
            paint_chevron(ui.painter(), rect.left_center() + Vec2::new(18.0, 0.0), is_open, if is_open { p.accent } else { p.dim });
            let n = &notes.notes[i];
            let title: String = n.title.chars().take(34).collect();
            ui.painter().text(rect.min + Vec2::new(36.0, 16.0), egui::Align2::LEFT_CENTER, title, FontId::proportional(14.0), p.text);
            ui.painter().text(rect.min + Vec2::new(36.0, 34.0), egui::Align2::LEFT_CENTER, &n.stamp, FontId::proportional(11.0), p.dim);
            if over {
                let xr = Rect::from_center_size(rect.right_center() - Vec2::new(18.0, 0.0), Vec2::splat(24.0));
                let xresp = ui.interact(xr, ui.id().with(("del_note", id)), egui::Sense::click());
                paint_cross(ui.painter(), &p, xr, xresp.hovered());
                if xresp.on_hover_text(t("Delete this note")).clicked() {
                    delete = Some(i);
                }
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && delete.is_none() {
                toggle = Some(id);
            }

            // the body, only while the note is open
            if is_open {
                egui::Frame::new()
                    .fill(p.hover.gamma_multiply(0.3))
                    .stroke(Stroke::new(1.0, p.line))
                    .corner_radius(rad(st))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let r = ui.add(
                            egui::TextEdit::multiline(&mut notes.notes[i].text)
                                .id(egui::Id::new(("note_body", id)))
                                .frame(egui::Frame::NONE)
                                .desired_width(f32::INFINITY)
                                .desired_rows(5)
                                .font(FontId::proportional(15.0))
                                .hint_text(t("Write here… everything is saved automatically.")),
                        );
                        if r.changed() {
                            edited = true;
                        }
                        let words = word_count(&notes.notes[i].text);
                        ui.label(
                            RichText::new(format!("{} {} · {} {}", t("Created"), notes.notes[i].stamp, words, if words == 1 { t("word") } else { t("words") }))
                                .size(11.5)
                                .color(p.dim),
                        );
                    });
            }
        }
        ui.add_space(6.0);
    });
    if edited {
        notes.touch();
    }
    if let Some(i) = delete {
        notes.delete(i);
    } else if let Some(id) = toggle {
        if !notes.open.remove(&id) {
            notes.open.insert(id);
        }
    }
}
