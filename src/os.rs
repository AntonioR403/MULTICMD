//! A little operating-system help: where the mouse is on the whole screen and whether the left
//! button is down. It lets the main window follow a page window that is being dragged by the
//! user, because the page window belongs to the operating system and egui does not see the mouse
//! while it is outside of its own window.

use eframe::egui::{Pos2, Vec2};

#[cfg(windows)]
mod imp {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetCursorPos(p: *mut Point) -> i32;
        fn GetAsyncKeyState(vk: i32) -> i16;
    }

    /// The mouse position on the screen, in physical pixels.
    pub fn cursor_px() -> Option<(f32, f32)> {
        let mut p = Point { x: 0, y: 0 };
        // SAFETY: GetCursorPos only writes to the struct we give it.
        if unsafe { GetCursorPos(&mut p) } != 0 { Some((p.x as f32, p.y as f32)) } else { None }
    }

    pub fn left_button_down() -> bool {
        // SAFETY: GetAsyncKeyState has no preconditions. The top bit is set while the key is down.
        unsafe { GetAsyncKeyState(0x01) < 0 }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn cursor_px() -> Option<(f32, f32)> {
        None
    }
    pub fn left_button_down() -> bool {
        false
    }
}

pub use imp::{cursor_px, left_button_down};

/// Converts a screen position (physical pixels) into a position inside a window whose top-left
/// corner is at `window_min` (in egui points).
pub fn to_window_point(cursor_px: (f32, f32), pixels_per_point: f32, window_min: Pos2) -> Pos2 {
    let p = Vec2::new(cursor_px.0, cursor_px.1) / pixels_per_point.max(0.1);
    Pos2::new(p.x - window_min.x, p.y - window_min.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_position_becomes_window_position() {
        // a window at (100, 50) points on a 125% screen; the mouse is at pixel (625, 400)
        let p = to_window_point((625.0, 400.0), 1.25, Pos2::new(100.0, 50.0));
        assert!((p.x - 400.0).abs() < 0.01 && (p.y - 270.0).abs() < 0.01, "{p:?}");
    }

    #[test]
    fn the_mouse_can_be_read() {
        // must not crash; on Windows the position always exists
        let c = cursor_px();
        if cfg!(windows) {
            assert!(c.is_some());
        }
        let _ = left_button_down();
    }
}

/// Test helpers: move the real mouse pointer and press the left button.
#[cfg(windows)]
pub mod fake_mouse {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetCursorPos(x: i32, y: i32) -> i32;
        fn mouse_event(flags: u32, dx: i32, dy: i32, data: u32, extra: usize);
        fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
    }
    pub fn move_to(x: f32, y: f32) {
        // SAFETY: plain system calls without pointers.
        unsafe { SetCursorPos(x as i32, y as i32) };
    }
    pub fn key(vk: u8, down: bool) {
        // SAFETY: plain system call without pointers (flag 2 = key up).
        // arrow keys are "extended" keys on a real keyboard
        let extended = if (0x21..=0x28).contains(&vk) { 1 } else { 0 };
        unsafe { keybd_event(vk, 0, extended | if down { 0 } else { 2 }, 0) };
    }
    pub fn left(down: bool) {
        // SAFETY: plain system call without pointers (2 = left down, 4 = left up).
        unsafe { mouse_event(if down { 2 } else { 4 }, 0, 0, 0, 0) };
    }
}

#[cfg(not(windows))]
pub mod fake_mouse {
    pub fn move_to(_x: f32, _y: f32) {}
    pub fn left(_down: bool) {}
    pub fn key(_vk: u8, _down: bool) {}
}
