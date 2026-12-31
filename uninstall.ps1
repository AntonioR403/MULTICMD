<#
  MULTICMD uninstaller. It removes the program, its PATH entry, its Start Menu shortcut and
  its "Installed apps" entry. Your notes, settings and added languages (the folder
  %APPDATA%\MULTICMD) are kept unless you use -RemoveData.
#>
param(
    [string]$InstallDir = $PSScriptRoot,
    [switch]$RemoveData
)

$ErrorActionPreference = "Stop"
$AppName = "MULTICMD"
$UninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppName"

function Remove-PathEntry([string]$Path, [string]$Dir) {
    $dirNorm = $Dir.TrimEnd("\")
    $parts = @($Path -split ";" | Where-Object { $_ -ne "" -and $_.TrimEnd("\") -ine $dirNorm })
    return ($parts -join ";")
}

Write-Host "Removing $AppName from $InstallDir ..." -ForegroundColor Cyan

# PATH
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($userPath) {
    $newPath = Remove-PathEntry $userPath $InstallDir
    if ($newPath -ne $userPath) { [Environment]::SetEnvironmentVariable("Path", $newPath, "User") }
}

# Start Menu shortcut and the "Installed apps" entry
# (only the ones that belong to THIS folder, in case the app was installed in more than one place)
$here = $InstallDir.TrimEnd("\")
$lnk = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\$AppName.lnk"
if (Test-Path $lnk) {
    $target = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath
    if ($target -and (Split-Path $target -Parent).TrimEnd("\") -ieq $here) { Remove-Item $lnk -Force }
}
if (Test-Path $UninstallKey) {
    $loc = (Get-ItemProperty -Path $UninstallKey -ErrorAction SilentlyContinue).InstallLocation
    if ($loc -and $loc.TrimEnd("\") -ieq $here) { Remove-Item $UninstallKey -Recurse -Force }
}

# the program's own folder: files that are in use are removed a moment later
if (Test-Path $InstallDir) {
    try {
        Remove-Item -Path $InstallDir -Recurse -Force
    } catch {
        $cmd = "ping -n 3 127.0.0.1 >nul & rmdir /s /q `"$InstallDir`""
        Start-Process -FilePath "cmd.exe" -ArgumentList "/c", $cmd -WindowStyle Hidden
        Write-Host "Some files are in use; they will be removed in a few seconds."
    }
}

if ($RemoveData) {
    $data = Join-Path $env:APPDATA $AppName
    if (Test-Path $data) { Remove-Item -Path $data -Recurse -Force }
    Write-Host "Your notes, settings and languages were removed too."
} else {
    Write-Host "Your notes, settings and languages were kept (in $env:APPDATA\$AppName). Use -RemoveData to delete them as well."
}
Write-Host "$AppName was uninstalled." -ForegroundColor Green
