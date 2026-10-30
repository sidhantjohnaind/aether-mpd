@echo off
cd /d "%~dp0"
if exist "mpd-controller.exe" (
    start "" "mpd-controller.exe"
) else if exist "target\release\mpd-controller.exe" (
    start "" "target\release\mpd-controller.exe"
) else (
    cargo run --release
)
