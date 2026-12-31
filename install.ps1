<#
  MULTICMD installer for Windows (PowerShell).

  Install (PowerShell):
      irm https://github.com/OWNER/REPO/releases/latest/download/install.ps1 | iex

  What it does, for the current user only (no administrator needed):
    - downloads the latest release from GitHub (or uses a zip you give it with -Zip)
    - copies multicmd.exe to  %LOCALAPPDATA%\Programs\MULTICMD
    - adds that folder to your PATH, so that typing  multicmd  works in CMD and PowerShell
    - adds a Start Menu shortcut and an entry in "Installed apps" (so Windows can uninstall it)
  Nothing is sent anywhere: the only network access is downloading the release from GitHub.

  Options:
      -Version v0.1.0     install a specific release instead of the latest
      -InstallDir <path>  install somewhere else
      -Zip <file>         install from a zip you already have
      -NoPath -NoShortcut -NoRegister   skip those parts
      -SelfTest           check the installer's own PATH helpers and exit
#>
param(
    [string]$Repo = "OWNER/REPO",   # filled in automatically by the release workflow
    [string]$Version = "latest",
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA "Programs\MULTICMD"),
    [string]$Zip = "",
    [switch]$NoPath,
    [switch]$NoShortcut,
    [switch]$NoRegister,
    [switch]$SelfTest
)

$ErrorActionPreference = "Stop"
$AppName = "MULTICMD"
$AssetName = "multicmd-windows-x64.zip"
$UninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppName"

# ---------------------------------------------------------------- PATH helpers (pure, easy to test)

