//! The extra pages (help, useful commands, notes, settings). Each one opens as a window of its
//! own (with its own button on the Windows taskbar) and, except Settings, can also be added to
//! a workspace as a tile that is moved around like a terminal.

use crate::cheats;
use crate::i18n::t;
use crate::notes::NotesState;
use crate::settings::{settings_content, SettingsUi};
use crate::term::Shell;
use crate::theme::{Palette, Settings};
use crate::widgets::pill;
use crate::{tagline, NAME};
use eframe::egui::{self, CornerRadius, FontId, Pos2, Rect, RichText, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Help,
    Commands,
    Notes,
    Settings,
}

impl Page {
    pub const ALL: [Page; 4] = [Page::Help, Page::Commands, Page::Notes, Page::Settings];
    pub fn title(self) -> &'static str {
        match self {
            Page::Help => t("Help"),
            Page::Commands => t("Useful commands"),
            Page::Notes => t("Notes"),
            Page::Settings => t("Settings"),
        }
    }
    /// Settings always stays a window; the other pages can also live inside a workspace.
    pub fn dockable(self) -> bool {
        self != Page::Settings
    }
    pub fn index(self) -> usize {
        match self {
            Page::Help => 0,
            Page::Commands => 1,
            Page::Notes => 2,
            Page::Settings => 3,
        }
    }
}

pub struct Tile {
    pub id: u32,
    pub page: Page,
}

/// What the pages need from the rest of the app.
pub struct PageData<'a> {
    pub shell: Shell,
    pub cmd_search: &'a mut String,
    pub notes: &'a mut NotesState,
    pub settings: &'a mut Settings,
    pub fonts: &'a mut SettingsUi,
}

#[derive(Default)]
pub struct TileOut {
    pub close: bool,
    pub separate: bool,
    pub dragging: bool,
    pub dropped: bool,
    pub insert: Option<String>,
}

// ------------------------------------------------------------------ small building blocks

pub fn card(ui: &mut egui::Ui, st: &Settings, title: &str, body: &mut dyn FnMut(&mut egui::Ui)) {
    let p = st.pal();
    egui::Frame::new()
        .fill(p.hover.gamma_multiply(0.5))
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(CornerRadius::same(st.radius.saturating_add(4)))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(RichText::new(title).size(16.0).strong().color(p.accent));
            body(ui);
        });
}

pub fn bullet(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.horizontal_top(|ui| {
        ui.label(RichText::new("•").size(14.5).color(p.accent));
        ui.add(egui::Label::new(RichText::new(text).size(14.5)).wrap());
    });
}

fn keycaps(ui: &mut egui::Ui, st: &Settings, parts: &[&str]) {
    let p = st.pal();
    ui.spacing_mut().item_spacing.x = 4.0;
    for (i, part) in parts.iter().enumerate() {
        if *part == "or" {
            ui.label(RichText::new(t("or")).size(12.5).color(p.dim));
            continue;
        }
        if i > 0 && parts[i - 1] != "or" {
            ui.label(RichText::new("+").size(12.5).color(p.dim));
        }
        egui::Frame::new()
            .fill(p.hover)
            .stroke(Stroke::new(1.0, p.line))
            .corner_radius(CornerRadius::same(st.radius.min(6)))
            .inner_margin(egui::Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.label(RichText::new(*part).monospace().size(12.5).color(p.text));
            });
    }
}

// ------------------------------------------------------------------ help

