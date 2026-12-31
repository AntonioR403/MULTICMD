#![allow(deprecated)] // some egui functions were renamed; the old names still work
#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod cheats;
mod command;
mod fonts;
mod i18n;
mod layout;
mod notes;
mod notes_ui;
mod os;
mod selftest;
mod pages;
mod pane;
mod settings;
mod panels;
mod term;
mod theme;
mod uninstall;
mod widgets;
mod windows;

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2};
use i18n::t;
use layout::{apply_drop, drop_target, neighbour, Dir, DropSpot, Layout, Node, Target, Zone};
use notes::NotesState;
use pages::{Page, PageData, Tile};
use pane::Pane;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use term::Shell;
use theme::{CursorStyle, Settings};
use settings::SettingsUi;
use windows::QuitChoice;

pub const NAME: &str = "MULTICMD";

pub fn tagline() -> &'static str {
    t("All your terminals, together")
}

// ---------- logo: a soft square holding a prompt chevron and a cursor ----------
fn seg_dist(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (px, py, ax, ay, bx, by) = (p.0, p.1, a.0, a.1, b.0, b.1);
    let (dx, dy) = (bx - ax, by - ay);
    let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    ((px - (ax + t * dx)).powi(2) + (py - (ay + t * dy)).powi(2)).sqrt()
}

