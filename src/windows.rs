//! The question shown when the app is closed while programs are still working.

use crate::i18n::t;
use crate::theme::Settings;
use eframe::egui::{self, Color32, CornerRadius, FontId, RichText, Stroke, Vec2};

#[derive(PartialEq, Clone, Copy)]
pub enum QuitChoice {
    Waiting,
    KillAll,
    CloseWhenDone,
    Cancel,
}

fn big_button(ui: &mut egui::Ui, st: &Settings, label: &str, fill: Color32, text: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), egui::Sense::click());
    let f = if resp.hovered() { fill.gamma_multiply(1.12) } else { fill };
    ui.painter().rect_filled(rect, CornerRadius::same(st.radius), f);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, FontId::proportional(14.0), text);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn quit_dialog(ctx: &egui::Context, st: &Settings, tasks: &[String]) -> QuitChoice {
    let p = st.pal();
    ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("quit_dim")))
        .rect_filled(ctx.content_rect(), 0.0, Color32::from_black_alpha(150));
    let mut choice = QuitChoice::Waiting;
    egui::Window::new(t("Tasks are still running"))
        .order(egui::Order::Tooltip)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(460.0)
        .show(ctx, |ui| {
            ui.set_width(440.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add(egui::Label::new(RichText::new(t("Some programs are still working in your terminals. What do you want to do?")).size(14.5)).wrap());
            ui.add_space(2.0);
            egui::Frame::new()
                .fill(p.hover.gamma_multiply(0.6))
                .stroke(Stroke::new(1.0, p.line))
                .corner_radius(CornerRadius::same(st.radius))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical().max_height(130.0).show(ui, |ui| {
                        for task in tasks {
                            ui.label(RichText::new(task).monospace().size(12.5));
                        }
                    });
                });
            ui.add_space(4.0);
            if big_button(ui, st, t("Close when they finish"), p.accent, p.bg).clicked() {
                choice = QuitChoice::CloseWhenDone;
            }
            ui.label(RichText::new(t("The window stays minimised, waits for the programs to finish and closes by itself. You can cancel when you open the window again.")).size(12.0).color(p.dim));
            ui.add_space(2.0);
            if big_button(ui, st, t("End everything and quit"), p.bad, Color32::WHITE).clicked() {
                choice = QuitChoice::KillAll;
            }
            if big_button(ui, st, t("Cancel"), p.hover, p.text).clicked() {
                choice = QuitChoice::Cancel;
            }
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        choice = QuitChoice::Cancel;
    }
    choice
}
