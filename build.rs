// Puts the program's icon (and its name) inside multicmd.exe, so that Explorer, the Start Menu,
// shortcuts and the taskbar show it. If the Windows resource compiler is not available the
// program still builds, just without the file icon.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "MULTICMD");
        res.set("FileDescription", "MULTICMD - all your terminals, together");
        res.set("InternalName", "multicmd");
        res.set("OriginalFilename", "multicmd.exe");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not put the icon inside the program: {e}");
        }
    }
}
