<#
  Builds the release program and packs it into  dist\multicmd-windows-x64.zip  (the file the
  installer downloads). Run it from this folder:   .\package.ps1
  The GitHub workflow runs it too, when a version tag is pushed.
#>
param([switch]$SkipBuild)

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

if (-not $SkipBuild) {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
}
$exe = Join-Path $PSScriptRoot "target\release\multicmd.exe"
if (-not (Test-Path $exe)) { throw "target\release\multicmd.exe was not found. Build it first." }

$dist = Join-Path $PSScriptRoot "dist"
$stage = Join-Path $dist "stage"
if (Test-Path $dist) { Remove-Item $dist -Recurse -Force }
New-Item -ItemType Directory -Path $stage -Force | Out-Null

Copy-Item $exe $stage
Copy-Item (Join-Path $PSScriptRoot "uninstall.cmd") $stage
foreach ($f in "README.md", "LICENSE", "LICENSE.md", "LICENSE.txt") {
    if (Test-Path (Join-Path $PSScriptRoot $f)) { Copy-Item (Join-Path $PSScriptRoot $f) $stage }
}

$zip = Join-Path $dist "multicmd-windows-x64.zip"
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip -Force
Copy-Item (Join-Path $PSScriptRoot "install.ps1") $dist
Copy-Item (Join-Path $PSScriptRoot "install.cmd") $dist
Remove-Item $stage -Recurse -Force

$mb = [Math]::Round((Get-Item $zip).Length / 1MB, 1)
Write-Host "Ready: $zip ($mb MB)" -ForegroundColor Green
