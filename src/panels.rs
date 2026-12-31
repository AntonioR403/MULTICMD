//! The three big areas of the window: the sidebar, the notices list and the workspace area.

use crate::i18n::t;
use crate::layout::{apply_drop, drop_target, DropSpot, Layout, Node};
use crate::pages::{tile_ui, Page, PageData, Tile};
use crate::pane::{pane_ui, PaneAction};
use crate::term;
use crate::theme::Settings;
use crate::widgets::{pill, rad, segmented, side_button, Icon};
use crate::{draw_logo, tagline, App, NAME};
use eframe::egui::{self, CornerRadius, FontId, Pos2, Rect, RichText, Stroke, Vec2};

/// Height taken by the buttons pinned to the bottom of the sidebar.
const BOTTOM_H: f32 = 38.0 + 36.0 * 5.0 + 8.0 * 5.0 + 6.0;

impl App {
    pub fn sidebar_ui(&mut self, ui: &mut egui::Ui, st: &Settings) {
        let p = st.pal();
        egui::Panel::left("sidebar")
            .exact_size(st.sidebar_w)
            .frame(egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(14, 16)).stroke(Stroke::new(1.0, p.line)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
                    draw_logo(ui.painter(), r, p.text, p.sidebar);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(RichText::new(NAME).size(16.0).strong().extra_letter_spacing(1.4));
                        ui.label(RichText::new(tagline()).size(11.0).color(p.dim));
                    });
                });
                ui.add_space(16.0);
                ui.label(RichText::new(t("WORKSPACES")).size(10.5).color(p.dim).extra_letter_spacing(0.8));
                ui.add_space(4.0);

                // the list scrolls; the buttons below it never move. Pages kept in the bar sit between them.
                let shell = {
                    let w = &self.spaces[self.active];
                    w.panes[w.focus.min(w.panes.len() - 1)].shell
                };
                let free = ui.available_height() - BOTTOM_H - 8.0;
                let pages_h = if self.sidebar_pages.is_empty() { 0.0 } else { (free - 120.0).clamp(0.0, 440.0) };
                let list_h = (free - pages_h).max(70.0);
                egui::ScrollArea::vertical().id_salt("spaces").max_height(list_h).auto_shrink([false, false]).show(ui, |ui| {
                    self.spaces_list(ui, st);
                    ui.add_space(6.0);
                    if side_button(ui, st, Some(Icon::Plus), t("New workspace"), false, None, None).clicked() {
                        let n = self.unique_name();
                        self.add_workspace(&n);
                    }
                });
                if !self.sidebar_pages.is_empty() && pages_h > 80.0 {
                    ui.add_space(6.0);
                    self.sidebar_pages_ui(ui, st, shell, pages_h - 6.0);
                }

                ui.add_space(8.0);
                ui.spacing_mut().item_spacing.y = 8.0;
                let seg_w = ui.available_width() / 2.0;
                let items = [(t("Dark"), Some(Icon::Moon)), (t("Light"), Some(Icon::Sun))];
                if let Some(i) = segmented(ui, st, &items, if self.settings.light { 1 } else { 0 }, seg_w, 38.0) {
                    self.settings.light = i == 1;
                }
                if side_button(ui, st, Some(Icon::Sliders), t("Settings"), self.page_active(Page::Settings), None, None).clicked() {
                    self.toggle_page(Page::Settings);
                }
                if side_button(ui, st, Some(Icon::Note), t("Notes"), self.page_active(Page::Notes), None, None).clicked() {
                    self.toggle_page(Page::Notes);
                }
                if side_button(ui, st, Some(Icon::List), t("Useful commands"), self.page_active(Page::Commands), None, None).clicked() {
                    self.toggle_page(Page::Commands);
                }
                let tag = Some(if self.shell == term::Shell::Cmd { "cmd" } else { "PS" }.to_string());
                if side_button(ui, st, Some(Icon::Prompt), t("New terminals"), false, None, tag)
                    .on_hover_text(t("Click to switch between cmd and PowerShell (PS). Applies to the next terminals."))
                    .clicked()
                {
                    self.shell = self.shell.toggle();
                }
                // Notices + the "?" help button
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let n = self.notices.len();
                    let w = ui.available_width() - 36.0 - 8.0;
                    let badge = if n > 0 { Some(n.to_string()) } else { None };
                    if side_button(ui, st, Some(Icon::Bell), t("Notices"), self.show_notices, Some(w), badge).clicked() {
                        self.show_notices = !self.show_notices;
                    }
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::click());
                    let hot = resp.hovered() || self.page_active(Page::Help);
                    ui.painter().rect_filled(r, rad(st), if hot { p.accent } else { p.hover });
                    ui.painter().rect_stroke(r, rad(st), Stroke::new(1.0, if hot { p.accent } else { p.line }), egui::StrokeKind::Inside);
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "?", FontId::proportional(19.0), if hot { p.bg } else { p.text });
                    if resp.on_hover_text(t("Help and instructions")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.toggle_page(Page::Help);
                    }
                });
            });
    }

    /// The pages kept in the left bar (Help, Useful commands, Notes), one above the other.
    fn sidebar_pages_ui(&mut self, ui: &mut egui::Ui, st: &Settings, shell: term::Shell, height: f32) {
        let n = self.sidebar_pages.len();
        let gap = 6.0;
        let each = ((height - gap * (n as f32 - 1.0)) / n as f32).max(120.0);
        let mut close: Option<Page> = None;
        let mut window: Option<Page> = None;
        let mut to_workspace: Option<(Page, DropSpot)> = None;
        for idx in 0..n {
            let page = self.sidebar_pages[idx];
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), each), egui::Sense::hover());
            let tile = Tile { id: 1_000_000 + page.index() as u32, page };
            let mut data = PageData { shell, cmd_search: &mut self.cmd_search, notes: &mut self.notes, settings: &mut self.settings, fonts: &mut self.fontui };
            let out = tile_ui(ui, st, &tile, rect, &mut data);
            if out.insert.is_some() {
                self.pending_insert = out.insert;
            }
            if out.close {
                close = Some(page);
            }
            if out.separate {
                window = Some(page);
            }
            if self.selftest_on() {
                let ctx = ui.ctx();
                if let Some(inner) = ctx.input(|i| i.viewport().inner_rect) {
                    let s = ctx.pixels_per_point();
                    if self.frames % 20 == 0 { crate::selftest::log(&format!("side header: rect {:?} inner {:?} ppp {}", rect, inner, s)); }
                    crate::selftest::DRAG_TEST.lock().unwrap().side_header = Some(((inner.min.x + rect.min.x + 60.0) * s, (inner.min.y + rect.min.y + 17.0) * s));
                }
            }

            // Dragging the page by its top bar takes it out of the bar: let go over the
            // workspace and it stays there (at the shaded place); let go outside the window and it
            // becomes a window of its own; let go in the bar again and nothing changes.
            if out.dragging || out.dropped {
                if self.selftest_on() { crate::selftest::log(&format!("side drag: dragging={} dropped={}", out.dragging, out.dropped)); }
                let pos = ui.input(|i| i.pointer.latest_pos());
                let outside = pos.is_none_or(|q| !ui.ctx().content_rect().contains(q));
                let over_workspace = pos.is_some_and(|q| q.x >= st.sidebar_w);
                let spot = pos.filter(|_| over_workspace && page.dockable()).and_then(|q| {
                    let w = &self.spaces[self.active];
                    drop_target(&w.rects, w.area, q, None, false)
                });
                let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("side_drag_preview")));
                if out.dragging {
                    if let Some(d) = spot {
                        paint_drop_preview(&painter, st, &d);
                    }
                    if let Some(q) = pos {
                        paint_drag_label(&painter, st, q, page.title());
                    }
                } else if let Some(d) = spot {
                    to_workspace = Some((page, d));
                } else if outside {
                    window = Some(page);
                }
            }
        }
        if let Some((page, d)) = to_workspace {
            self.dock_page(page, Some(d));
        } else if let Some(page) = window {
            self.sidebar_pages.retain(|p| *p != page);
            self.sep[page.index()] = true;
        } else if let Some(page) = close {
            self.sidebar_pages.retain(|p| *p != page);
        }
    }

    fn selftest_on(&self) -> bool {
        self.selftest.is_some()
    }

    fn spaces_list(&mut self, ui: &mut egui::Ui, st: &Settings) {
        let p = st.pal();
        let mut select = None;
        let mut close = None;
        let mut rename = None;
        let t_now = ui.input(|i| i.time) as f32;
        let pointer = ui.input(|i| i.pointer.hover_pos());
        let many = self.spaces.len() > 1;
        for i in 0..self.spaces.len() {
            let sel = i == self.active;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), egui::Sense::click());
            // "hovering the row" must stay true while the pointer is on the × that sits inside it
            let over_row = pointer.is_some_and(|q| rect.contains(q)) && ui.is_rect_visible(rect);
            if sel {
                ui.painter().rect_filled(rect, rad(st), p.hover);
                ui.painter().rect_stroke(rect, rad(st), Stroke::new(1.0, p.line), egui::StrokeKind::Inside);
            } else if over_row {
                ui.painter().rect_filled(rect, rad(st), p.hover.gamma_multiply(0.55));
            }
            // initial badge
            let badge = Rect::from_center_size(rect.left_center() + Vec2::new(22.0, 0.0), Vec2::splat(26.0));
            ui.painter().rect_filled(badge, CornerRadius::same(st.radius.min(8)), if sel { p.accent } else { p.line });
            let name = self.spaces[i].name.clone();
            let initial = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
            ui.painter().text(badge.center(), egui::Align2::CENTER_CENTER, initial, FontId::proportional(13.5), if sel { p.bg } else { p.text });

            // the × to close this workspace: on every row that is hovered (or the active one)
            let show_x = many && (over_row || sel);
            if show_x {
                let xr = Rect::from_center_size(rect.right_center() - Vec2::new(18.0, 0.0), Vec2::splat(24.0));
                let xresp = ui.interact(xr, ui.id().with(("close_space", i)), egui::Sense::click());
                let over_x = xresp.hovered();
                if over_x {
                    ui.painter().circle_filled(xr.center(), 12.0, p.line);
                }
                ui.painter().text(xr.center(), egui::Align2::CENTER_CENTER, "×", FontId::proportional(17.0), if over_x { p.text } else { p.dim });
                if xresp.on_hover_text(t("Close this workspace")).clicked() {
                    close = Some(i);
                }
            }

            if self.renaming == Some(i) {
                // rename right where the name is
                let er = Rect::from_min_max(rect.min + Vec2::new(44.0, 6.0), rect.max - Vec2::new(if show_x { 36.0 } else { 10.0 }, 6.0));
                let edit = egui::TextEdit::singleline(&mut self.spaces[i].name).font(FontId::proportional(14.0)).margin(Vec2::new(6.0, 4.0));
                let r = ui.put(er, edit);
                if self.rename_fresh {
                    r.request_focus();
                    self.rename_fresh = false;
                } else if r.lost_focus() || ui.input(|inp| inp.key_pressed(egui::Key::Enter) || inp.key_pressed(egui::Key::Escape)) {
                    if self.spaces[i].name.trim().is_empty() {
                        self.spaces[i].name = if name.trim().is_empty() { format!("{} {}", t("Workspace"), i + 1) } else { name.clone() };
                    }
                    self.renaming = None;
                }
                continue;
            }

            ui.painter().text(
                rect.left_center() + Vec2::new(44.0, 0.0),
                egui::Align2::LEFT_CENTER,
                &name,
                FontId::proportional(14.0),
                if sel { p.text } else { p.dim },
            );
            let w = &self.spaces[i];
            let dot = rect.right_center() - Vec2::new(if show_x { 46.0 } else { 16.0 }, 0.0);
            if w.attention {
                ui.painter().circle_filled(dot, 4.5, p.accent);
            } else if !sel && w.working() {
                let a = (0.5 + 0.5 * (t_now * 4.0).sin()) * 0.7 + 0.3;
                ui.painter().circle_filled(dot, 4.0, p.dim.gamma_multiply(a));
            } else if w.panes.len() > 1 {
                ui.painter().text(dot, egui::Align2::CENTER_CENTER, w.panes.len().to_string(), FontId::proportional(11.5), p.dim);
            }
            if resp.clicked() {
                select = Some(i);
            }
            if resp.double_clicked() {
                rename = Some(i);
            }
            resp.context_menu(|ui| {
                if ui.button(t("Rename")).clicked() {
                    rename = Some(i);
                    ui.close();
                }
                if many && ui.button(t("Close workspace")).clicked() {
                    close = Some(i);
                    ui.close();
                }
            });
        }
        if let Some(i) = close {
            self.close_space(i);
            self.renaming = None;
        } else if let Some(i) = select {
            self.active = i;
            self.spaces[i].attention = false;
            self.renaming = None;
        }
        if let Some(i) = rename {
            self.active = i;
            self.renaming = Some(i);
            self.rename_fresh = true;
        }
    }

    pub fn notices_ui(&mut self, ui: &mut egui::Ui, st: &Settings) {
        if !self.show_notices {
            return;
        }
        let p = st.pal();
        egui::Panel::right("notices")
            .exact_size(290.0)
            .frame(egui::Frame::new().fill(p.sidebar).inner_margin(egui::Margin::symmetric(14, 16)).stroke(Stroke::new(1.0, p.line)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t("Notices")).size(16.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if pill(ui, st, t("Clear"), false, false).clicked() {
                            self.notices.clear();
                        }
                    });
                });
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(t("They tell you what happens in the workspaces you are not looking at: a program finished, called for attention or went quiet after working (for example, claude waiting for you).")).size(12.0).color(p.dim),
                    )
                    .wrap(),
                );
                ui.add_space(8.0);
                if self.notices.is_empty() {
                    ui.label(RichText::new(t("Nothing new has happened yet.")).size(13.0).color(p.dim));
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for n in &self.notices {
                        egui::Frame::new()
                            .fill(p.hover.gamma_multiply(0.6))
                            .stroke(Stroke::new(1.0, p.line))
                            .corner_radius(rad(st))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.colored_label(if n.good { p.accent } else { p.dim }, "●");
                                    ui.label(RichText::new(&n.ws).strong());
                                    ui.label(RichText::new(&n.at).size(11.5).color(p.dim));
                                });
                                ui.add(egui::Label::new(RichText::new(t(n.text)).size(13.0).color(p.dim)).wrap());
                            });
                    }
                });
            });
    }

    /// Top bar + the tiles (terminals and docked pages). Returns true when "Split" was pressed.
    pub fn main_ui(&mut self, ui: &mut egui::Ui, st: &Settings) -> bool {
        let p = st.pal();
        let active = self.active;
        let mut do_split = false;
        let insert = self.pending_insert.take();
        let mut sep_page: Option<Page> = None;
        let mut sidebar_dock: Option<Page> = None;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(p.sidebar)).show(ui, |ui| {
            let w = &mut self.spaces[active];
            let n = w.panes.len();
            let mut new_focus = None;
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(14.0);
                // the workspace title: a coloured badge with the initial, the name and a quiet line below
                let (badge, _) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::hover());
                ui.painter().rect_filled(badge, CornerRadius::same(st.radius.min(12)), p.accent);
                let initial = w.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
                ui.painter().text(badge.center(), egui::Align2::CENTER_CENTER, initial, FontId::proportional(18.0), p.bg);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new(&w.name).size(19.0).strong());
                    ui.label(RichText::new(format!("{} {}", n, if n == 1 { t("terminal") } else { t("terminals") })).size(11.5).color(p.dim));
                });
                if n > 1 {
                    ui.add_space(8.0);
                    for i in 0..n {
                        let on = i == w.focus;
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::click());
                        let fill = if on { p.accent } else if resp.hovered() { p.hover } else { p.hover.gamma_multiply(0.7) };
                        ui.painter().rect_filled(r, rad(st), fill);
                        if !on {
                            ui.painter().rect_stroke(r, rad(st), Stroke::new(1.0, p.line), egui::StrokeKind::Inside);
                        }
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, (i + 1).to_string(), FontId::proportional(13.0), if on { p.bg } else { p.dim });
                        if resp.on_hover_text(format!("{} {}", t("Terminal"), i + 1)).clicked() {
                            new_focus = Some(i);
                        }
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(14.0);
                    if pill(ui, st, t("＋  Split"), false, true).on_hover_text("Ctrl+Shift+D").clicked() {
                        do_split = true;
                    }
                    ui.add_space(6.0);
                    let cur = match w.layout {
                        Layout::Columns => 0,
                        Layout::Rows => 1,
                        Layout::Grid => 2,
                        Layout::Custom => usize::MAX,
                    };
                    let items: [(&str, Option<Icon>); 3] = [(t("Columns"), None), (t("Rows"), None), (t("Grid"), None)];
                    if let Some(i) = segmented(ui, st, &items, cur, 76.0, 32.0) {
                        w.layout = [Layout::Columns, Layout::Rows, Layout::Grid][i];
                        w.rebuild();
                    }
                });
            });
            ui.add_space(6.0);
            let area = ui.available_rect_before_wrap();
            let area = Rect::from_min_max(area.min + Vec2::new(9.0, 0.0), area.max - Vec2::new(9.0, 5.0));
            ui.allocate_rect(area, egui::Sense::hover());
            let font = FontId::monospace(st.font_size);
            let cs = term::cell_size(ui.ctx(), &font, st.line_h);

            // where each tile goes (and the draggable dividers between them)
            let mut placed = vec![];
            let mut counter = 0;
            if w.tree.place(ui, area, p.accent, &mut placed, &mut counter) {
                w.layout = Layout::Custom;
            }
            w.area = area;
            w.rects = placed.clone();
            let shell = w.panes[w.focus.min(w.panes.len() - 1)].shell;
            let mut close_pane = None;
            let mut close_tile = None;
            let mut drag_src: Option<(u32, String)> = None;
            let mut dropped_src: Option<u32> = None;
            for (pid, rect) in placed {
                if let Some(i) = w.panes.iter().position(|q| q.id == pid) {
                    let focused = i == w.focus;
                    let text = if focused { insert.as_deref() } else { None };
                    match pane_ui(ui, &mut w.panes[i], rect.shrink(5.0), focused, n > 1, &font, cs, st, text) {
                        PaneAction::Focus => new_focus = Some(i),
                        PaneAction::Close => close_pane = Some(i),
                        PaneAction::None => {}
                    }
                    if w.panes[i].dragging {
                        drag_src = Some((pid, format!("{} {}", t("Terminal"), i + 1)));
                    }
                    if w.panes[i].dropped {
                        dropped_src = Some(pid);
                    }
                } else if let Some(ti) = w.tiles.iter().position(|q| q.id == pid) {
                    let mut data = PageData { shell, cmd_search: &mut self.cmd_search, notes: &mut self.notes, settings: &mut self.settings, fonts: &mut self.fontui };
                    let out = tile_ui(ui, st, &w.tiles[ti], rect.shrink(5.0), &mut data);
                    if out.insert.is_some() {
                        self.pending_insert = out.insert;
                    }
                    if out.close {
                        close_tile = Some(pid);
                    }
                    if out.separate {
                        sep_page = Some(w.tiles[ti].page);
                        close_tile = Some(pid);
                    }
                    if out.dragging {
                        drag_src = Some((pid, w.tiles[ti].page.title().to_string()));
                    }
                    if out.dropped {
                        dropped_src = Some(pid);
                    }
                }
            }

            // moving a tile: show where it would land and place it when let go
            let src = drag_src.as_ref().map(|(i, _)| *i).or(dropped_src);
            if let Some(src) = src {
                if let Some(pos) = ui.input(|i| i.pointer.latest_pos()) {
                    // a docked page can also be let go over the left bar, to keep it there
                    let tile_page = w.tiles.iter().find(|q| q.id == src).map(|q| q.page);
                    let over_sidebar = tile_page.is_some_and(|pg| pg.dockable()) && pos.x < st.sidebar_w;
                    let spot = if over_sidebar { None } else { drop_target(&w.rects, area, pos, Some(src), true) };
                    if over_sidebar {
                        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("tile_sidebar_preview")));
                        paint_sidebar_preview(&painter, st, st.sidebar_w, ui.ctx().content_rect().height());
                    }
                    if let Some(d) = spot {
                        paint_drop_preview(ui.painter(), st, &d);
                    }
                    if let Some((_, label)) = &drag_src {
                        paint_drag_label(&ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("tile_drag_label"))), st, pos, label);
                    }
                    if dropped_src == Some(src) && over_sidebar {
                        sidebar_dock = tile_page;
                        close_tile = Some(src);
                    }
                    if dropped_src == Some(src) {
                        if let Some(d) = spot {
                            let tree = std::mem::replace(&mut w.tree, Node::Leaf(0));
                            w.tree = apply_drop(tree, src, &d);
                            w.layout = Layout::Custom;
                        }
                    }
                }
            }

            // a page dragged out of the window turns back into a window of its own
            if let Some(src) = dropped_src {
                let outside = ui.input(|i| i.pointer.latest_pos()).is_none_or(|p| !ui.ctx().content_rect().contains(p));
                if outside {
                    if let Some(tile) = w.tiles.iter().find(|q| q.id == src) {
                        sep_page = Some(tile.page);
                        close_tile = Some(src);
                    }
                }
            }

            if let Some(f) = new_focus {
                w.focus = f;
            }
            if let Some(i) = close_pane {
                w.remove_pane(i);
            }
            if let Some(id) = close_tile {
                w.close_tile(id);
            }
        });
        if let Some(page) = sidebar_dock {
            self.dock_sidebar(page);
        }
        if let Some(page) = sep_page {
            self.sep[page.index()] = true;
        }
        do_split
    }
}

