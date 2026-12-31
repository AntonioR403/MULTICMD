@echo off
rem MULTICMD installer for CMD: runs install.ps1 (which sits next to this file).
rem Everything is passed on, for example:  install.cmd -Zip multicmd-windows-x64.zip
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1" %*
