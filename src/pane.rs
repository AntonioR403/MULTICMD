//! One terminal "card": its shell session, header, mouse and keyboard handling.

use crate::i18n::t;
use crate::term::{self, Shell, Term};
use crate::theme::Settings;
use crate::widgets::rad;
use eframe::egui::{self, CornerRadius, FontId, Pos2, Rect, Stroke, Vec2};
use std::path::PathBuf;
use std::time::Instant;

pub struct Pane {
    pub id: u32,
    pub term: Option<Term>,
    pub shell: Shell,
    pub cwd: PathBuf,
    pub sel: term::Sel,
    pub seen_activity: u32,
    pub seen_bell: u32,
    pub last_out: Option<Instant>,
    pub busy_since: Option<Instant>,
    /// the header is being dragged (to move the terminal) / was just released
    pub dragging: bool,
    pub dropped: bool,
    pub exit_notified: bool,
    pub error: Option<String>,
    pub scroll_acc: f32,
}

impl Pane {
    pub fn new(id: u32, shell: Shell, cwd: PathBuf) -> Self {
        Pane {
            id,
            term: None,
            shell,
            cwd,
            sel: None,
            seen_activity: 0,
            seen_bell: 0,
            last_out: None,
            busy_since: None,
            exit_notified: false,
            dragging: false,
            dropped: false,
            error: None,
            scroll_acc: 0.0,
        }
    }
}

pub enum PaneAction {
    None,
    Focus,
    Close,
}