pub fn help_content(ui: &mut egui::Ui, st: &Settings) {
    let p = st.pal();
    ui.spacing_mut().item_spacing.y = 10.0;
    let key = |ui: &mut egui::Ui, parts: &[&str], d: &str| {
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(290.0, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                keycaps(ui, st, parts);
            });
            ui.add(egui::Label::new(RichText::new(d).size(14.5)).wrap());
        });
    };

    ui.label(RichText::new(format!("{NAME} • {}", tagline())).size(18.0).strong());
    ui.label(RichText::new(t("Gathers several Windows terminals in one window, organised in workspaces.")).size(14.0).color(p.dim));
    ui.add_space(2.0);

    card(ui, st, t("Workspaces"), &mut |ui| {
        bullet(ui, &p, t("Each workspace (in the left bar) is a group of terminals, like a tab."));
        bullet(ui, &p, t("“New workspace” creates another one. The × at the right of its name closes it."));
        bullet(ui, &p, t("Double-click a name to rename it right there (Enter confirms, Esc cancels)."));
    });
    card(ui, st, t("Terminals inside a workspace"), &mut |ui| {
        bullet(ui, &p, t("“Split” divides the active terminal in two (up to 6 in total)."));
        bullet(ui, &p, t("“Columns”, “Rows” and “Grid” arrange all the terminals at once."));
        bullet(ui, &p, t("Drag the line between two terminals to give them the space you want."));
        bullet(ui, &p, t("Drag a terminal by its top bar to move it, as when snapping windows: drop it on the left, right, top or bottom of another terminal, or at the edge of the area to take a whole side. Drop it in the middle of another one to swap them."));
        bullet(ui, &p, t("The numbers next to the workspace name switch terminal; you can also click a terminal."));
        bullet(ui, &p, t("The × in the corner of a terminal closes it."));
    });
    card(ui, st, t("Shortcuts"), &mut |ui| {
        key(ui, &["Ctrl", "Shift", "N"], t("New workspace"));
        key(ui, &["Ctrl", "Shift", "D"], t("Split: new terminal"));
        key(ui, &["Ctrl", "Shift", "W"], t("Close the current terminal"));
        key(ui, &["Ctrl", "Shift", "←", "or", "→"], t("Go to the terminal on the left or on the right"));
        key(ui, &["Ctrl", "Shift", "↑", "or", "↓"], t("Go to the terminal above or below"));
        key(ui, &["Ctrl", "Tab"], t("Go to the next workspace"));
        key(ui, &["Ctrl", "Shift", "Tab"], t("Go to the previous workspace"));
        key(ui, &["Shift", "Enter"], t("New line (for example in claude)"));
    });
    card(ui, st, t("Extra pages"), &mut |ui| {
        bullet(ui, &p, t("Help, Useful commands, Notes and Settings open as windows of their own, each with its own button on the Windows taskbar."));
        bullet(ui, &p, t("Drag a page's window by its title bar over the main window or over the left bar and let go: the shaded area shows where it will land, and it stays there. Drag it back out of the window to make it a window again."));
        bullet(ui, &p, t("The “Add to workspace” button does the same without dragging. Settings always stays a window."));
        bullet(ui, &p, t("A page inside a workspace is moved like a terminal: drag its top bar. The window icon turns it back into a window of its own."));
        bullet(ui, &p, t("A page kept in the left bar leaves it the same way: drag its top bar over the workspace to put it there, or outside the window to make it a window again."));
    });
    card(ui, st, t("Notices: what they are for"), &mut |ui| {
        bullet(ui, &p, t("They save you from watching every workspace: they tell you what happens in the workspaces you are not looking at."));
        bullet(ui, &p, t("A notice appears when a program finishes, calls for attention (bell) or goes quiet after working for a while, for example claude waiting for an answer from you."));
        bullet(ui, &p, t("A dot in the accent colour next to a workspace means “look here”. A pulsing grey dot means “still working”."));
        bullet(ui, &p, t("The full list is in the “Notices” button. It only shows what happened in other workspaces, so it can be empty."));
    });
    card(ui, st, t("Notes"), &mut |ui| {
        bullet(ui, &p, t("A notepad to leave reminders, for example for the next day. Everything is saved automatically."));
    });
    card(ui, st, t("Customise"), &mut |ui| {
        bullet(ui, &p, t("“Settings” changes the language, the theme (dark or light), the colours, the font, the size, the cursor and the roundness."));
        bullet(ui, &p, t("The Dark / Light switch in the left bar changes the theme at once."));
        bullet(ui, &p, t("Your choices are saved."));
    });
    card(ui, st, t("Privacy"), &mut |ui| {
        bullet(ui, &p, t("MULTICMD is made for personal use. It does not collect, send or share any data: everything stays on your computer."));
        bullet(ui, &p, t("Your settings, notes and added languages are plain files in the app's own folder (called MULTICMD, inside AppData). You can delete them at any time."));
    });
    card(ui, st, t("Closing the application"), &mut |ui| {
        bullet(ui, &p, t("If programs are still working (like claude), the app asks whether to end them now or “close when they finish”: the window minimises and closes by itself as soon as they are done."));
    });
}

// ------------------------------------------------------------------ useful commands

/// Returns the command that was clicked, if any.
pub fn commands_content(ui: &mut egui::Ui, st: &Settings, shell: Shell, search: &mut String) -> Option<String> {
    let p = st.pal();
    let mut insert = None;
    ui.add(egui::Label::new(RichText::new(t("Click a command to type it in the active terminal. It only runs when you press Enter.")).size(13.0).color(p.dim)).wrap());
    ui.add_space(4.0);
    ui.add(egui::TextEdit::singleline(search).hint_text(t("Search commands…")).desired_width(f32::INFINITY));
    ui.add_space(6.0);
    let q = search.to_lowercase();
    egui::ScrollArea::vertical().id_salt("cmds_scroll").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 10.0;
        for g in cheats::groups(shell) {
            let items: Vec<_> = g
                .items
                .iter()
                .filter(|(c, d)| q.is_empty() || c.to_lowercase().contains(&q) || t(d).to_lowercase().contains(&q))
                .collect();
            if items.is_empty() {
                continue;
            }
            card(ui, st, t(g.title), &mut |ui| {
                for (cmd, desc) in &items {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    let b = egui::Button::new(RichText::new(*cmd).monospace().size(13.0).color(p.text)).fill(p.hover).wrap();
                    if ui.add(b).on_hover_text(t("Click to type it in the terminal")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        insert = Some(cmd.to_string());
                    }
                    ui.add(egui::Label::new(RichText::new(t(desc)).size(13.5).color(p.dim)).wrap());
                    ui.add_space(4.0);
                }
            });
        }
    });
    insert
}

