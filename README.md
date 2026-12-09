# Aether MPD

A fast, lightweight desktop **Music Player Daemon (MPD)** controller written in **Rust** with `egui` / `eframe`, supporting **Windows** and **Linux (X11 & Wayland)**.

---

## Features

- **Now Playing & Queue**: Responsive cover art streamed via MPD `albumart` / `readpicture`, live audio telemetry badge (sample rate, bit depth, channels, bitrate, format), animated Spectrum/Waveform visualizer, queue search, track reordering, locate current track, shuffle, and batch queue actions.
- **Library Browsing**: 3-tier **Artists -> Albums -> Tracks** view, dedicated **Albums** grid, **File Explorer** directory navigator, **Stored Playlists** manager, and live **Search Library**.
- **Audio, DSP & Diagnostics**: Multi-output toggle control, crossfade & ReplayGain settings, **8 built-in color themes** (Emerald Dark, Cyber Neon, Nordic Frost, Rose Pine, OLED Black, Synthwave Sunset, Gruvbox Dark, Custom Accent), server telemetry, and an interactive **Raw MPD Console**.
- **Dual Mini-Player Modes**:
  - **Compact Widget**: Floating `520x136` desktop card with album art, scrub bar, transport controls, and volume control.
  - **Line Bar**: Resizable floating control strip (`420px` to full screen width, `36px`–`120px` height) with docking placement, horizontal marquee/two-line typography, and inline timeline scrubbing.
- **OS Media Integration**:
  - **Windows**: SMTC (`souvlaki`) media keys + lock-screen metadata, taskbar progress indicator, thumbnail toolbar buttons, and Win32 right-click menu.
  - **Linux**: D-Bus MPRIS media controls (`souvlaki` via `zbus`), X11 + Wayland support, XDG config persistence (`~/.config/mpd-controller/window_state.ini`), and themed cross-platform right-click context menu.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Space` | Play / Pause |
| `Left` / `Right` | Seek -5s / +5s (`Shift` + Arrow for -30s / +30s) |
| `Up` / `Down` | Volume +/- 5% |
| `M` | Toggle Mute |
| `N` / `P` | Next / Previous Track |
| `S` | Stop Playback |
| `R` | Toggle Random / Shuffle |
| `L` | Toggle Repeat |
| `F12` | Toggle Mini Mode |
| `Tab` *(in Mini Mode)* | Switch between Compact Widget and Line Bar |
| `Esc` *(in Mini Mode)* | Restore Full Player |

---

## Quick Start

### Windows
Download `mpd-controller.exe` from [Releases](https://github.com/sidhantjohnaind/aether-mpd/releases) and run it (or run `run.bat`).

### Ubuntu / Linux (`x86_64`)
Install runtime X11/Wayland/OpenGL shared libraries if not already present:

```bash
sudo apt install -y libx11-6 libxkbcommon0 libwayland-client0 libgl1
```

Download `mpd-controller-linux-x86_64` from [Releases](https://github.com/sidhantjohnaind/aether-mpd/releases), mark executable, and launch:

```bash
chmod +x ./mpd-controller-linux-x86_64
./mpd-controller-linux-x86_64
```

---

## Building from Source

Requires **Rust 1.76+**.

### Windows
```powershell
cargo build --release
```

### Linux (Ubuntu / Debian / Arch / Fedora)
```bash
./build_linux.sh --install
```
This builds `target/release/mpd-controller` and installs the binary and desktop entry (`aether.desktop` + `app_icon.png`) to `~/.local/bin/aether-mpd` and `~/.local/share/applications/`.
