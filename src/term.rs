//! A real terminal session: a pseudo-console (ConPTY on Windows) plus a screen parser.

use eframe::egui::{self, Color32, FontId, Key, Modifiers, Pos2, Rect, Stroke, Vec2};
use crate::theme::{CursorStyle, Palette};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
pub enum Shell {
    Cmd,
    PowerShell,
}

impl Shell {
    pub fn label(self) -> &'static str {
        match self {
            Shell::Cmd => "cmd",
            Shell::PowerShell => "PowerShell",
        }
    }
    pub fn toggle(self) -> Shell {
        match self {
            Shell::Cmd => Shell::PowerShell,
            Shell::PowerShell => Shell::Cmd,
        }
    }
}

pub struct Hooks {
    bell: Arc<AtomicU32>,
    title: Arc<Mutex<String>>,
}

impl vt100::Callbacks for Hooks {
    fn audible_bell(&mut self, _: &mut vt100::Screen) {
        self.bell.fetch_add(1, Ordering::SeqCst);
    }
    fn visual_bell(&mut self, _: &mut vt100::Screen) {
        self.bell.fetch_add(1, Ordering::SeqCst);
    }
    fn set_window_title(&mut self, _: &mut vt100::Screen, t: &[u8]) {
        *self.title.lock().unwrap() = String::from_utf8_lossy(t).to_string();
    }
}

type Writer = Arc<Mutex<Box<dyn Write + Send>>>;

pub struct Term {
    master: Box<dyn MasterPty + Send>,
    writer: Writer,
    child: Arc<Mutex<Box<dyn Child + Send + Sync>>>,
    pub parser: Arc<Mutex<vt100::Parser<Hooks>>>,
    alive: Arc<AtomicBool>,
    pub bell: Arc<AtomicU32>,
    pub activity: Arc<AtomicU32>,
    title: Arc<Mutex<String>>,
    pub rows: u16,
    pub cols: u16,
    pid: Option<u32>,
}

/// Programs still running inside the shell with process number `pid` (for example `claude.exe`).
pub fn running_programs(pid: u32) -> Vec<String> {
    use sysinfo::{ProcessesToUpdate, System};
    let Ok(mut sys) = System::new() else { return vec![] };
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let mut family = vec![pid];
    let mut names = vec![];
    let mut grew = true;
    while grew {
        grew = false;
        for (p, proc_) in sys.processes() {
            let id = p.as_u32();
            if family.contains(&id) {
                continue;
            }
            if let Some(parent) = proc_.parent() {
                if family.contains(&parent.as_u32()) {
                    family.push(id);
                    grew = true;
                    let n = proc_.name().to_string_lossy().to_string();
                    let l = n.to_lowercase();
                    if l != "conhost.exe" && l != "openconsole.exe" {
                        names.push(n);
                    }
                }
            }
        }
    }
    names.sort();
    names.dedup();
    names
}

/// Waits until none of the shells with these process numbers has a program running for
/// `quiet_checks` checks in a row. Returns false if `cancel` is set first.
pub fn wait_until_idle(pids: &[u32], cancel: &AtomicBool, interval: Duration, quiet_checks: u32) -> bool {
    let mut quiet = 0;
    loop {
        std::thread::sleep(interval);
        if cancel.load(Ordering::SeqCst) {
            return false;
        }
        if pids.iter().any(|p| !running_programs(*p).is_empty()) {
            quiet = 0;
        } else {
            quiet += 1;
            if quiet >= quiet_checks {
                return true;
            }
        }
    }
}

fn nz(v: u16) -> NonZeroU16 {
    NonZeroU16::new(v.max(1)).unwrap()
}