pub fn paint_drop_preview(painter: &egui::Painter, st: &Settings, d: &DropSpot) {
    let p = st.pal();
    let r = d.preview.shrink(4.0);
    painter.rect_filled(r, rad(st), p.accent.gamma_multiply(0.22));
    painter.rect_stroke(r, rad(st), Stroke::new(2.0, p.accent), egui::StrokeKind::Inside);
}

pub fn paint_drag_label(painter: &egui::Painter, st: &Settings, pos: Pos2, label: &str) {
    let p = st.pal();
    let g = painter.layout_no_wrap(label.to_string(), FontId::proportional(12.5), p.bg);
    let r = Rect::from_min_size(pos + Vec2::new(14.0, 14.0), g.size() + Vec2::new(20.0, 12.0));
    painter.rect_filled(r, rad(st), p.accent);
    painter.galley(r.min + Vec2::new(10.0, 6.0), g, p.bg);
}

/// Shaded left bar: "let go here to keep the page in the bar".
pub fn paint_sidebar_preview(painter: &egui::Painter, st: &Settings, width: f32, height: f32) {
    let p = st.pal();
    let r = Rect::from_min_size(Pos2::new(4.0, 4.0), Vec2::new(width - 8.0, height - 8.0));
    painter.rect_filled(r, rad(st), p.accent.gamma_multiply(0.2));
    painter.rect_stroke(r, rad(st), Stroke::new(2.0, p.accent), egui::StrokeKind::Inside);
}