/// The slim row at the top of a page's own window: puts the page inside the workspace.
pub fn window_toolbar(ui: &mut egui::Ui, st: &Settings) -> bool {
    let mut add = false;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if pill(ui, st, t("Add to workspace"), false, false).on_hover_text(t("Put this page inside the current workspace, next to your terminals.")).clicked() {
                add = true;
            }
        });
    });
    ui.add_space(6.0);
    add
}

// ------------------------------------------------------------------ one page's body

/// The content of a page; returns a command to type when one was clicked.
pub fn page_body(ui: &mut egui::Ui, st: &Settings, page: Page, data: &mut PageData) -> Option<String> {
    match page {
        Page::Help => {
            egui::ScrollArea::vertical().id_salt("help_scroll").auto_shrink([false, false]).show(ui, |ui| help_content(ui, st));
            None
        }
        Page::Commands => commands_content(ui, st, data.shell, data.cmd_search),
        Page::Notes => {
            crate::notes_ui::notes_content(ui, st, data.notes);
            None
        }
        Page::Settings => {
            settings_content(ui, data.settings, data.fonts);
            None
        }
    }
}

// ------------------------------------------------------------------ docked tile

fn header_button(ui: &mut egui::Ui, id: egui::Id, center: Pos2, tip: &str, draw: impl FnOnce(&egui::Painter, Pos2, egui::Color32)) -> bool {
    let p = crate::theme::pal();
    let r = Rect::from_center_size(center, Vec2::splat(22.0));
    let resp = ui.interact(r, id, egui::Sense::click());
    let painter = ui.painter();
    if resp.hovered() {
        painter.circle_filled(r.center(), 11.0, p.hover);
    }
    draw(painter, r.center(), if resp.hovered() { p.text } else { p.dim });
    resp.on_hover_text(tip).clicked()
}

/// A page docked in the workspace, drawn as a card with a draggable top bar.
pub fn tile_ui(ui: &mut egui::Ui, st: &Settings, tile: &Tile, rect: Rect, data: &mut PageData) -> TileOut {
    let p = st.pal();
    let ctx = ui.ctx().clone();
    let mut out = TileOut::default();
    let painter = ui.painter().clone();
    let card = CornerRadius::same(st.radius.saturating_add(2));
    painter.rect_filled(rect, card, p.bg);
    if st.pane_lines {
        painter.rect_stroke(rect, card, Stroke::new(1.0, p.line), egui::StrokeKind::Inside);
    }
    let header_h = 34.0;

    // header: title + "own window" + "float" + close
    let hdr = Rect::from_min_max(rect.min, Pos2::new(rect.max.x - 74.0, rect.min.y + header_h));
    let hresp = ui.interact(hdr, egui::Id::new(("tilehdr", tile.id)), egui::Sense::drag());
    if hresp.hovered() && !hresp.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::Grab);
    }
    if hresp.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        out.dragging = true;
    }
    if hresp.drag_stopped() {
        out.dropped = true;
    }
    painter.circle_filled(rect.min + Vec2::new(17.0, header_h / 2.0), 3.5, p.accent);
    painter.text(rect.min + Vec2::new(29.0, header_h / 2.0), egui::Align2::LEFT_CENTER, tile.page.title(), FontId::proportional(12.5), p.text);

    let y = rect.min.y + header_h / 2.0;
    out.close = header_button(ui, egui::Id::new(("tileclose", tile.id)), Pos2::new(rect.max.x - 20.0, y), t("Close"), |pt, c, col| {
        pt.text(c, egui::Align2::CENTER_CENTER, "×", FontId::proportional(17.0), col);
    });
    out.separate = header_button(ui, egui::Id::new(("tilesep", tile.id)), Pos2::new(rect.max.x - 46.0, y), t("Open it in a window of its own, with its own button on the taskbar."), |pt, c, col| {
        // a window with a title bar
        let s = Stroke::new(1.3, col);
        let r = Rect::from_center_size(c, Vec2::new(14.0, 11.0));
        pt.rect_stroke(r, 2.0, s, egui::StrokeKind::Inside);
        pt.line_segment([r.left_top() + Vec2::new(0.0, 3.5), r.right_top() + Vec2::new(0.0, 3.5)], s);
    });

    // content
    let inner = Rect::from_min_max(rect.min + Vec2::new(14.0, header_h + 2.0), rect.max - Vec2::new(14.0, 12.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(inner.expand(1.0));
    out.insert = page_body(&mut child, st, tile.page, data);
    out
}
