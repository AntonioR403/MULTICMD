//! Self-tests that drive the real mouse (`--selftest-drag [workspace|sidebar]`, `--selftest-open`).
//! They are only used while building the app, to check things that need a real drag with the mouse.

use crate::os;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Default)]
pub struct DragTest {
    /// the Notes window on the screen: x, y, width, height in pixels
    pub child: Option<(f32, f32, f32, f32)>,
    /// where to drop it, in screen pixels
    pub target: Option<(f32, f32)>,
    /// the "own window" button of the docked Notes tile, in screen pixels
    pub button: Option<(f32, f32)>,
    pub sep_notes: bool,
    pub tile_notes: bool,
    pub side_notes: bool,
    /// where to grab the Notes page that sits in the left bar, in screen pixels
    pub side_header: Option<(f32, f32)>,
    pub focus_idx: usize,
    pub term_focus: bool,
    pub pane_count: usize,
    pub notice_count: usize,
}

pub static DRAG_TEST: std::sync::Mutex<DragTest> = std::sync::Mutex::new(DragTest {
    child: None,
    target: None,
    button: None,
    sep_notes: false,
    tile_notes: false,
    side_notes: false,
    side_header: None,
    focus_idx: 0,
    term_focus: false,
    pane_count: 0,
    notice_count: 0,
});

pub fn write_result(text: &str) {
    let _ = std::fs::create_dir_all("shots");
    let _ = std::fs::write("shots/selftest.txt", text);
}

fn snapshot() -> DragTest {
    *DRAG_TEST.lock().unwrap()
}

/// Drives the real mouse: either drags the Notes window over the main window, or clicks the
/// "own window" button of a docked page and checks that the page stays a window.
pub fn start(mode: String) {
    std::thread::spawn(move || {
        let start = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(100));
            let d = snapshot();
            let ready = match mode.as_str() {
                "open" => d.button.is_some(),
                "sideout" | "sidewin" => d.side_header.is_some() && d.target.is_some(),
                _ => d.child.is_some() && d.target.is_some(),
            };
            if ready {
                break;
            }
            if start.elapsed() > Duration::from_secs(20) {
                write_result("failed (windows never appeared)");
                std::process::exit(1);
            }
        }
        std::thread::sleep(Duration::from_millis(2500));
        let d = snapshot();
        if mode == "open" {
            let b = d.button.unwrap_or((0.0, 0.0));
            os::fake_mouse::move_to(b.0, b.1);
            std::thread::sleep(Duration::from_millis(300));
            os::fake_mouse::left(true);
            std::thread::sleep(Duration::from_millis(80));
            os::fake_mouse::left(false);
            // leave the app alone for a while: the page must stay a window of its own
            std::thread::sleep(Duration::from_secs(5));
            let after = snapshot();
            if after.sep_notes && !after.tile_notes && !after.side_notes {
                write_result("open=ok (the page stayed a window of its own)");
                std::process::exit(0);
            }
            write_result(&format!("open=failed (window {}, tile {}, sidebar {})", after.sep_notes, after.tile_notes, after.side_notes));
            std::process::exit(1);
        }
        let target = d.target.unwrap();
        let from = if mode == "sideout" || mode == "sidewin" {
            d.side_header.unwrap()
        } else {
            let c = d.child.unwrap();
            (c.0 + c.2 / 2.0, c.1 + 16.0)
        };
        os::fake_mouse::move_to(from.0, from.1);
        std::thread::sleep(Duration::from_millis(300));
        os::fake_mouse::left(true);
        std::thread::sleep(Duration::from_millis(300));
        for k in 1..=40 {
            let f = k as f32 / 40.0;
            os::fake_mouse::move_to(from.0 + (target.0 - from.0) * f, from.1 + (target.1 - from.1) * f);
            std::thread::sleep(Duration::from_millis(25));
        }
        std::thread::sleep(Duration::from_millis(400));
        os::fake_mouse::left(false);
        std::thread::sleep(Duration::from_secs(6));
        write_result("docked=false (the window did not dock)");
        std::process::exit(1);
    });
}

/// Adds a line to `shots/selftest_log.txt` (to see what happened during a test).
pub fn log(line: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all("shots");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("shots/selftest_log.txt") {
        let _ = writeln!(f, "{line}");
    }
}

fn press(keys: &[u8]) {
    for k in keys {
        os::fake_mouse::key(*k, true);
        std::thread::sleep(Duration::from_millis(40));
    }
    for k in keys.iter().rev() {
        os::fake_mouse::key(*k, false);
        std::thread::sleep(Duration::from_millis(40));
    }
}

/// Moves between terminals with the real keyboard and checks that the active terminal really
/// gets the keyboard each time (`--selftest-focus`, started with two terminals).
pub fn start_focus() {
    std::thread::spawn(|| {
        let wait_for = |what: &str, ok: &dyn Fn(DragTest) -> bool| -> bool {
            let t = Instant::now();
            while t.elapsed() < Duration::from_secs(4) {
                if ok(snapshot()) {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            write_result(&format!("focus=failed at: {what} (focus_idx {}, term_focus {}, panes {})", snapshot().focus_idx, snapshot().term_focus, snapshot().pane_count));
            false
        };
        std::thread::sleep(Duration::from_secs(3));
        if !wait_for("start", &|d| d.pane_count == 2 && d.focus_idx == 1 && d.term_focus) {
            std::process::exit(1);
        }
        // Ctrl+Shift+Left: go to terminal 1
        press(&[0x11, 0x10, 0x25]);
        if !wait_for("after Ctrl+Shift+Left", &|d| d.focus_idx == 0 && d.term_focus) {
            std::process::exit(1);
        }
        // Ctrl+Shift+Right: back to terminal 2
        press(&[0x11, 0x10, 0x27]);
        if !wait_for("after Ctrl+Shift+Right", &|d| d.focus_idx == 1 && d.term_focus) {
            std::process::exit(1);
        }
        // Ctrl+Shift+D: split: the new terminal must be the active one
        press(&[0x11, 0x10, 0x44]);
        if !wait_for("after Ctrl+Shift+D (split)", &|d| d.pane_count == 3 && d.focus_idx == 2 && d.term_focus) {
            std::process::exit(1);
        }
        write_result("focus=ok (the active terminal got the keyboard after every move and after splitting)");
        std::process::exit(0);
    });
}

/// Splits the workspace with the real keyboard, then leaves the app alone for a while: splitting
/// must not make the app think that a program "went quiet after working" (`--selftest-split`).
/// With `leave_workspace` it opens a second workspace instead (Ctrl+Shift+N): a program working in
/// a workspace you left SHOULD then produce a notice (`--selftest-leave`).
pub fn start_split(leave_workspace: bool) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(4));
        press(&[0x11, 0x10, if leave_workspace { 0x4E } else { 0x44 }]);
        std::thread::sleep(Duration::from_secs(16));
        let d = snapshot();
        let ok = if leave_workspace { d.notice_count == 1 } else { d.pane_count == 2 && d.notice_count == 0 };
        let name = if leave_workspace { "leave" } else { "split" };
        if ok {
            write_result(&format!("{name}=ok (notices: {})", d.notice_count));
            std::process::exit(0);
        }
        write_result(&format!("{name}=failed (panes {}, notices {})", d.pane_count, d.notice_count));
        std::process::exit(1);
    });
}
