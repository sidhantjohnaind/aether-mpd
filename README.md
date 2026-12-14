# Aether MPD

A fast, lightweight desktop **Music Player Daemon (MPD)** controller written in **Rust** with `egui` / `eframe`, supporting **Windows** and **Linux (X11 & Wayland)**.

<p align="center">
  <img src="assets/screenshots/now-playing.png" alt="Aether MPD Now Playing and Queue" width="100%" />
</p>

---

## One-Line Install

### Windows (PowerShell)
Installs `aether-mpd.exe` from the latest release, creates Start Menu + Desktop shortcuts, and launches Aether MPD:
```powershell
irm https://raw.githubusercontent.com/sidhantjohnaind/aether-mpd/main/install.ps1 | iex
```

### Ubuntu / Linux (`x86_64`)
Installs `aether-mpd` to `~/.local/bin/`, sets up the `.desktop` app launcher + icon, and checks runtime libraries:
```bash
curl -fsSL https://raw.githubusercontent.com/sidhantjohnaind/aether-mpd/main/install.sh | bash
```

> Or download binaries manually from [**Releases**](https://github.com/sidhantjohnaind/aether-mpd/releases/latest) (`aether-mpd.exe` / `aether-mpd-linux-x86_64`).

---

## Screenshots

### Floating Mini Modes
| Compact Widget | Ultra-Thin Line Bar |
| :---: | :---: |
| <img src="assets/screenshots/mini-widget.png" alt="Compact Widget Mode" /> | <img src="assets/screenshots/mini-linebar.png" alt="Ultra-Thin Line Bar Mode" /> |

### Library & Discovery
| Albums Grid | Artists Explorer |
| :---: | :---: |
| <img src="assets/screenshots/albums.png" alt="Albums Grid View" /> | <img src="assets/screenshots/artists.png" alt="Artists Explorer View" /> |

---

## Features

- **Now Playing & Queue**: Responsive cover art streamed via MPD `albumart` / `readpicture`, live audio telemetry badge (sample rate, bit depth, channels, bitrate, format), queue search, track reordering, locate current track, shuffle, and batch queue actions.
- **Frequency-Accurate Real-Time Visualizer**: 2048-point Hann-windowed FFT (`rustfft`) mapped logarithmically across **36 frequency bands (32 Hz – 16 kHz)** with peak-hold needles and live time-domain oscilloscope waveforms:
  - **System Audio Loopback**: WASAPI Loopback on Windows (`cpal`) and PulseAudio/PipeWire monitor (`parec` / `pw-cat`) on Linux.
  - **MPD Audio Stream**: Direct HTTP (`httpd` WAV/PCM), raw TCP PCM (`socat`/Snapcast), or Unix FIFO (`/tmp/mpd.fifo`) analysis for remote MPD servers, with automatic procedural fallback.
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

## Building from Source

Requires **Rust 1.76+**.

### Windows
```powershell
cargo build --release
```

### Linux (Ubuntu / Debian / Arch / Fedora)
```bash
sudo apt install -y libx11-6 libxkbcommon0 libwayland-client0 libgl1
./build_linux.sh --install
```
This builds `target/release/aether-mpd` and installs the binary and desktop entry (`aether.desktop` + `app_icon.png`) to `~/.local/bin/aether-mpd` and `~/.local/share/applications/`.