fn icon_rgba(n: usize) -> Vec<u8> {
    let mut out = vec![0u8; n * n * 4];
    let r = 0.24f32;
    for y in 0..n {
        for x in 0..n {
            let p = ((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
            let q = ((p.0 - 0.5).abs() - (0.5 - r), (p.1 - 0.5).abs() - (0.5 - r));
            let d = (q.0.max(0.0).powi(2) + q.1.max(0.0).powi(2)).sqrt() + q.0.max(q.1).min(0.0) - r;
            let aa = 1.0 / n as f32;
            let cover = (0.5 - d / aa).clamp(0.0, 1.0);
            let g = seg_dist(p, (0.33, 0.33), (0.52, 0.5))
                .min(seg_dist(p, (0.52, 0.5), (0.33, 0.67)))
                .min(seg_dist(p, (0.58, 0.67), (0.72, 0.67)));
            let ink = (0.5 - (g - 0.045) / aa).clamp(0.0, 1.0);
            let bg = (236.0, 232.0, 224.0);
            let fg = (22.0, 22.0, 26.0);
            let i = (y * n + x) * 4;
            out[i] = (bg.0 * (1.0 - ink) + fg.0 * ink) as u8;
            out[i + 1] = (bg.1 * (1.0 - ink) + fg.1 * ink) as u8;
            out[i + 2] = (bg.2 * (1.0 - ink) + fg.2 * ink) as u8;
            out[i + 3] = (cover * 255.0) as u8;
        }
    }
    out
}

pub fn draw_logo(p: &egui::Painter, rect: Rect, square: Color32, glyph: Color32) {
    let s = rect.width();
    let at = |x: f32, y: f32| Pos2::new(rect.min.x + x * s, rect.min.y + y * s);
    p.rect_filled(rect, CornerRadius::same((0.24 * s) as u8), square);
    let st = Stroke::new(0.09 * s, glyph);
    p.line_segment([at(0.33, 0.33), at(0.52, 0.5)], st);
    p.line_segment([at(0.52, 0.5), at(0.33, 0.67)], st);
    p.line_segment([at(0.58, 0.67), at(0.72, 0.67)], st);
    for c in [at(0.33, 0.33), at(0.52, 0.5), at(0.33, 0.67), at(0.58, 0.67), at(0.72, 0.67)] {
        p.circle_filled(c, 0.045 * s, glyph);
    }
}

// ---------- model ----------
pub struct Workspace {
    pub name: String,
    pub panes: Vec<Pane>,
    pub tiles: Vec<Tile>,
    pub focus: usize,
    pub layout: Layout,
    pub tree: Node,
    pub rects: Vec<(u32, Rect)>,
    pub area: Rect,
    pub attention: bool,
}

impl Workspace {
    fn new(name: String, first: Pane) -> Self {
        let id = first.id;
        Workspace {
            name,
            panes: vec![first],
            tiles: vec![],
            focus: 0,
            layout: Layout::Grid,
            tree: Node::Leaf(id),
            rects: vec![],
            area: Rect::ZERO,
            attention: false,
        }
    }
    fn ids(&self) -> Vec<u32> {
        self.panes.iter().map(|p| p.id).collect()
    }
    /// Arranges the terminals by the chosen layout; docked pages keep a column on the right.
    pub fn rebuild(&mut self) {
        let kind = if self.layout == Layout::Custom { Layout::Grid } else { self.layout };
        let panes = Node::build(kind, &self.ids());
        self.tree = if self.tiles.is_empty() {
            panes
        } else {
            let tiles: Vec<Node> = self.tiles.iter().map(|t| Node::Leaf(t.id)).collect();
            Node::Split { vert: true, ratio: 0.7, a: Box::new(panes), b: Box::new(Node::chain(false, tiles)) }
        };
    }
    pub fn working(&self) -> bool {
        self.panes.iter().any(|p| p.last_out.is_some_and(|t| t.elapsed() < Duration::from_millis(1500)))
    }
    fn add_pane(&mut self, pane: Pane) {
        let (new_id, focus_id) = (pane.id, self.panes[self.focus.min(self.panes.len() - 1)].id);
        if self.layout == Layout::Custom {
            // split the active terminal along its longer side
            let vert = self.rects.iter().find(|(i, _)| *i == focus_id).is_none_or(|(_, r)| r.width() >= r.height());
            let zone = if vert { Zone::Right } else { Zone::Bottom };
            let spot = DropSpot { target: Target::Leaf(focus_id), zone, preview: Rect::ZERO };
            let tree = std::mem::replace(&mut self.tree, Node::Leaf(0));
            self.tree = apply_drop(tree, new_id, &spot);
            self.panes.push(pane);
        } else {
            self.panes.push(pane);
            self.rebuild();
        }
        self.focus = self.panes.len() - 1;
    }
    pub fn remove_pane(&mut self, idx: usize) {
        if self.panes.len() <= 1 || idx >= self.panes.len() {
            return;
        }
        let id = self.panes[idx].id;
        self.panes.remove(idx);
        self.remove_leaf(id);
        self.focus = self.focus.min(self.panes.len() - 1);
    }
    fn remove_leaf(&mut self, id: u32) {
        if self.layout == Layout::Custom {
            let tree = std::mem::replace(&mut self.tree, Node::Leaf(0));
            match tree.remove(id) {
                Some(t) => self.tree = t,
                None => self.rebuild(),
            }
        } else {
            self.rebuild();
        }
    }
    pub fn close_tile(&mut self, id: u32) {
        self.tiles.retain(|t| t.id != id);
        self.remove_leaf(id);
    }
    pub fn tile_of(&self, page: Page) -> Option<u32> {
        self.tiles.iter().find(|t| t.page == page).map(|t| t.id)
    }
    /// Puts a page into the layout, at the place it was dropped (or the right side).
    fn dock(&mut self, id: u32, page: Page, spot: Option<DropSpot>) {
        let spot = spot.unwrap_or(DropSpot { target: Target::Root, zone: Zone::Right, preview: Rect::ZERO });
        self.tiles.push(Tile { id, page });
        let tree = std::mem::replace(&mut self.tree, Node::Leaf(0));
        self.tree = apply_drop(tree, id, &spot);
        self.layout = Layout::Custom;
    }
    fn cycle_focus(&mut self, forward: bool) {
        let n = self.panes.len();
        if n > 1 {
            self.focus = if forward { (self.focus + 1) % n } else { (self.focus + n - 1) % n };
        }
    }
    /// Move to the terminal that sits in that direction on screen.
    fn go(&mut self, dir: Dir) {
        let cur = self.panes[self.focus.min(self.panes.len() - 1)].id;
        let only_terminals: Vec<(u32, Rect)> = self.rects.iter().filter(|(i, _)| self.panes.iter().any(|p| p.id == *i)).cloned().collect();
        if let Some(id) = neighbour(&only_terminals, cur, dir) {
            if let Some(i) = self.panes.iter().position(|p| p.id == id) {
                self.focus = i;
                return;
            }
        }
        self.cycle_focus(matches!(dir, Dir::Right | Dir::Down));
    }
}

pub struct Notice {
    pub ws: String,
    pub text: &'static str,
    pub good: bool,
    pub at: String,
}

pub struct App {
    pub spaces: Vec<Workspace>,
    pub active: usize,
    pub next_id: u32,
    pub notices: Vec<Notice>,
    pub show_notices: bool,
    /// pages open as windows of their own (with a taskbar button)
    pub sep: [bool; 4],
    icon: std::sync::Arc<egui::IconData>,
    win_prev: [Option<Rect>; 4],
    win_drag: Option<Page>,
    dock_spot: Option<DropSpot>,
    prev_down: bool,
    pub selftest: Option<String>,
    /// pages kept in the left bar, under the workspaces
    pub sidebar_pages: Vec<Page>,
    win_opened: [Option<Instant>; 4],
    last_notice: std::collections::HashMap<String, Instant>,
    pub cmd_search: String,
    pub notes: NotesState,
    pub pending_insert: Option<String>,
    pub quit: Option<Vec<String>>,
    pub confirmed_quit: bool,
    /// set while the app waits for the programs to finish before closing itself
    pub closing: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub renaming: Option<usize>,
    pub rename_fresh: bool,
    pub shell: Shell,
    pub settings: Settings,
    pub fontui: SettingsUi,
    applied: Option<Settings>,
    applied_zoom: f32,
    saved: Settings,
    persist: bool,
    pub frames: u32,
    shot: Option<String>,
    autorun: Option<String>,
    started: Instant,
}

pub fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

fn clock() -> String {
    chrono::Local::now().format("%H:%M").to_string()
}

fn load_fonts(ctx: &egui::Context, mono_path: &str) {
    let mut fonts = egui::FontDefinitions::default();
    let default_mono = fonts.families.get(&egui::FontFamily::Monospace).cloned().unwrap_or_default();
    let mut have = |name: &str, path: &str| -> bool {
        match std::fs::read(path) {
            Ok(bytes) => {
                fonts.font_data.insert(name.to_string(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
                true
            }
            Err(_) => false,
        }
    };
    let chosen = !mono_path.is_empty() && have("userfont", mono_path);
    let cascadia = have("cascadia", "C:/Windows/Fonts/CascadiaMono.ttf");
    let consolas = have("consolas", "C:/Windows/Fonts/consola.ttf");
    let segoe = have("segoeui", "C:/Windows/Fonts/segoeui.ttf");
    let symbols = have("symbols", "C:/Windows/Fonts/seguisym.ttf");

    let mut order: Vec<String> = vec![];
    if chosen {
        order.push("userfont".into());
    }
    if cascadia {
        order.push("cascadia".into());
    }
    if consolas {
        order.push("consolas".into());
    }
    order.extend(default_mono);
    if symbols {
        order.push("symbols".into());
    }
    fonts.families.insert(egui::FontFamily::Monospace, order);

    let prop = fonts.families.entry(egui::FontFamily::Proportional).or_default();
    if segoe {
        prop.insert(0, "segoeui".to_string());
    }
    if symbols {
        prop.push("symbols".to_string());
    }
    ctx.set_fonts(fonts);
}

fn arg_value(name: &str) -> Option<String> {
    std::env::args().skip_while(|a| a != name).nth(1)
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, shot: Option<String>) -> Self {
        i18n::load_custom();
        let selftest: Option<String> = if std::env::args().any(|a| a == "--selftest-leave") {
            Some("leave".to_string())
        } else if std::env::args().any(|a| a == "--selftest-split") {
            Some("split".to_string())
        } else if std::env::args().any(|a| a == "--selftest-focus") {
            Some("focus".to_string())
        } else if std::env::args().any(|a| a == "--selftest-open") {
            Some("open".to_string())
        } else if std::env::args().any(|a| a == "--selftest-drag") {
            Some(arg_value("--selftest-drag").filter(|v| !v.starts_with("--")).unwrap_or_else(|| "workspace".to_string()))
        } else {
            None
        };
        let persist = shot.is_none() && selftest.is_none();
        let mut settings = if persist { theme::load() } else { Settings::default() };
        match arg_value("--theme").as_deref() {
            Some("light") => settings.light = true,
            Some("dark") => settings.light = false,
            _ => {}
        }
        if let Some(r) = arg_value("--radius").and_then(|v| v.parse::<u8>().ok()) {
            settings.radius = r;
        }
        if let Some(l) = arg_value("--lang") {
            settings.lang = i18n::Lang::from_code(&l);
        }
        if let Some(c) = arg_value("--cursor") {
            settings.cursor = match c.as_str() {
                "bar" => CursorStyle::Bar,
                "underline" => CursorStyle::Underline,
                _ => CursorStyle::Block,
            };
        }
        settings.clamp();
        i18n::set_lang(settings.lang);
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let selftest_opens_notes = selftest.as_deref().is_some_and(|m| m != "open" && m != "focus" && m != "split" && m != "leave" && m != "sideout" && m != "sidewin");
        let panel = arg_value("--panel");
        let is = |n: &str| panel.as_deref() == Some(n);
        let mut a = App {
            spaces: vec![],
            active: 0,
            next_id: 1,
            notices: vec![],
            show_notices: is("notices"),
            win_prev: [None; 4],
            win_drag: None,
            dock_spot: None,
            prev_down: false,
            selftest,
            sidebar_pages: vec![],
            win_opened: [None; 4],
            last_notice: Default::default(),
            sep: [is("help") || is("sephelp"), is("cmds"), is("notes") || is("sepnotes") || selftest_opens_notes, is("settings")],
            icon: std::sync::Arc::new(egui::IconData { rgba: icon_rgba(64), width: 64, height: 64 }),
            cmd_search: String::new(),
            notes: NotesState::load(persist),
            pending_insert: None,
            quit: if is("quit") { Some(vec!["Home · terminal 1: claude.exe".into(), "Server · terminal 2: node.exe, npm.cmd".into()]) } else { None },
            confirmed_quit: false,
            closing: if is("closing") { Some(Default::default()) } else { None },
            renaming: None,
            rename_fresh: false,
            shell: if arg_value("--shell").as_deref() == Some("powershell") { Shell::PowerShell } else { Shell::Cmd },
            saved: settings.clone(),
            settings,
            fontui: SettingsUi::new(),
            applied: None,
            applied_zoom: 0.0,
            persist,
            frames: 0,
            shot,
            autorun: arg_value("--run"),
            started: Instant::now(),
        };
        a.add_workspace(t("Home"));
        match arg_value("--notes-demo").as_deref() {
            Some("list") => {
                a.notes.add("Groceries");
                a.notes.add("Call the dentist");
                a.notes.add("Ideas for the weekend");
                a.notes.notes[0].text = "Hiking near the lake
Book a table for Saturday
Fix the bike".to_string();
                a.notes.add("Birthday present");
                // only one note open: the others are folded to their title
                let keep = a.notes.notes[1].id;
                a.notes.open.retain(|id| *id == keep);
            }
            Some("creating") => {
                a.notes.add("Groceries");
                a.notes.creating = Some("Phone calls".to_string());
            }
            _ => {}
        }
        if matches!(a.selftest.as_deref(), Some("sideout") | Some("sidewin")) {
            a.dock_sidebar(Page::Notes);
        }
        if let Some(mode) = a.selftest.clone() {
            if mode == "split" || mode == "leave" {
                selftest::start_split(mode == "leave");
            } else if mode == "focus" {
                selftest::start_focus();
            } else {
                selftest::start(mode);
            }
        }
        if let Some(n) = arg_value("--panes").and_then(|v| v.parse::<usize>().ok()) {
            for _ in 1..n.min(6) {
                a.split();
            }
        }
        if arg_value("--dock").is_some() || a.selftest.as_deref() == Some("open") {
            a.dock_page(Page::Notes, None);
            a.dock_page(Page::Commands, Some(DropSpot { target: Target::Root, zone: Zone::Right, preview: Rect::ZERO }));
        }
        if arg_value("--extra-spaces").is_some() {
            a.add_workspace("Server");
            a.add_workspace("Web project");
            a.spaces[1].attention = true;
            a.active = 0;
            a.notify("Server", "Went quiet after working — it may need you", true);
            a.notify("Web project", "Finished", false);
        }
        a
    }

    /// "Workspace N" with the lowest N that no workspace is using.
    pub fn unique_name(&self) -> String {
        (1..).map(|n| format!("{} {n}", t("Workspace"))).find(|c| !self.spaces.iter().any(|w| &w.name == c)).unwrap()
    }

    fn new_pane(&mut self, cwd: PathBuf) -> Pane {
        let id = self.next_id;
        self.next_id += 1;
        Pane::new(id, self.shell, cwd)
    }

    pub fn add_workspace(&mut self, name: &str) {
        let p = self.new_pane(home());
        self.spaces.push(Workspace::new(name.to_string(), p));
        self.active = self.spaces.len() - 1;
    }

    pub fn split(&mut self) {
        if self.spaces[self.active].panes.len() >= 6 {
            return;
        }
        let w = &self.spaces[self.active];
        let cwd = w.panes[w.focus.min(w.panes.len() - 1)].cwd.clone();
        let p = self.new_pane(cwd);
        self.spaces[self.active].add_pane(p);
    }

    pub fn close_pane(&mut self) {
        let f = self.spaces[self.active].focus;
        if self.spaces[self.active].panes.len() > 1 {
            self.spaces[self.active].remove_pane(f);
        } else if self.spaces.len() > 1 {
            let i = self.active;
            self.close_space(i);
        }
    }

    pub fn close_space(&mut self, i: usize) {
        if self.spaces.len() > 1 {
            self.spaces.remove(i);
            self.active = self.active.min(self.spaces.len() - 1);
        }
    }

    pub fn notify(&mut self, ws: &str, text: &'static str, good: bool) {
        // One thing often raises several signals at once (a bell repeated, a bell then silence,
        // several terminals of the same workspace): tell the user about it only once.
        let now = Instant::now();
        let kind = if text == "Finished" { "done" } else { "attention" };
        let key = format!("{ws}|{kind}");
        let quiet_for = if kind == "done" { Duration::from_secs(3) } else { Duration::from_secs(10) };
        if self.last_notice.get(&key).is_some_and(|t| now.duration_since(*t) < quiet_for) {
            return;
        }
        self.last_notice.insert(key, now);
        self.notices.insert(0, Notice { ws: ws.to_string(), text, good, at: clock() });
        self.notices.truncate(50);
    }

    /// Is the page open, either as a window, in the left bar or docked in the current workspace?
    pub fn page_active(&self, page: Page) -> bool {
        self.sep[page.index()] || self.sidebar_pages.contains(&page) || self.spaces[self.active].tile_of(page).is_some()
    }

    /// The sidebar buttons: open the page as a window, or close it wherever it is.
    pub fn toggle_page(&mut self, page: Page) {
        let a = self.active;
        if let Some(id) = self.spaces[a].tile_of(page) {
            self.spaces[a].close_tile(id);
        } else if self.sidebar_pages.contains(&page) {
            self.sidebar_pages.retain(|p| *p != page);
        } else if self.sep[page.index()] {
            self.sep[page.index()] = false;
        } else {
            self.sep[page.index()] = true;
        }
    }

    pub fn dock_page(&mut self, page: Page, spot: Option<DropSpot>) {
        if !page.dockable() {
            return;
        }
        self.sep[page.index()] = false;
        self.sidebar_pages.retain(|p| *p != page);
        let a = self.active;
        if self.spaces[a].tile_of(page).is_some() {
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.spaces[a].dock(id, page, spot);
    }

    /// Keeps a page in the left bar, under the workspaces.
    pub fn dock_sidebar(&mut self, page: Page) {
        if !page.dockable() {
            return;
        }
        self.sep[page.index()] = false;
        let a = self.active;
        if let Some(id) = self.spaces[a].tile_of(page) {
            self.spaces[a].close_tile(id);
        }
        if !self.sidebar_pages.contains(&page) {
            self.sidebar_pages.push(page);
        }
    }

    /// Push the chosen look into egui (colours, fonts, zoom) whenever it changed.
    fn apply_settings(&mut self, ctx: &egui::Context) {
        theme::set_pal(self.settings.pal());
        i18n::set_lang(self.settings.lang);
        // The zoom only changes once the mouse is released: rescaling the window while a
        // slider is being dragged would move the slider away from under the pointer.
        let dragging = ctx.input(|i| i.pointer.any_down());
        if self.applied_zoom != self.settings.ui_scale && !dragging {
            ctx.set_zoom_factor(self.settings.ui_scale);
            self.applied_zoom = self.settings.ui_scale;
        }
        if self.applied.as_ref() == Some(&self.settings) {
            return;
        }
        if self.applied.as_ref().is_none_or(|a| a.lang != self.settings.lang) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{NAME} • {}", tagline())));
        }
        if self.applied.as_ref().is_none_or(|a| a.mono_path != self.settings.mono_path) {
            load_fonts(ctx, &self.settings.mono_path);
        }
        setup_style(ctx, &self.settings);
        self.applied = Some(self.settings.clone());
    }

    /// Programs still running in any terminal, one line per terminal.
    fn busy_tasks(&self) -> Vec<String> {
        let mut out = vec![];
        for w in &self.spaces {
            for (i, p) in w.panes.iter().enumerate() {
                if let Some(tm) = &p.term {
                    let progs = tm.busy_programs();
                    if !progs.is_empty() {
                        out.push(format!("{} · {} {}: {}", w.name, t("terminal"), i + 1, progs.join(", ")));
                    }
                }
            }
        }
        out
    }

    fn poll_all(&mut self) {
        let active = self.active;
        let mut events: Vec<(usize, &'static str, bool)> = vec![];
        let now = Instant::now();
        for (i, w) in self.spaces.iter_mut().enumerate() {
            let focus = w.focus;
            let mut attention = false;
            for (pi, p) in w.panes.iter_mut().enumerate() {
                let Some(tm) = &p.term else { continue };
                let a = tm.activity.load(Ordering::SeqCst);
                if a != p.seen_activity {
                    p.seen_activity = a;
                    p.last_out = Some(now);
                }
                // Only the workspaces that are not on screen need notices: everything in the one you are
                // looking at (splitting it, resizing it…) is already in front of you.
                let not_viewed = i != active;
                // worked for a while, then went quiet: it may be waiting for the user
                let recent = p.last_out.is_some_and(|x| now.duration_since(x) < Duration::from_millis(1500));
                if recent {
                    if p.busy_since.is_none() {
                        p.busy_since = p.last_out;
                    }
                } else if let (Some(bs), Some(lo)) = (p.busy_since, p.last_out) {
                    if now.duration_since(lo) > Duration::from_secs(3) {
                        p.busy_since = None;
                        if lo.duration_since(bs) >= Duration::from_secs(4) && not_viewed {
                            events.push((i, "Went quiet after working — it may need you", true));
                            attention = true;
                        }
                    }
                }
                let b = tm.bell.load(Ordering::SeqCst);
                if b != p.seen_bell {
                    p.seen_bell = b;
                    if not_viewed || pi != focus {
                        events.push((i, "Called for your attention", true));
                        attention = true;
                    }
                }
                if !tm.alive() && !p.exit_notified {
                    p.exit_notified = true;
                    if not_viewed {
                        events.push((i, "Finished", false));
                        attention = true;
                    }
                }
            }
            if attention && i != active {
                w.attention = true;
            }
        }
        for (i, text, good) in events {
            let name = self.spaces[i].name.clone();
            self.notify(&name, text, good);
        }
    }
}

fn setup_style(ctx: &egui::Context, st: &Settings) {
    let p = st.pal();
    let mut v = if st.light { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = p.bg;
    v.window_fill = p.sidebar;
    v.window_stroke = Stroke::new(1.0, p.line);
    v.extreme_bg_color = p.bg;
    v.faint_bg_color = p.hover;
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = p.selection;
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.hyperlink_color = p.accent;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    v.widgets.noninteractive.bg_fill = p.sidebar;
    let r = CornerRadius::same(st.radius);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
        w.bg_fill = p.line;
        w.weak_bg_fill = p.hover;
        w.bg_stroke = Stroke::new(1.0, p.line);
        w.corner_radius = r;
    }
    v.widgets.noninteractive.corner_radius = r;
    v.window_corner_radius = CornerRadius::same(st.radius.saturating_add(4));
    v.menu_corner_radius = r;
    v.widgets.hovered.weak_bg_fill = p.line;
    v.widgets.hovered.bg_fill = p.accent.gamma_multiply(0.6);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.active.weak_bg_fill = p.line;
    v.widgets.active.bg_fill = p.accent;
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(8.0, 6.0);
        s.spacing.button_padding = Vec2::new(10.0, 5.0);
        s.spacing.slider_width = 150.0;
    });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.frames += 1;
        self.apply_settings(&ctx);
        let st = self.settings.clone();
        self.poll_all();
        self.notes.autosave();
        ctx.request_repaint_after(Duration::from_millis(500));

        // screenshot mode
        if let Some(path) = self.shot.clone() {
            ctx.request_repaint();
            if self.frames >= 120 && self.started.elapsed() > Duration::from_millis(2500) && self.frames % 4 == 0 {
                let pth = path.clone();
                let cb = egui::ScreenshotCallback::new(move |img| {
                    if let Some(dir) = std::path::Path::new(&pth).parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let _ = image::save_buffer(&pth, img.as_raw(), img.width() as u32, img.height() as u32, image::ColorType::Rgba8);
                    std::process::exit(0);
                });
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(cb));
            }
            if self.started.elapsed() > Duration::from_secs(60) {
                std::process::exit(0);
            }
        }

        // a command typed on start-up for tests (`--run`)
        if self.frames > 45 || self.started.elapsed() > Duration::from_millis(2000) {
            if let Some(c) = self.autorun.take() {
                self.pending_insert = Some(format!("{c}\r"));
            }
        }

        // closing the window while programs still work
        if ctx.input(|i| i.viewport().close_requested()) && !self.confirmed_quit && self.shot.is_none() && self.quit.is_none() {
            let tasks = self.busy_tasks();
            if !tasks.is_empty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.quit = Some(tasks);
            }
        }

        // shortcuts (Ctrl+Shift so they never clash with the shell)
        let (new_ws, split, close, next_ws, prev_ws, dir) = ctx.input(|i| {
            let cs = i.modifiers.ctrl && i.modifiers.shift;
            let dir = if !cs {
                None
            } else if i.key_pressed(egui::Key::ArrowLeft) {
                Some(Dir::Left)
            } else if i.key_pressed(egui::Key::ArrowRight) {
                Some(Dir::Right)
            } else if i.key_pressed(egui::Key::ArrowUp) {
                Some(Dir::Up)
            } else if i.key_pressed(egui::Key::ArrowDown) {
                Some(Dir::Down)
            } else {
                None
            };
            (
                cs && i.key_pressed(egui::Key::N),
                cs && i.key_pressed(egui::Key::D),
                cs && i.key_pressed(egui::Key::W),
                i.modifiers.ctrl && !i.modifiers.shift && i.key_pressed(egui::Key::Tab),
                cs && i.key_pressed(egui::Key::Tab),
                dir,
            )
        });
        if new_ws {
            let n = self.unique_name();
            self.add_workspace(&n);
        }
        if split {
            self.split();
        }
        if close {
            self.close_pane();
        }
        let n_sp = self.spaces.len();
        if next_ws {
            self.active = (self.active + 1) % n_sp;
            self.spaces[self.active].attention = false;
        }
        if prev_ws {
            self.active = (self.active + n_sp - 1) % n_sp;
            self.spaces[self.active].attention = false;
        }
        if let Some(d) = dir {
            self.spaces[self.active].go(d);
        }

        self.sidebar_ui(ui, &st);
        self.notices_ui(ui, &st);
        if self.main_ui(ui, &st) {
            self.split();
        }

        // ---------- pages: each one is a window of its own, with its own taskbar button ----------
        let mut dock_req: Option<Page> = None;
        let down = os::left_button_down();
        let shell = {
            let w = &self.spaces[self.active];
            w.panes[w.focus.min(w.panes.len() - 1)].shell
        };
        for page in Page::ALL {
            let i = page.index();
            if !self.sep[i] {
                self.win_opened[i] = None;
                self.win_prev[i] = None;
                continue;
            }
            let opened = *self.win_opened[i].get_or_insert_with(Instant::now);
            let (w, h) = match page {
                Page::Help => (640.0, 760.0),
                Page::Commands => (560.0, 720.0),
                Page::Notes => (480.0, 640.0),
                Page::Settings => (520.0, 720.0),
            };
            let builder = egui::ViewportBuilder::default()
                .with_title(format!("{NAME} — {}", page.title()))
                .with_inner_size([w, h])
                .with_min_inner_size([320.0, 300.0])
                .with_icon(self.icon.clone());
            let mut closed = false;
            let mut outer: Option<Rect> = None;
            let mut insert = None;
            let mut add = false;
            let mut data = PageData { shell, cmd_search: &mut self.cmd_search, notes: &mut self.notes, settings: &mut self.settings, fonts: &mut self.fontui };
            let pal = st.pal();
            // test aid: in screenshot mode also save a picture of this page's own window
            let win_shot = self.shot.as_ref().map(|p| format!("{p}.window{i}.png"));
            let frames = self.frames;
            let is_selftest = self.selftest.is_some();
            ctx.show_viewport_immediate(egui::ViewportId::from_hash_of(("page_viewport", i)), builder, |ui, _class| {
                if ui.input(|inp| inp.viewport().close_requested()) {
                    closed = true;
                }
                outer = ui.input(|inp| inp.viewport().outer_rect);
                if is_selftest && frames % 6 == 0 {
                    // test aid: keep the page window in front so that the mouse really hits its title bar
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                if let (Some(path), true) = (&win_shot, frames == 100) {
                    let path = path.clone();
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                        let _ = image::save_buffer(&path, img.as_raw(), img.width() as u32, img.height() as u32, image::ColorType::Rgba8);
                    })));
                }
                egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.sidebar).inner_margin(egui::Margin::same(14))).show(ui, |ui| {
                    if page.dockable() {
                        add = pages::window_toolbar(ui, &st);
                    }
                    insert = pages::page_body(ui, &st, page, &mut data);
                });
            });
            if closed {
                self.sep[i] = false;
            }
            // the user is dragging this page's window by its title bar: it moves but keeps its size
            if let Some(o) = outer {
                if self.selftest.is_some() { if let Some(prev) = self.win_prev[i] { if (prev.min - o.min).length() > 1.0 { selftest::log(&format!("moved page {i}: down={down} prev_down={} opened_ms={} size_same={}", self.prev_down, self.win_opened[i].map(|t| t.elapsed().as_millis()).unwrap_or(0), (prev.size() - o.size()).length() < 1.0)); } } }
                if let Some(prev) = self.win_prev[i] {
                    // (the button may already be up when the drag ends: the system can pause our
                    // frames while a window is being moved, so the button was down just before)
                    // The window must not be new: one that has just opened is still moving into
                    // place while the button that opened it is still pressed.
                    if page.dockable() && opened.elapsed() > Duration::from_millis(600) && (down || self.prev_down) && (prev.min - o.min).length() > 1.0 && (prev.size() - o.size()).length() < 1.0 {
                        self.win_drag = Some(page);
                    }
                }
                self.win_prev[i] = Some(o);
                if self.selftest.is_some() && page == Page::Notes {
                    let s = ctx.pixels_per_point();
                    selftest::DRAG_TEST.lock().unwrap().child = Some((o.min.x * s, o.min.y * s, o.width() * s, o.height() * s));
                }
            } else {
                self.win_prev[i] = None;
            }
            if add {
                dock_req = Some(page);
            }
            if insert.is_some() {
                self.pending_insert = insert;
            }
        }
        self.settings.clamp();

        // A page's window is being dragged over this window: show where it would land, and
        // place it there as soon as the mouse button is let go. No button to press.
        let mut to_sidebar: Option<Page> = None;
        if let Some(page) = self.win_drag {
            if self.selftest.is_some() { selftest::log(&format!("win_drag {page:?} down={down}")); }
            let local = os::cursor_px().zip(ctx.input(|i| i.viewport().inner_rect)).map(|(c, inner)| os::to_window_point(c, ctx.pixels_per_point(), inner.min));
            let screen = ctx.content_rect();
            let over_sidebar = local.is_some_and(|l| l.x >= 0.0 && l.x < st.sidebar_w && l.y >= 0.0 && l.y < screen.height());
            let spot = local.and_then(|l| {
                let w = &self.spaces[self.active];
                drop_target(&w.rects, w.area, l, None, false)
            });
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("dock_preview")));
            if !down {
                if over_sidebar {
                    to_sidebar = Some(page);
                } else if let Some(d) = spot {
                    dock_req = Some(page);
                    self.dock_spot = Some(d);
                }
                self.win_drag = None;
            } else if over_sidebar {
                panels::paint_sidebar_preview(&painter, &st, st.sidebar_w, screen.height());
            } else if let Some(d) = spot {
                panels::paint_drop_preview(&painter, &st, &d);
            }
        }
        if self.selftest.is_some() {
            if let Some(inner) = ctx.input(|i| i.viewport().inner_rect) {
                let s = ctx.pixels_per_point();
                let w = &self.spaces[self.active];
                let a = w.area;
                let mut t = selftest::DRAG_TEST.lock().unwrap();
                t.target = if self.selftest.as_deref() == Some("sidebar") {
                    Some(((inner.min.x + 60.0) * s, (inner.min.y + 420.0) * s))
                } else if self.selftest.as_deref() == Some("sidewin") {
                    // outside the main window, to the left of it
                    Some(((inner.min.x - 70.0) * s, (inner.min.y + 400.0) * s))
                } else {
                    Some(((inner.min.x + a.max.x - 30.0) * s, (inner.min.y + a.center().y) * s))
                };
                t.sep_notes = self.sep[Page::Notes.index()];
                t.tile_notes = w.tile_of(Page::Notes).is_some();
                t.side_notes = self.sidebar_pages.contains(&Page::Notes);
                // the "own window" button of the docked Notes tile
                t.button = w.tile_of(Page::Notes).and_then(|id| w.rects.iter().find(|(i, _)| *i == id)).map(|(_, r)| {
                    let r = r.shrink(5.0);
                    ((inner.min.x + r.max.x - 46.0) * s, (inner.min.y + r.min.y + 17.0) * s)
                });
            }
        }
        self.prev_down = down;
        if let Some(page) = to_sidebar {
            self.dock_sidebar(page);
        }
        if let Some(page) = dock_req {
            let spot = self.dock_spot.take();
            self.dock_page(page, spot);
        }
        if let Some(mode) = self.selftest.clone() {
            let ok = match mode.as_str() {
                "sidebar" => self.sidebar_pages.contains(&Page::Notes),
                "workspace" => self.spaces[self.active].tile_of(Page::Notes).is_some(),
                "sideout" => self.spaces[self.active].tile_of(Page::Notes).is_some() && !self.sidebar_pages.contains(&Page::Notes),
                "sidewin" => self.sep[Page::Notes.index()] && !self.sidebar_pages.contains(&Page::Notes) && self.spaces[self.active].tile_of(Page::Notes).is_none(),
                _ => false,
            };
            if ok {
                selftest::write_result("docked=true");
                self.shot = Some("shots/selftest.png".to_string());
            }
        }

        // the question when closing with programs still working
        if let Some(tasks) = self.quit.clone() {
            match windows::quit_dialog(&ctx, &st, &tasks) {
                QuitChoice::KillAll => {
                    self.confirmed_quit = true;
                    self.quit = None;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                QuitChoice::CloseWhenDone => {
                    self.quit = None;
                    // A helper thread keeps watching even while the window is minimized,
                    // and closes the whole application once everything has finished.
                    let pids: Vec<u32> = self.spaces.iter().flat_map(|w| w.panes.iter()).filter_map(|p| p.term.as_ref().and_then(|x| x.pid())).collect();
                    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                    let flag = cancel.clone();
                    std::thread::spawn(move || {
                        if term::wait_until_idle(&pids, &flag, Duration::from_millis(1500), 3) {
                            std::process::exit(0);
                        }
                    });
                    self.closing = Some(cancel);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
                QuitChoice::Cancel => self.quit = None,
                QuitChoice::Waiting => {}
            }
        }

        // a reminder (and a way out) while the app is waiting to close itself
        if let Some(flag) = self.closing.clone() {
            let p = st.pal();
            let mut cancel = false;
            egui::Area::new(egui::Id::new("closing_banner")).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -18.0)).show(&ctx, |ui| {
                egui::Frame::new()
                    .fill(p.sidebar)
                    .stroke(Stroke::new(1.0, p.accent))
                    .corner_radius(CornerRadius::same(st.radius.saturating_add(4)))
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(t("Closing by itself when the programs finish…")).size(14.0));
                            if widgets::pill(ui, &st, t("Cancel"), false, false).clicked() {
                                cancel = true;
                            }
                        });
                    });
            });
            if cancel {
                flag.store(true, Ordering::SeqCst);
                self.closing = None;
            }
        }

        // The active terminal owns the keyboard. Some other terminal may still hold it after
        // moving with Ctrl+Shift+arrows or after splitting, so hand it over — unless a text box
        // (rename, notes, search…) is being used, or the mouse is down.
        let busy = self.quit.is_some() || ctx.input(|i| i.pointer.any_down());
        let other_widget_has_focus = ctx.text_edit_focused();
        if !busy && !other_widget_has_focus {
            let w = &self.spaces[self.active];
            let id = egui::Id::new(("term", w.panes[w.focus.min(w.panes.len() - 1)].id));
            if !ctx.memory(|m| m.has_focus(id)) {
                ctx.memory_mut(|m| m.request_focus(id));
            }
        }

        if self.selftest.is_some() {
            ctx.input(|i| {
                if i.pointer.any_down() {
                    selftest::log(&format!("pointer down at {:?}", i.pointer.hover_pos()));
                }
                for e in &i.events {
                    if let egui::Event::Key { key, pressed: true, modifiers, .. } = e {
                        selftest::log(&format!("key {key:?} ctrl={} shift={}", modifiers.ctrl, modifiers.shift));
                    }
                }
            });
            let w = &self.spaces[self.active];
            let id = egui::Id::new(("term", w.panes[w.focus.min(w.panes.len() - 1)].id));
            let mut t = selftest::DRAG_TEST.lock().unwrap();
            t.focus_idx = w.focus;
            t.pane_count = w.panes.len();
            t.notice_count = self.notices.len();
            t.term_focus = ctx.memory(|m| m.has_focus(id));
            if self.frames == 5 {
                // test aid: stay in front of every other window, so that the mouse really hits this one
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
            }
            if self.frames % 10 == 0 && self.selftest.as_deref() != Some("workspace") && self.selftest.as_deref() != Some("sidebar") {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }

        // remember the look between runs (once the mouse is released)
        if self.persist && self.settings != self.saved && !ctx.input(|i| i.pointer.any_down()) {
            theme::save(&self.settings);
            self.saved = self.settings.clone();
        }
    }

    fn on_exit(&mut self) {
        self.notes.save();
    }
}

