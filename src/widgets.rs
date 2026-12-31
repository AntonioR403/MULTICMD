//! Drawn icons and the reusable buttons of the interface.

use crate::theme::Settings;
use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, Vec2};

#[derive(Clone, Copy)]
pub enum Icon {
    Plus,
    Sun,
    Moon,
    Sliders,
    Prompt,
    Bell,
    List,
    Note,
}

pub fn paint_icon(p: &egui::Painter, icon: Icon, c: Pos2, col: Color32, cut: Color32) {
    let st = Stroke::new(1.6, col);
    match icon {
        Icon::Plus => {
            p.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(5.0, 0.0)], st);
            p.line_segment([c + Vec2::new(0.0, -5.0), c + Vec2::new(0.0, 5.0)], st);
        }
        Icon::Sun => {
            p.circle_filled(c, 3.4, col);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                let d = Vec2::new(a.cos(), a.sin());
                p.line_segment([c + d * 5.4, c + d * 7.4], Stroke::new(1.4, col));
            }
        }
        Icon::Moon => {
            p.circle_filled(c, 6.0, col);
            p.circle_filled(c + Vec2::new(3.2, -2.6), 5.0, cut);
        }
        Icon::Sliders => {
            for (i, kx) in [-3.0f32, 3.0, -1.0].into_iter().enumerate() {
                let y = -5.0 + i as f32 * 5.0;
                p.line_segment([c + Vec2::new(-7.0, y), c + Vec2::new(7.0, y)], Stroke::new(1.3, col));
                p.circle_filled(c + Vec2::new(kx, y), 2.4, col);
            }
        }
        Icon::Prompt => {
            p.line_segment([c + Vec2::new(-6.0, -4.5), c + Vec2::new(-1.0, 0.0)], st);
            p.line_segment([c + Vec2::new(-1.0, 0.0), c + Vec2::new(-6.0, 4.5)], st);
            p.line_segment([c + Vec2::new(2.0, 4.5), c + Vec2::new(7.0, 4.5)], st);
        }
        Icon::Note => {
            // a sheet of paper with a few lines of writing
            let r = Rect::from_center_size(c, Vec2::new(12.0, 15.0));
            p.rect_stroke(r, 2.0, Stroke::new(1.4, col), egui::StrokeKind::Inside);
            for k in 0..3 {
                let y = -3.5 + k as f32 * 3.5;
                p.line_segment([c + Vec2::new(-3.0, y), c + Vec2::new(3.0, y)], Stroke::new(1.2, col));
            }
        }
        Icon::List => {
            for k in -1..=1 {
                let y = k as f32 * 5.0;
                p.circle_filled(c + Vec2::new(-6.0, y), 1.5, col);
                p.line_segment([c + Vec2::new(-2.5, y), c + Vec2::new(7.0, y)], Stroke::new(1.4, col));
            }
        }
        Icon::Bell => {
            p.circle_filled(c + Vec2::new(0.0, -1.0), 5.0, col);
            p.rect_filled(Rect::from_min_max(c + Vec2::new(-5.0, -1.0), c + Vec2::new(5.0, 3.5)), 0.0, col);
            p.circle_filled(c + Vec2::new(0.0, 5.5), 1.8, col);
        }
    }
}

pub fn rad(st: &Settings) -> CornerRadius {
    CornerRadius::same(st.radius)
}

