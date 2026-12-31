//! `multicmd --uninstall`: removes the program, its Start Menu shortcut, its "Installed apps"
//! entry and the `multicmd` command from the PATH. It is done by the program itself, so it does
//! not depend on PowerShell scripts being allowed on this computer.
//!
//!   multicmd --uninstall              asks first, keeps your notes / settings / languages
//!   multicmd --uninstall --remove-data    also deletes those
//!   multicmd --uninstall --yes        does not ask first
//!   multicmd --uninstall --quiet      no windows at all (for scripts); the result is printed

use std::path::{Path, PathBuf};

const KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\MULTICMD";

fn same(a: &str, b: &str) -> bool {
    a.trim().trim_end_matches(['\\', '/']).eq_ignore_ascii_case(b.trim().trim_end_matches(['\\', '/']))
}

pub fn default_install_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("Programs").join("MULTICMD")
}

/// Was this copy of the program put here by the installer? Only then is it removed.
pub fn is_installed_copy(exe_dir: &Path, registered: Option<&str>, default_dir: &Path) -> bool {
    let here = exe_dir.to_string_lossy();
    let named_right = exe_dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("MULTICMD"));
    named_right && (registered.is_some_and(|r| same(r, &here)) || same(&default_dir.to_string_lossy(), &here))
}

/// Deletes a folder a few seconds from now, after this program has closed (a running program
/// cannot delete its own folder).
pub fn schedule_delete(dir: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let line = format!("/d /s /c \"ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"\"", dir.display());
        // DETACHED_PROCESS | CREATE_NO_WINDOW
        let _ = std::process::Command::new("cmd.exe").raw_arg(line).creation_flags(0x0800_0008).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
    }
}

#[cfg(windows)]
mod reg {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegDeleteKeyW, RegGetValueW};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn install_location() -> Option<String> {
        let (sub, val) = (wide(super::KEY), wide("InstallLocation"));
        let mut size: u32 = 0;
        // SAFETY: valid pointers; a null buffer only asks for the size.
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, sub.as_ptr(), val.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) };
        if r != ERROR_SUCCESS {
            return None;
        }
        let mut buf = vec![0u16; size as usize / 2 + 2];
        let mut size2 = (buf.len() * 2) as u32;
        // SAFETY: `buf` is large enough for `size2` bytes.
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, sub.as_ptr(), val.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as *mut _, &mut size2) };
        if r != ERROR_SUCCESS {
            return None;
        }
        let len = (size2 as usize / 2).saturating_sub(1).min(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }

    pub fn delete_entry() -> bool {
        let sub = wide(super::KEY);
        // SAFETY: `sub` is a valid null-terminated string.
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, sub.as_ptr()) == ERROR_SUCCESS }
    }
}

#[cfg(not(windows))]
mod reg {
    pub fn install_location() -> Option<String> {
        None
    }
    pub fn delete_entry() -> bool {
        false
    }
}

fn tell(quiet: bool, text: &str) {
    if quiet {
        println!("{text}");
    } else {
        rfd::MessageDialog::new().set_title("MULTICMD").set_description(text).set_buttons(rfd::MessageButtons::Ok).show();
    }
}

/// Runs the uninstall. Returns the exit code of the program.
pub fn run(remove_data: bool, yes: bool, quiet: bool) -> i32 {
    use crate::i18n::{self, t};
    i18n::load_custom();
    i18n::set_lang(crate::theme::load().lang);

    let Some(exe_dir) = crate::command::exe_dir() else {
        tell(quiet, t("MULTICMD could not be uninstalled completely."));
        return 1;
    };
    if !is_installed_copy(&exe_dir, reg::install_location().as_deref(), &default_install_dir()) {
        tell(quiet, t("This copy of MULTICMD was not set up by the installer, so there is nothing to uninstall. Just delete its folder."));
        return 1;
    }
    if !yes && !quiet {
        let mut text = t("This removes the program, its Start Menu shortcut and the multicmd command. Your notes, settings and added languages are kept.").to_string();
        if remove_data {
            text = t("This removes the program, its Start Menu shortcut and the multicmd command, and also deletes your notes, settings and added languages.").to_string();
        }
        let answer = rfd::MessageDialog::new()
            .set_title(t("Uninstall MULTICMD?"))
            .set_description(&text)
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if answer != rfd::MessageDialogResult::Yes {
            return 2;
        }
    }

    let mut ok = true;
    // the multicmd command
    ok &= crate::command::set_enabled(false).is_ok();
    // Start Menu shortcut
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let lnk = PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs\\MULTICMD.lnk");
        if lnk.exists() {
            ok &= std::fs::remove_file(lnk).is_ok();
        }
    }
    // "Installed apps" entry
    reg::delete_entry();
    // the user's own files
    if remove_data {
        let data = crate::theme::data_dir();
        if data.exists() {
            ok &= std::fs::remove_dir_all(data).is_ok();
        }
    }
    // the program's folder: after this process ends
    schedule_delete(&exe_dir);

    let msg = if ok { t("MULTICMD was uninstalled.") } else { t("MULTICMD could not be uninstalled completely.") };
    tell(quiet, msg);
    if ok { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_copy_made_by_the_installer_is_removed() {
        let default = PathBuf::from("C:\\Users\\me\\AppData\\Local\\Programs\\MULTICMD");
        // the installer's own folder
        assert!(is_installed_copy(&default, None, &default));
        // a folder the registry entry points to
        let other = PathBuf::from("D:\\Tools\\MULTICMD");
        assert!(is_installed_copy(&other, Some("d:\\tools\\multicmd\\"), &default));
        // a copy somewhere else (Downloads, a build folder…) is never touched
        assert!(!is_installed_copy(&PathBuf::from("C:\\Users\\me\\Downloads"), None, &default));
        assert!(!is_installed_copy(&PathBuf::from("C:\\Users\\me\\project\\target\\debug"), Some("D:\\Tools\\MULTICMD"), &default));
        // even if the registry says so, the folder must be called MULTICMD (never delete a general folder)
        assert!(!is_installed_copy(&PathBuf::from("C:\\Users\\me\\Documents"), Some("C:\\Users\\me\\Documents"), &default));
    }

    #[test]
    fn the_folder_is_deleted_after_the_program_ends() {
        if cfg!(not(windows)) {
            return;
        }
        let dir = std::env::temp_dir().join(format!("multicmd-delete-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("inner")).unwrap();
        std::fs::write(dir.join("inner").join("a.txt"), "x").unwrap();
        schedule_delete(&dir);
        let start = std::time::Instant::now();
        while dir.exists() && start.elapsed() < std::time::Duration::from_secs(15) {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        assert!(!dir.exists(), "the folder was not deleted");
    }
}