fn main() -> eframe::Result {
    // `multicmd --uninstall` removes the program (done by the program itself, no scripts needed)
    if std::env::args().any(|a| a == "--uninstall") {
        let has = |f: &str| std::env::args().any(|a| a == f);
        std::process::exit(uninstall::run(has("--remove-data"), has("--yes"), has("--quiet")));
    }
    // maintenance aid: `multicmd --write-icon assets/icon.ico` makes the program's icon file
    if let Some(path) = arg_value("--write-icon") {
        write_icon(&path);
        return Ok(());
    }
    // test aid: keep the app files (settings, notes, languages) in another folder
    if let Some(dir) = arg_value("--data-dir") {
        // SAFETY: nothing else is running yet, this is the first thing the program does.
        unsafe { std::env::set_var("APPDATA", dir) };
    }
    let args: Vec<String> = std::env::args().collect();
    let shot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1).cloned());
    let mut vp = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 780.0])
        .with_min_inner_size([760.0, 480.0])
        .with_icon(egui::IconData { rgba: icon_rgba(64), width: 64, height: 64 })
        .with_title(format!("{NAME} • {}", tagline()));
    if shot.is_some() {
        vp = vp.with_active(false);
        #[cfg(windows)]
        {
            vp = vp.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let opts = eframe::NativeOptions { viewport: vp, ..Default::default() };
    eframe::run_native(NAME, opts, Box::new(move |cc| Ok(Box::new(App::new(cc, shot.clone())))))
}


/// Writes the icon as a Windows .ico file with several sizes.
fn write_icon(path: &str) {
    use image::codecs::ico::{IcoEncoder, IcoFrame};
    let frames: Vec<IcoFrame> = [16u32, 24, 32, 48, 64, 128, 256]
        .iter()
        .map(|&n| IcoFrame::as_png(&icon_rgba(n as usize), n, n, image::ExtendedColorType::Rgba8).expect("icon frame"))
        .collect();
    let file = std::fs::File::create(path).expect("create the icon file");
    IcoEncoder::new(file).encode_images(&frames).expect("write the icon");
}