#[allow(clippy::too_many_arguments)]
pub fn pane_ui(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    rect: Rect,
    focused: bool,
    can_close: bool,
    font: &FontId,
    cs: Vec2,
    st: &Settings,
    send_text: Option<&str>,
) -> PaneAction {
    let p = st.pal();
    let ctx = ui.ctx().clone();
    let mut action = PaneAction::None;
    pane.dragging = false;
    pane.dropped = false;
    let painter = ui.painter().clone();

    // the pane is a rounded card
    let card = CornerRadius::same(st.radius.saturating_add(2));
    painter.rect_filled(rect, card, p.bg);
    // two independent options: the outline of every card, and a marker on the active one
    if st.pane_lines {
        painter.rect_stroke(rect, card, Stroke::new(1.0, p.line.gamma_multiply(1.0)), egui::StrokeKind::Inside);
    }
    if focused && st.focus_bar {
        let y = rect.min.y + 1.5;
        let inset = (st.radius as f32 + 6.0).min(rect.width() / 3.0);
        painter.line_segment([Pos2::new(rect.min.x + inset, y), Pos2::new(rect.max.x - inset, y)], Stroke::new(3.0, p.accent));
    }
    let header_h = 34.0;
    let pad = 14.0;
    let term_rect = Rect::from_min_max(rect.min + Vec2::new(pad, header_h), rect.max - Vec2::new(pad, 10.0));
    let cols = (term_rect.width() / cs.x).floor().max(10.0) as u16;
    let rows = (term_rect.height() / cs.y).floor().max(3.0) as u16;

    // start (or restart) the shell once we know the size
    if pane.term.is_none() && pane.error.is_none() {
        match Term::spawn(pane.shell, &pane.cwd, rows, cols, &ctx) {
            Ok(t) => {
                pane.term = Some(t);
                pane.exit_notified = false;
            }
            Err(e) => pane.error = Some(e),
        }
    }

    let id = egui::Id::new(("term", pane.id));
    let resp = ui.interact(rect, id, egui::Sense::click_and_drag());
    if resp.clicked() || resp.drag_started() {
        action = PaneAction::Focus;
        ctx.memory_mut(|m| m.request_focus(id));
    }

    // header
    let title = pane.term.as_ref().map(|t| t.title()).filter(|t| !t.is_empty()).unwrap_or_else(|| pane.shell.label().to_string());
    let max_chars = ((rect.width() - 70.0) / 7.0).max(8.0) as usize;
    let shown: String = if title.chars().count() > max_chars {
        format!("{}…", title.chars().take(max_chars.saturating_sub(1)).collect::<String>())
    } else {
        title
    };
    let dot = rect.min + Vec2::new(pad + 3.0, header_h / 2.0);
    let alive = pane.term.as_ref().is_none_or(|t| t.alive());
    painter.circle_filled(dot, 3.5, if !alive { p.bad } else if focused { p.accent } else { p.dim });
    painter.text(dot + Vec2::new(12.0, 0.0), egui::Align2::LEFT_CENTER, shown, FontId::proportional(12.5), if focused { p.text } else { p.dim });
    // dragging the header moves the terminal to another place (like snapping a window)
    let hdr = Rect::from_min_max(rect.min, Pos2::new(rect.max.x - if can_close { 40.0 } else { 6.0 }, rect.min.y + header_h));
    let hresp = ui.interact(hdr, egui::Id::new(("hdr", pane.id)), egui::Sense::click_and_drag());
    if hresp.hovered() && !hresp.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::Grab);
    }
    if hresp.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        pane.dragging = true;
    }
    if hresp.drag_stopped() {
        pane.dropped = true;
    }
    if hresp.clicked() {
        action = PaneAction::Focus;
        ctx.memory_mut(|m| m.request_focus(id));
    }
    if can_close {
        let cr = Rect::from_center_size(Pos2::new(rect.max.x - 20.0, rect.min.y + header_h / 2.0), Vec2::splat(22.0));
        let cresp = ui.interact(cr, egui::Id::new(("close", pane.id)), egui::Sense::click());
        if cresp.hovered() {
            painter.circle_filled(cr.center(), 11.0, p.hover);
        }
        painter.text(cr.center(), egui::Align2::CENTER_CENTER, "×", FontId::proportional(17.0), if cresp.hovered() { p.text } else { p.dim });
        if cresp.clicked() {
            return PaneAction::Close;
        }
    }

    if let Some(e) = &pane.error {
        painter.text(term_rect.min, egui::Align2::LEFT_TOP, format!("{} {e}", t("Could not open the terminal:")), FontId::proportional(13.0), p.bad);
        return action;
    }

    let mut restart = false;
    if let Some(t) = pane.term.as_mut() {
        t.resize(rows, cols);

        if focused {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true })
            });
        }
        let has_focus = ctx.memory(|m| m.has_focus(id));

        // wheel = history
        if resp.hovered() {
            pane.scroll_acc += ctx.input(|i| i.smooth_scroll_delta.y);
            let lines = (pane.scroll_acc / cs.y).trunc();
            if lines != 0.0 {
                pane.scroll_acc -= lines * cs.y;
                term::scroll(t, lines as i32 * 2);
            }
        }
        // selection with the mouse
        if resp.drag_started() {
            if let Some(pt) = resp.interact_pointer_pos() {
                let c = term::pos_to_cell(term_rect.min, cs, pt, t.rows, t.cols);
                pane.sel = Some((c, c));
            }
        } else if resp.dragged() {
            if let (Some(pt), Some((a, _))) = (resp.interact_pointer_pos(), pane.sel) {
                pane.sel = Some((a, term::pos_to_cell(term_rect.min, cs, pt, t.rows, t.cols)));
            }
        } else if resp.clicked() {
            pane.sel = None;
        }

        // keyboard
        if has_focus {
            let events = ctx.input(|i| i.events.clone());
            let alive = t.alive();
            for e in events {
                match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } => {
                        if !alive {
                            if key == egui::Key::Enter {
                                restart = true;
                            }
                            continue;
                        }
                        if modifiers.ctrl && (modifiers.shift || key == egui::Key::Tab) {
                            continue;
                        }
                        if let Some(b) = term::key_bytes(key, modifiers, term::app_cursor(t)) {
                            term::reset_scroll(t);
                            pane.sel = None;
                            t.send(&b);
                        }
                    }
                    egui::Event::Text(s) if alive => {
                        let s: String = s.chars().filter(|c| !c.is_control()).collect();
                        if !s.is_empty() {
                            term::reset_scroll(t);
                            pane.sel = None;
                            t.send(s.as_bytes());
                        }
                    }
                    egui::Event::Paste(s) if alive => {
                        term::reset_scroll(t);
                        if term::bracketed(t) {
                            t.send(format!("\x1b[200~{s}\x1b[201~").as_bytes());
                        } else {
                            t.send(s.replace("\r\n", "\r").replace('\n', "\r").as_bytes());
                        }
                    }
                    egui::Event::Copy => {
                        if let Some(text) = term::selection_text(t, pane.sel) {
                            ctx.copy_text(text);
                            pane.sel = None;
                        } else if alive {
                            t.send(&[3]);
                        }
                    }
                    egui::Event::Cut if alive => t.send(&[0x18]),
                    _ => {}
                }
            }
        }

        if let Some(s) = send_text {
            t.send(s.as_bytes());
        }

        let theme = term::Theme { fg: p.text, bg: p.bg, pal: p, cursor: st.cursor };
        term::draw(ui, term_rect.min, t, focused && has_focus, font, cs, &theme, pane.sel);

        if !t.alive() {
            let r = Rect::from_min_max(Pos2::new(term_rect.min.x, term_rect.max.y - 28.0), term_rect.max);
            painter.rect_filled(r, rad(st), p.hover);
            painter.text(
                r.left_center() + Vec2::new(12.0, 0.0),
                egui::Align2::LEFT_CENTER,
                crate::i18n::t("The session ended. Press Enter to restart."),
                FontId::proportional(13.0),
                p.dim,
            );
        }
    }
    if restart {
        pane.term = None;
        pane.sel = None;
    }
    action
}
