# MULTICMD

**All your Windows terminals, together.** A desktop app that gathers several `cmd` and
PowerShell terminals in one window: workspaces in a side bar, terminals you can split and
drag around like snapped windows, notices when something happens in a workspace you are not
looking at, a notepad, a list of useful commands, light and dark themes, and a font picker.
It is made for personal use: it does **not** collect, send or share any data.

> Português: veja [README.pt.md](README.pt.md).

## Install

You need Windows 10 or 11 (64-bit). No administrator rights are needed.

**PowerShell**

```powershell
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; & ([scriptblock]::Create((irm https://github.com/AntonioR403/MULTICMD/releases/latest/download/install.ps1)))
```

**CMD**

```bat
powershell -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; & ([scriptblock]::Create((irm https://github.com/AntonioR403/MULTICMD/releases/latest/download/install.ps1)))"
```

Replace `OWNER/REPO` with the GitHub user and repository where this project is published.

> The first part of each command (`SecurityProtocol … Tls12`) is needed on Windows PowerShell 5.1,
> which otherwise fails with *"The request was aborted: The connection was closed unexpectedly"*
> because GitHub only accepts TLS 1.2 or newer. The release must exist first (see "Publish a
> release" below), otherwise GitHub answers *404 Not Found*.

The installer puts `multicmd.exe` in `%LOCALAPPDATA%\Programs\MULTICMD`, adds that folder to your
`PATH`, creates a Start Menu shortcut and an entry in *Settings → Apps → Installed apps*.
Then open a **new** CMD or PowerShell window and type:

```
multicmd
```

If you got `multicmd.exe` some other way (a zip, or built it yourself), open the app and go to
*Settings → General → Open from CMD and PowerShell → Enable the command*: it does the same
`PATH` step without the installer (and *Disable the command* undoes it).

Install a specific version (or from a zip you already downloaded):

```powershell
.\install.ps1 -Version v0.1.0
.\install.ps1 -Zip .\multicmd-windows-x64.zip
```

## Uninstall

*Settings → Apps → Installed apps → MULTICMD → Uninstall*, or:

```
multicmd --uninstall
```

This works in CMD and in PowerShell and needs **no PowerShell scripts**: the program removes itself
(a window asks for confirmation first). If the `multicmd` command is not available, use
`"%LOCALAPPDATA%\Programs\MULTICMD\multicmd.exe" --uninstall` in CMD, or
`& "$env:LOCALAPPDATA\Programs\MULTICMD\multicmd.exe" --uninstall` in PowerShell.

Your notes, settings and added languages live in `%APPDATA%\MULTICMD` and are kept, unless you
add `--remove-data`. Other options: `--yes` (do not ask) and `--quiet` (no windows, for scripts).

## Build it yourself

You need [Rust](https://rustup.rs) (stable, with the MSVC toolchain).

```powershell
cargo run --release          # build and start
.\package.ps1                # build and pack dist\multicmd-windows-x64.zip
cargo install --git https://github.com/OWNER/REPO    # or install straight from the source
```

## Publish a release (maintainers)

1. Push this folder to a GitHub repository.
2. Create and push a version tag:

   ```powershell
   git tag v0.1.0
   git push origin v0.1.0
   ```

3. The *release* workflow builds the program on Windows and publishes `multicmd-windows-x64.zip`,
   `install.ps1` (with the repository name filled in) and `install.cmd` in the release.
   The commands above then work with `releases/latest/download/…`.

The *ci* workflow builds and tests on every push.

## Good to know

- Everything the app saves (settings, notes, languages you add) is a plain file in
  `%APPDATA%\MULTICMD`. Nothing is sent anywhere; the installer only downloads the release.
- Windows SmartScreen may warn about a program from an unknown publisher the first time you
  start it: choose *More info → Run anyway*. (Signing the program with a certificate removes the warning.)
- Languages: English, Português, Español, Français, Deutsch and Italiano are built in; you can add
  your own from *Settings → General*.