impl Term {
    pub fn spawn(shell: Shell, cwd: &Path, rows: u16, cols: u16, ctx: &egui::Context) -> Result<Term, String> {
        let pty = native_pty_system();
        let pair = pty
            .openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
            .map_err(|e| e.to_string())?;
        #[cfg(windows)]
        let mut cmd = match shell {
            Shell::Cmd => CommandBuilder::new("cmd.exe"),
            Shell::PowerShell => {
                let mut c = CommandBuilder::new("powershell.exe");
                c.arg("-NoLogo");
                c
            }
        };
        #[cfg(not(windows))]
        let mut cmd = {
            let _ = shell;
            CommandBuilder::new(std::env::var("SHELL").unwrap_or_else(|_| "sh".into()))
        };
        cmd.cwd(cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        let child = Arc::new(Mutex::new(pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?));
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer: Writer = Arc::new(Mutex::new(pair.master.take_writer().map_err(|e| e.to_string())?));

        let bell = Arc::new(AtomicU32::new(0));
        let title = Arc::new(Mutex::new(String::new()));
        let parser = Arc::new(Mutex::new(vt100::Parser::new_with_callbacks(
            nz(rows),
            nz(cols),
            5000,
            Hooks { bell: bell.clone(), title: title.clone() },
        )));
        let alive = Arc::new(AtomicBool::new(true));
        let activity = Arc::new(AtomicU32::new(0));

        {
            let (parser, alive, activity, writer, ctx) = (parser.clone(), alive.clone(), activity.clone(), writer.clone(), ctx.clone());
            std::thread::spawn(move || {
                let mut buf = [0u8; 16384];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            let chunk = &buf[..n];
                            let mut p = parser.lock().unwrap();
                            p.process(chunk);
                            // Answer the terminal queries that the Windows console and many programs send.
                            if contains(chunk, b"\x1b[6n") {
                                let (r, c) = p.screen().cursor_position();
                                let _ = send(&writer, format!("\x1b[{};{}R", r + 1, c + 1).as_bytes());
                            }
                            if contains(chunk, b"\x1b[c") || contains(chunk, b"\x1b[0c") {
                                let _ = send(&writer, b"\x1b[?62;c");
                            }
                            drop(p);
                            activity.fetch_add(1, Ordering::SeqCst);
                            ctx.request_repaint();
                        }
                    }
                }
                alive.store(false, Ordering::SeqCst);
                ctx.request_repaint();
            });
        }

        // The pseudo-console keeps its pipe open after the shell ends, so watch the process itself.
        {
            let (child, alive, ctx) = (child.clone(), alive.clone(), ctx.clone());
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_millis(150));
                    let done = !matches!(child.lock().unwrap().try_wait(), Ok(None));
                    if done {
                        alive.store(false, Ordering::SeqCst);
                        ctx.request_repaint();
                        break;
                    }
                }
            });
        }

        let pid = child.lock().unwrap().process_id();
        Ok(Term { master: pair.master, writer, child, parser, alive, bell, activity, title, rows, cols, pid })
    }

    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    /// Programs running inside this terminal right now.
    pub fn busy_programs(&self) -> Vec<String> {
        if !self.alive() {
            return vec![];
        }
        self.pid.map(running_programs).unwrap_or_default()
    }

    pub fn alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    pub fn title(&self) -> String {
        self.title.lock().unwrap().clone()
    }

    pub fn send(&self, bytes: &[u8]) {
        let _ = send(&self.writer, bytes);
    }

    pub fn resize(&mut self, rows: u16, cols: u16) {
        let (rows, cols) = (rows.max(2), cols.max(8));
        if rows == self.rows && cols == self.cols {
            return;
        }
        self.rows = rows;
        self.cols = cols;
        let _ = self.master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
        self.parser.lock().unwrap().set_size(nz(rows), nz(cols));
    }
}

impl Drop for Term {
    fn drop(&mut self) {
        let _ = self.child.lock().unwrap().kill();
    }
}

