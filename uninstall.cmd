@echo off
rem MULTICMD uninstaller for CMD. The program removes itself (no PowerShell scripts needed).
rem Add --remove-data to also delete your notes, settings and languages.
"%~dp0multicmd.exe" --uninstall %*
