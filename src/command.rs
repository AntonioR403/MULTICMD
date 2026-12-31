//! "Type `multicmd` in CMD or PowerShell": adds (or removes) the program's folder in the user's
//! PATH. It only touches the current user's PATH and never needs administrator rights.

use std::path::PathBuf;

/// The folder that holds this program.
pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

fn same_dir(a: &str, b: &str) -> bool {
    a.trim().trim_end_matches(['\\', '/']).eq_ignore_ascii_case(b.trim().trim_end_matches(['\\', '/']))
}

/// Does this PATH text already list the folder?
pub fn contains_dir(path: &str, dir: &str) -> bool {
    path.split(';').any(|p| !p.trim().is_empty() && same_dir(p, dir))
}

/// The PATH text with the folder added (once).
pub fn path_with(path: &str, dir: &str) -> String {
    if contains_dir(path, dir) {
        return path.to_string();
    }
    let mut parts: Vec<&str> = path.split(';').filter(|p| !p.trim().is_empty()).collect();
    parts.push(dir);
    parts.join(";")
}

/// The PATH text without the folder; every other entry is left exactly as it was.
pub fn path_without(path: &str, dir: &str) -> String {
    path.split(';').filter(|p| !p.trim().is_empty() && !same_dir(p, dir)).collect::<Vec<_>>().join(";")
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_EXPAND_SZ, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The user's PATH exactly as stored (variables such as %USERPROFILE% are not expanded).
    pub fn read_user_path() -> Result<String, String> {
        let sub = wide("Environment");
        let val = wide("Path");
        let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
        let mut size: u32 = 0;
        // SAFETY: the pointers are valid for the call; with a null buffer the function only reports the size.
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, sub.as_ptr(), val.as_ptr(), flags, null_mut(), null_mut(), &mut size) };
        if r == ERROR_FILE_NOT_FOUND {
            return Ok(String::new());
        }
        if r != ERROR_SUCCESS {
            return Err(format!("registry error {r}"));
        }
        let mut buf = vec![0u16; size as usize / 2 + 2];
        let mut size2 = (buf.len() * 2) as u32;
        // SAFETY: `buf` is large enough for `size2` bytes.
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, sub.as_ptr(), val.as_ptr(), flags, null_mut(), buf.as_mut_ptr() as *mut c_void, &mut size2) };
        if r != ERROR_SUCCESS {
            return Err(format!("registry error {r}"));
        }
        let len = (size2 as usize / 2).saturating_sub(1).min(buf.len());
        Ok(String::from_utf16_lossy(&buf[..len]))
    }

    pub fn write_user_path(text: &str) -> Result<(), String> {
        let sub = wide("Environment");
        let val = wide("Path");
        let data = wide(text);
        // SAFETY: `data` lives through the call and its byte size is passed along.
        let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, sub.as_ptr(), val.as_ptr(), REG_EXPAND_SZ, data.as_ptr() as *const c_void, (data.len() * 2) as u32) };
        if r != ERROR_SUCCESS {
            return Err(format!("registry error {r}"));
        }
        // tell Windows (Explorer, new terminals) that the environment changed
        let env = wide("Environment");
        let mut result: usize = 0;
        // SAFETY: `env` is a valid null-terminated string that outlives the call.
        unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, env.as_ptr() as isize, SMTO_ABORTIFHUNG, 2000, &mut result) };
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn read_user_path() -> Result<String, String> {
        Err("only on Windows".into())
    }
    pub fn write_user_path(_text: &str) -> Result<(), String> {
        Err("only on Windows".into())
    }
}

/// Can `multicmd` be typed in a new CMD or PowerShell window right now?
pub fn enabled() -> bool {
    match (imp::read_user_path(), exe_dir()) {
        (Ok(p), Some(d)) => contains_dir(&p, &d.to_string_lossy()),
        _ => false,
    }
}

/// Adds (or removes) this program's folder in the user's PATH.
pub fn set_enabled(on: bool) -> Result<(), String> {
    let dir = exe_dir().ok_or_else(|| "unknown folder".to_string())?.to_string_lossy().to_string();
    let current = imp::read_user_path()?;
    let new = if on { path_with(&current, &dir) } else { path_without(&current, &dir) };
    if new != current {
        imp::write_user_path(&new)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adding_and_removing_a_folder() {
        let a = path_with("C:\\a;C:\\b", "C:\\MULTICMD");
        assert_eq!(a, "C:\\a;C:\\b;C:\\MULTICMD");
        assert_eq!(path_with(&a, "c:\\multicmd\\"), a, "no duplicates, case and trailing slash ignored");
        assert_eq!(path_with("", "C:\\MULTICMD"), "C:\\MULTICMD");
        assert_eq!(path_without(&a, "C:\\MULTICMD"), "C:\\a;C:\\b");
        assert_eq!(path_without("C:\\a;;C:\\b;", "C:\\zzz"), "C:\\a;C:\\b", "other entries untouched");
        assert_eq!(path_without("%USERPROFILE%\\bin;C:\\MULTICMD", "C:\\MULTICMD"), "%USERPROFILE%\\bin", "variables stay unexpanded");
        assert!(contains_dir("C:\\a;C:\\MULTICMD\\", "C:\\multicmd"));
        assert!(!contains_dir("C:\\a;C:\\MULTICMD2", "C:\\MULTICMD"));
    }

    #[test]
    fn the_user_path_can_be_read() {
        // reading is harmless; nothing is written by the tests
        if cfg!(windows) {
            let p = imp::read_user_path().expect("the user's PATH can be read");
            // a second read gives the same text
            assert_eq!(p, imp::read_user_path().unwrap());
        }
        assert!(exe_dir().is_some());
    }
}