#[allow(clippy::too_many_arguments)]
pub fn side_button(
    ui: &mut egui::Ui,
    st: &Settings,
    icon: Option<Icon>,
    label: &str,
    active: bool,
    width: Option<f32>,
    badge: Option<String>,
) -> egui::Response {
    let p = st.pal();
    let w = width.unwrap_or_else(|| ui.available_width());
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 36.0), egui::Sense::click());
    let hot = resp.hovered() || active;
    let fill = if hot { p.hover } else { p.hover.gamma_multiply(0.55) };
    ui.painter().rect_filled(rect, rad(st), fill);
    ui.painter().rect_stroke(rect, rad(st), Stroke::new(1.0, if active { p.accent } else { p.line }), egui::StrokeKind::Inside);
    let col = if hot { p.text } else { p.dim };
    let mut x = 16.0;
    if let Some(i) = icon {
        paint_icon(ui.painter(), i, rect.left_center() + Vec2::new(x + 2.0, 0.0), if active { p.accent } else { col }, fill);
        x += 26.0;
    }
    ui.painter().text(rect.left_center() + Vec2::new(x, 0.0), egui::Align2::LEFT_CENTER, label, FontId::proportional(13.5), col);
    if let Some(b) = badge {
        if b.chars().count() <= 2 {
            let c = rect.right_center() - Vec2::new(16.0, 0.0);
            ui.painter().circle_filled(c, 9.0, p.accent);
            ui.painter().text(c, egui::Align2::CENTER_CENTER, b, FontId::proportional(11.5), p.bg);
        } else {
            // a short value shown on the right, in a little tag
            let galley = ui.painter().layout_no_wrap(b, FontId::proportional(11.5), p.accent);
            let tag = Rect::from_center_size(
                rect.right_center() - Vec2::new(14.0 + galley.size().x / 2.0 + 6.0, 0.0),
                Vec2::new(galley.size().x + 14.0, 22.0),
            );
            ui.painter().rect_filled(tag, rad(st), p.bg.gamma_multiply(0.6));
            ui.painter().text(tag.center(), egui::Align2::CENTER_CENTER, galley.text(), FontId::proportional(11.5), p.accent);
        }
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A row of exclusive choices drawn as one rounded bar; returns the clicked index.
pub fn segmented(ui: &mut egui::Ui, st: &Settings, items: &[(&str, Option<Icon>)], selected: usize, seg_w: f32, h: f32) -> Option<usize> {
    let p = st.pal();
    let total = seg_w * items.len() as f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total, h), egui::Sense::hover());
    ui.painter().rect_filled(rect, rad(st), p.hover.gamma_multiply(0.7));
    ui.painter().rect_stroke(rect, rad(st), Stroke::new(1.0, p.line), egui::StrokeKind::Inside);
    let mut clicked = None;
    for (i, (label, icon)) in items.iter().enumerate() {
        let r = Rect::from_min_size(rect.min + Vec2::new(i as f32 * seg_w, 0.0), Vec2::new(seg_w, h)).shrink(3.0);
        let resp = ui.interact(r, ui.id().with(("seg", *label)), egui::Sense::click());
        let on = i == selected;
        if on {
            ui.painter().rect_filled(r, rad(st), p.accent);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, rad(st), p.hover);
        }
        let col = if on { p.bg } else if resp.hovered() { p.text } else { p.dim };
        let cut = if on { p.accent } else { p.hover };
        let mut tx = r.center().x;
        if let Some(ic) = icon {
            paint_icon(ui.painter(), *ic, Pos2::new(r.min.x + 16.0, r.center().y), col, cut);
            tx += 8.0;
        }
        ui.painter().text(Pos2::new(tx, r.center().y), egui::Align2::CENTER_CENTER, *label, FontId::proportional(12.5), col);
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// Small rounded label-button for the top bar.
pub fn pill(ui: &mut egui::Ui, st: &Settings, label: &str, on: bool, accent_fill: bool) -> egui::Response {
    let p = st.pal();
    let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(12.5), p.text);
    let w = (galley.size().x + 26.0).max(30.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 32.0), egui::Sense::click());
    let (fill, col) = if on || accent_fill {
        (p.accent, p.bg)
    } else if resp.hovered() {
        (p.hover, p.text)
    } else {
        (p.hover.gamma_multiply(0.7), p.dim)
    };
    ui.painter().rect_filled(rect, rad(st), fill);
    if !on && !accent_fill {
        ui.painter().rect_stroke(rect, rad(st), Stroke::new(1.0, p.line), egui::StrokeKind::Inside);
    }
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, FontId::proportional(12.5), col);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