fn send(w: &Writer, bytes: &[u8]) -> std::io::Result<()> {
    let mut w = w.lock().unwrap();
    w.write_all(bytes)?;
    w.flush()
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

// ---------------------------------------------------------------- keyboard

fn csi_mod(m: Modifiers) -> u8 {
    1 + (m.shift as u8) + 2 * (m.alt as u8) + 4 * (m.ctrl as u8)
}

pub fn key_bytes(key: Key, m: Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
    let plain = !m.ctrl && !m.shift && !m.alt;
    let arrow = |c: char| -> Vec<u8> {
        if plain {
            if app_cursor { format!("\x1bO{c}") } else { format!("\x1b[{c}") }.into_bytes()
        } else {
            format!("\x1b[1;{}{c}", csi_mod(m)).into_bytes()
        }
    };
    let tilde = |n: u8| -> Vec<u8> {
        if plain { format!("\x1b[{n}~") } else { format!("\x1b[{n};{}~", csi_mod(m)) }.into_bytes()
    };
    Some(match key {
        Key::Enter => {
            if m.shift || m.alt { b"\x1b\r".to_vec() } else { b"\r".to_vec() }
        }
        Key::Backspace => {
            if m.ctrl { vec![0x17] } else { vec![0x7f] }
        }
        Key::Tab => {
            if m.shift { b"\x1b[Z".to_vec() } else { b"\t".to_vec() }
        }
        Key::Escape => vec![0x1b],
        Key::ArrowUp => arrow('A'),
        Key::ArrowDown => arrow('B'),
        Key::ArrowRight => arrow('C'),
        Key::ArrowLeft => arrow('D'),
        Key::Home => arrow('H'),
        Key::End => arrow('F'),
        Key::Delete => tilde(3),
        Key::Insert => tilde(2),
        Key::PageUp => tilde(5),
        Key::PageDown => tilde(6),
        Key::F1 => b"\x1bOP".to_vec(),
        Key::F2 => b"\x1bOQ".to_vec(),
        Key::F3 => b"\x1bOR".to_vec(),
        Key::F4 => b"\x1bOS".to_vec(),
        Key::F5 => tilde(15),
        Key::F6 => tilde(17),
        Key::F7 => tilde(18),
        Key::F8 => tilde(19),
        Key::F9 => tilde(20),
        Key::F10 => tilde(21),
        Key::F11 => tilde(23),
        Key::F12 => tilde(24),
        k => {
            // Ctrl + letter
            if m.ctrl && !m.alt && !m.shift {
                let n = k.name();
                let mut ch = n.chars();
                if let (Some(c), None) = (ch.next(), ch.next()) {
                    if c.is_ascii_alphabetic() {
                        return Some(vec![c.to_ascii_uppercase() as u8 - 64]);
                    }
                }
                match k {
                    Key::OpenBracket => return Some(vec![0x1b]),
                    Key::Backslash => return Some(vec![0x1c]),
                    Key::CloseBracket => return Some(vec![0x1d]),
                    _ => {}
                }
            }
            return None;
        }
    })
}

// ---------------------------------------------------------------- colours

pub struct Theme {
    pub fg: Color32,
    pub bg: Color32,
    pub pal: Palette,
    pub cursor: CursorStyle,
}

fn idx_color(i: u8, pal: &Palette) -> Color32 {
    let i = i as usize;
    if i < 16 {
        pal.ansi[i]
    } else if i < 232 {
        let n = i - 16;
        let f = |v: usize| if v == 0 { 0 } else { (55 + v * 40) as u8 };
        Color32::from_rgb(f(n / 36), f((n / 6) % 6), f(n % 6))
    } else {
        let v = (8 + (i - 232) * 10) as u8;
        Color32::from_rgb(v, v, v)
    }
}

fn conv(c: vt100::Color, default: Color32, pal: &Palette) -> Color32 {
    match c {
        vt100::Color::Default => default,
        vt100::Color::Idx(i) => idx_color(i, pal),
        vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
    }
}

// ---------------------------------------------------------------- drawing

pub fn cell_size(ctx: &egui::Context, font: &FontId, line_h: f32) -> Vec2 {
    let w = ctx.fonts_mut(|f| f.glyph_width(font, 'M'));
    Vec2::new(w, (font.size * line_h).round().max(font.size))
}

pub type Sel = Option<((u16, u16), (u16, u16))>;

fn ordered(s: ((u16, u16), (u16, u16))) -> ((u16, u16), (u16, u16)) {
    if s.0 <= s.1 { s } else { (s.1, s.0) }
}

pub fn selection_text(t: &Term, sel: Sel) -> Option<String> {
    let ((r0, c0), (r1, c1)) = ordered(sel?);
    let p = t.parser.lock().unwrap();
    let s = p.screen().contents_between(r0, c0, r1, c1 + 1);
    let s = s.trim_end().to_string();
    if s.is_empty() { None } else { Some(s) }
}

pub fn pos_to_cell(origin: Pos2, cs: Vec2, p: Pos2, rows: u16, cols: u16) -> (u16, u16) {
    let c = ((p.x - origin.x) / cs.x).floor().clamp(0.0, cols as f32 - 1.0) as u16;
    let r = ((p.y - origin.y) / cs.y).floor().clamp(0.0, rows as f32 - 1.0) as u16;
    (r, c)
}

pub fn draw(ui: &egui::Ui, origin: Pos2, t: &Term, focused: bool, font: &FontId, cs: Vec2, theme: &Theme, sel: Sel) {
    let painter = ui.painter();
    // text sits centred in a slightly taller row; the cursor matches the text, not the row
    let gh = (font.size * 1.22).min(cs.y);
    let off = ((cs.y - gh) / 2.0).floor().max(0.0);
    let p = t.parser.lock().unwrap();
    let screen = p.screen();
    let (rows, cols) = (t.rows, t.cols);
    let sel = sel.map(ordered);
    let in_sel = |r: u16, c: u16| -> bool {
        match sel {
            Some((a, b)) => (r, c) >= a && (r, c) <= b,
            None => false,
        }
    };
    for r in 0..rows {
        let y = origin.y + r as f32 * cs.y;
        let ty = y + off;
        // pass 1: backgrounds
        let mut c = 0;
        while c < cols {
            let Some(cell) = screen.cell(r, c) else { break };
            let (mut fg, mut bg) = (cell.fgcolor(), cell.bgcolor());
            if cell.inverse() {
                std::mem::swap(&mut fg, &mut bg);
                if bg == vt100::Color::Default {
                    // inverse on default: use foreground colour as background
                    bg = vt100::Color::Rgb(theme.fg.r(), theme.fg.g(), theme.fg.b());
                }
            }
            let selected = in_sel(r, c);
            if bg != vt100::Color::Default || selected {
                let col = if selected { theme.pal.selection } else { conv(bg, theme.bg, &theme.pal) };
                let w = if cell.is_wide() { 2.0 } else { 1.0 };
                painter.rect_filled(
                    Rect::from_min_size(Pos2::new(origin.x + c as f32 * cs.x, y), Vec2::new(cs.x * w + 0.5, cs.y)),
                    0.0,
                    col,
                );
            }
            c += 1;
        }
        // pass 2: text, grouped into runs of identical ASCII style
        let mut run = String::new();
        let mut run_start = 0u16;
        let mut run_style: Option<(Color32, bool)> = None;
        let flush = |run: &mut String, start: u16, style: Option<(Color32, bool)>| {
            if let Some((col, underline)) = style {
                if !run.is_empty() {
                    let x = origin.x + start as f32 * cs.x;
                    painter.text(Pos2::new(x, ty), egui::Align2::LEFT_TOP, run.as_str(), font.clone(), col);
                    if underline {
                        let w = run.chars().count() as f32 * cs.x;
                        painter.line_segment([Pos2::new(x, ty + gh - 1.5), Pos2::new(x + w, ty + gh - 1.5)], Stroke::new(1.0, col));
                    }
                }
            }
            run.clear();
        };
        for c in 0..cols {
            let Some(cell) = screen.cell(r, c) else { break };
            if cell.is_wide_continuation() {
                continue;
            }
            let s = cell.contents();
            let (mut fg, mut bg) = (cell.fgcolor(), cell.bgcolor());
            if cell.inverse() {
                std::mem::swap(&mut fg, &mut bg);
                if fg == vt100::Color::Default {
                    fg = vt100::Color::Rgb(theme.bg.r(), theme.bg.g(), theme.bg.b());
                }
            }
            let mut col = conv(fg, theme.fg, &theme.pal);
            if cell.dim() {
                col = col.gamma_multiply(0.6);
            }
            let ascii = s.len() == 1 && (0x20..0x7f).contains(&s.as_bytes()[0]);
            if s.is_empty() || s == " " {
                // a gap breaks a run so that columns never drift
                flush(&mut run, run_start, run_style);
                run_style = None;
                continue;
            }
            if ascii {
                let style = (col, cell.underline());
                if run_style != Some(style) {
                    flush(&mut run, run_start, run_style);
                    run_style = Some(style);
                    run_start = c;
                }
                // pad if a gap sits inside the run (cannot happen: gaps flush) — keep columns aligned
                run.push_str(s);
            } else {
                flush(&mut run, run_start, run_style);
                run_style = None;
                painter.text(Pos2::new(origin.x + c as f32 * cs.x, ty), egui::Align2::LEFT_TOP, s, font.clone(), col);
            }
        }
        flush(&mut run, run_start, run_style);
    }
    // cursor
    if screen.scrollback() == 0 && !screen.hide_cursor() {
        let (cr, cc) = screen.cursor_position();
        let rect = Rect::from_min_size(Pos2::new(origin.x + cc as f32 * cs.x, origin.y + cr as f32 * cs.y + off), Vec2::new(cs.x, gh));
        let cc_ = theme.pal.cursor;
        let solid = Color32::from_rgba_unmultiplied(cc_.r(), cc_.g(), cc_.b(), 120);
        let soft = Color32::from_rgba_unmultiplied(cc_.r(), cc_.g(), cc_.b(), 100);
        // when the terminal is not focused the chosen shape is still shown, just fainter
        let cc_ = if focused { cc_ } else { Color32::from_rgba_unmultiplied(cc_.r(), cc_.g(), cc_.b(), 120) };
        match (theme.cursor, true) {
            (CursorStyle::Block, true) => {
                painter.rect_filled(rect, 1.0, if focused { solid } else { soft });
            }
            (CursorStyle::Bar, true) => {
                painter.rect_filled(Rect::from_min_size(rect.min, Vec2::new(2.0, gh)), 0.0, cc_);
            }
            (CursorStyle::Underline, true) => {
                painter.rect_filled(Rect::from_min_size(Pos2::new(rect.min.x, rect.max.y - 2.5), Vec2::new(cs.x, 2.5)), 0.0, cc_);
            }
            (_, false) => {
                painter.rect_stroke(rect, 1.0, Stroke::new(1.0, soft), egui::StrokeKind::Inside);
            }
        }
    }
}

/// Mouse wheel scrolls the history.
pub fn scroll(t: &Term, lines: i32) {
    let mut p = t.parser.lock().unwrap();
    let s = p.screen_mut();
    if s.alternate_screen() {
        return;
    }
    let cur = s.scrollback() as i32;
    s.set_scrollback((cur + lines).max(0) as usize);
}

pub fn reset_scroll(t: &Term) {
    let mut p = t.parser.lock().unwrap();
    if p.screen().scrollback() != 0 {
        p.screen_mut().set_scrollback(0);
    }
}

pub fn app_cursor(t: &Term) -> bool {
    t.parser.lock().unwrap().screen().application_cursor()
}

pub fn bracketed(t: &Term) -> bool {
    t.parser.lock().unwrap().screen().bracketed_paste()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn screen_text(t: &Term) -> String {
        t.parser.lock().unwrap().screen().contents()
    }

    fn wait_for(t: &Term, needle: &str) -> bool {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            if screen_text(t).contains(needle) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }

    #[test]
    fn keys_map_to_terminal_codes() {
        let none = Modifiers::NONE;
        assert_eq!(key_bytes(Key::Enter, none, false).unwrap(), b"\r");
        assert_eq!(key_bytes(Key::Backspace, none, false).unwrap(), vec![0x7f]);
        assert_eq!(key_bytes(Key::ArrowUp, none, false).unwrap(), b"\x1b[A");
        assert_eq!(key_bytes(Key::ArrowUp, none, true).unwrap(), b"\x1bOA");
        assert_eq!(key_bytes(Key::Tab, Modifiers::SHIFT, false).unwrap(), b"\x1b[Z");
        assert_eq!(key_bytes(Key::Escape, none, false).unwrap(), vec![0x1b]);
        assert_eq!(key_bytes(Key::C, Modifiers::CTRL, false).unwrap(), vec![3]);
        assert_eq!(key_bytes(Key::ArrowRight, Modifiers::CTRL, false).unwrap(), b"\x1b[1;5C");
        assert_eq!(key_bytes(Key::Delete, none, false).unwrap(), b"\x1b[3~");
        // plain letters travel as text, not as key codes
        assert!(key_bytes(Key::A, none, false).is_none());
    }

    #[test]
    fn real_shell_runs_commands_and_resizes() {
        let ctx = egui::Context::default();
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(std::path::PathBuf::from).unwrap();
        for shell in [Shell::Cmd, Shell::PowerShell] {
            if cfg!(not(windows)) && shell == Shell::PowerShell {
                continue;
            }
            let mut t = Term::spawn(shell, &home, 24, 100, &ctx).expect("spawn");
            // wait for the prompt: a cold PowerShell can take many seconds to start, and what is
            // typed before it is ready may be lost
            let marker = if shell == Shell::PowerShell { "PS " } else { ">" };
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(60) && !screen_text(&t).contains(marker) {
                std::thread::sleep(Duration::from_millis(200));
            }
            if screen_text(&t).trim().is_empty() {
                // nothing at all after a minute: this machine cannot run this shell, so there is nothing to test
                assert!(shell == Shell::PowerShell, "cmd never started");
                eprintln!("PowerShell produced no output in 60 s: skipped");
                continue;
            }
            std::thread::sleep(Duration::from_millis(500));
            t.send(b"echo multicmd-teste-123\r");
            assert!(wait_for(&t, "multicmd-teste-123"), "{}: output never appeared:\n{}", shell.label(), screen_text(&t));
            // accents survive
            t.send("echo ação-é\r".as_bytes());
            assert!(wait_for(&t, "ação-é"), "{}: accents lost:\n{}", shell.label(), screen_text(&t));
            t.resize(30, 120);
            assert_eq!((t.rows, t.cols), (30, 120));
            assert!(t.alive());
            t.send(b"exit\r");
            let start = Instant::now();
            while t.alive() && start.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(100));
            }
            assert!(!t.alive(), "{}: shell did not exit", shell.label());
        }
    }

    #[test]
    fn running_programs_are_detected() {
        if cfg!(not(windows)) {
            return;
        }
        let ctx = egui::Context::default();
        let home = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from).unwrap();
        let t = Term::spawn(Shell::Cmd, &home, 24, 100, &ctx).expect("spawn");
        assert!(wait_for(&t, ">"), "cmd never showed its prompt");
        std::thread::sleep(Duration::from_millis(300));
        assert!(t.busy_programs().is_empty(), "idle shell should have nothing running: {:?}", t.busy_programs());
        t.send(b"ping -n 12 127.0.0.1\r");
        let start = Instant::now();
        let mut found = false;
        while start.elapsed() < Duration::from_secs(8) {
            if t.busy_programs().iter().any(|n| n.to_lowercase().contains("ping")) {
                found = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        assert!(found, "ping was not seen as a running program");
    }

    #[test]
    fn waits_for_programs_to_finish_then_allows_closing() {
        if cfg!(not(windows)) {
            return;
        }
        let ctx = egui::Context::default();
        let home = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from).unwrap();
        let t = Term::spawn(Shell::Cmd, &home, 24, 100, &ctx).expect("spawn");
        assert!(wait_for(&t, ">"), "cmd never showed its prompt");
        std::thread::sleep(Duration::from_millis(300));
        t.send(b"ping -n 6 127.0.0.1\r");
        std::thread::sleep(Duration::from_millis(1500));
        let pids = vec![t.pid().unwrap()];
        // cancelling stops the wait
        let cancel = AtomicBool::new(true);
        assert!(!wait_until_idle(&pids, &cancel, Duration::from_millis(100), 2));
        // without cancelling it only returns once ping is gone (about 5 seconds)
        let start = Instant::now();
        let cancel = AtomicBool::new(false);
        assert!(wait_until_idle(&pids, &cancel, Duration::from_millis(400), 3));
        assert!(start.elapsed() > Duration::from_secs(2), "returned while ping was still running");
        assert!(t.busy_programs().is_empty());
    }

    #[test]
    fn selection_text_is_extracted() {
        let ctx = egui::Context::default();
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(std::path::PathBuf::from).unwrap();
        let t = Term::spawn(Shell::Cmd, &home, 24, 100, &ctx).expect("spawn");
        assert!(wait_for(&t, ">"), "cmd never showed its prompt");
        std::thread::sleep(Duration::from_millis(300));
        t.send(b"echo copiar-isto\r");
        // wait until the output line itself (not just the typed command) is on screen
        let start = Instant::now();
        let r = loop {
            let rows: Vec<String> = t.parser.lock().unwrap().screen().rows(0, 100).collect();
            if let Some(i) = rows.iter().position(|l| l.trim() == "copiar-isto") {
                break i as u16;
            }
            assert!(start.elapsed() < Duration::from_secs(15), "output line never appeared");
            std::thread::sleep(Duration::from_millis(100));
        };
        let got = selection_text(&t, Some(((r, 0), (r, 99)))).unwrap();
        assert_eq!(got, "copiar-isto");
    }
}
