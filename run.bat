@echo off
cd /d "%~dp0"
if exist "aether-mpd.exe" (
    start "" "aether-mpd.exe"
) else if exist "target\release\aether-mpd.exe" (
    start "" "target\release\aether-mpd.exe"
) else if exist "mpd-controller.exe" (
    start "" "mpd-controller.exe"
) else (
    cargo run --release
)