function Add-PathEntry([string]$Path, [string]$Dir) {
    $parts = @($Path -split ";" | Where-Object { $_ -ne "" })
    $dirNorm = $Dir.TrimEnd("\")
    if ($parts | Where-Object { $_.TrimEnd("\") -ieq $dirNorm }) { return ($parts -join ";") }
    return (($parts + $Dir) -join ";")
}

function Remove-PathEntry([string]$Path, [string]$Dir) {
    $dirNorm = $Dir.TrimEnd("\")
    $parts = @($Path -split ";" | Where-Object { $_ -ne "" -and $_.TrimEnd("\") -ine $dirNorm })
    return ($parts -join ";")
}

if ($SelfTest) {
    $a = Add-PathEntry "C:\a;C:\b" "C:\MULTICMD"
    if ($a -ne "C:\a;C:\b;C:\MULTICMD") { throw "Add-PathEntry failed: $a" }
    if ((Add-PathEntry $a "c:\multicmd\") -ne $a) { throw "Add-PathEntry added a duplicate" }
    if ((Add-PathEntry "" "C:\MULTICMD") -ne "C:\MULTICMD") { throw "Add-PathEntry on an empty PATH failed" }
    if ((Remove-PathEntry $a "C:\MULTICMD") -ne "C:\a;C:\b") { throw "Remove-PathEntry failed" }
    if ((Remove-PathEntry "C:\a;;C:\b;" "C:\zzz") -ne "C:\a;C:\b") { throw "Remove-PathEntry changed other entries" }
    Write-Host "installer self-test: ok"
    return
}

# ---------------------------------------------------------------- get the files

if ($PSVersionTable.PSVersion.Major -lt 5) { throw "This installer needs Windows PowerShell 5 or newer." }
Write-Host "Installing $AppName..." -ForegroundColor Cyan

$work = Join-Path ([IO.Path]::GetTempPath()) ("multicmd-install-" + [Guid]::NewGuid().ToString("N").Substring(0, 8))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $zipPath = $Zip
    if (-not $zipPath) {
        if ($Repo -like "OWNER/*") {
            throw "This copy of the installer does not know which GitHub repository to use. Use the install.ps1 attached to a release, or run it with  -Repo your-user/your-repo  (or  -Zip file.zip)."
        }
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $url = if ($Version -eq "latest") { "https://github.com/$Repo/releases/latest/download/$AssetName" } else { "https://github.com/$Repo/releases/download/$Version/$AssetName" }
        $zipPath = Join-Path $work $AssetName
        Write-Host "Downloading $url"
        $oldProgress = $ProgressPreference
        $ProgressPreference = "SilentlyContinue"
        try { Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $zipPath } finally { $ProgressPreference = $oldProgress }
    }
    if (-not (Test-Path $zipPath)) { throw "Zip file not found: $zipPath" }

    $extract = Join-Path $work "files"
    Expand-Archive -Path $zipPath -DestinationPath $extract -Force
    $exeSource = Get-ChildItem -Path $extract -Recurse -Filter "multicmd.exe" | Select-Object -First 1
    if (-not $exeSource) { throw "multicmd.exe was not found inside the zip." }
    $sourceDir = $exeSource.DirectoryName

    # ------------------------------------------------------------ copy into place
    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    $target = Join-Path $InstallDir "multicmd.exe"
    if (Test-Path $target) {
        # a running program cannot be overwritten, but it can be renamed out of the way
        $old = Join-Path $InstallDir "multicmd.old.exe"
        if (Test-Path $old) { Remove-Item $old -Force -ErrorAction SilentlyContinue }
        try { Move-Item $target $old -Force } catch { throw "Could not replace multicmd.exe. Close MULTICMD and try again." }
    }
    Copy-Item -Path (Join-Path $sourceDir "*") -Destination $InstallDir -Recurse -Force
    $verFile = Join-Path $InstallDir "VERSION.txt"
    if ($Version -ne "latest") { Set-Content -Path $verFile -Value $Version }
    Write-Host "Copied to $InstallDir"

    # ------------------------------------------------------------ PATH, so that `multicmd` works in CMD and PowerShell
    if (-not $NoPath) {
        $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
        $newPath = Add-PathEntry $userPath $InstallDir
        if ($newPath -ne $userPath) { [Environment]::SetEnvironmentVariable("Path", $newPath, "User") }
        $env:Path = Add-PathEntry $env:Path $InstallDir
        Write-Host "Added to your PATH (open a new CMD or PowerShell window and type: multicmd)"
    }

    # ------------------------------------------------------------ Start Menu shortcut
    if (-not $NoShortcut) {
        $programs = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
        $shell = New-Object -ComObject WScript.Shell
        $lnk = $shell.CreateShortcut((Join-Path $programs "$AppName.lnk"))
        $lnk.TargetPath = $target
        $lnk.WorkingDirectory = $env:USERPROFILE
        $lnk.Description = "MULTICMD - all your terminals, together"
        $lnk.IconLocation = "$target,0"
        $lnk.Save()
        Write-Host "Start Menu shortcut created"
    }

    # ------------------------------------------------------------ "Installed apps" entry
    if (-not $NoRegister) {
        New-Item -Path $UninstallKey -Force | Out-Null
        $uninstaller = Join-Path $InstallDir "uninstall.ps1"
        Set-ItemProperty -Path $UninstallKey -Name "DisplayName" -Value $AppName
        Set-ItemProperty -Path $UninstallKey -Name "DisplayIcon" -Value $target
        Set-ItemProperty -Path $UninstallKey -Name "InstallLocation" -Value $InstallDir
        Set-ItemProperty -Path $UninstallKey -Name "Publisher" -Value $AppName
        Set-ItemProperty -Path $UninstallKey -Name "NoModify" -Value 1 -Type DWord
        Set-ItemProperty -Path $UninstallKey -Name "NoRepair" -Value 1 -Type DWord
        Set-ItemProperty -Path $UninstallKey -Name "UninstallString" -Value "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$uninstaller`""
    }

    Write-Host ""
    Write-Host "$AppName is installed." -ForegroundColor Green
    Write-Host "Start it from the Start Menu, or type  multicmd  in a new CMD / PowerShell window."
    Write-Host "To uninstall: Settings > Installed apps > $AppName   (or run uninstall.ps1 in $InstallDir)"
}
finally {
    Remove-Item -Path $work -Recurse -Force -ErrorAction SilentlyContinue
}
