# 🎧 MPD Controller — Audiophile Hi-Fi Edition

A state-of-the-art, high-fidelity **Music Player Daemon (MPD)** desktop client written in **pure Rust** using **egui / eframe**.

Engineered for speed, audiophile aesthetics, embedded album art streaming, and effortless remote control.

---

## ✨ Features & Architecture

### 1. 🖼 Embedded High-Res Album Art with Ambient Glow
- Streams raw binary album artwork directly over MPD's protocol (`albumart` and `readpicture` commands) over TCP.
- In-memory GPU texture caching decoded via the `image` crate (JPEG/PNG).
- High-res cover art card with rounded borders and responsive ambient backlight glow.

### 2. 📊 Real-Time Animated Audio Spectrum Visualizer
- **36-Band Frequency Spectrum**: Multi-band frequency visualizer (30 Hz sub-bass to 16 kHz treble) with peak-hold needles and exponential decay physics.
- **Oscilloscope Waveform Mode**: Smooth fluid audio wave visualization reacting to playback tempo and harmonic frequencies.
- 1-click mode switcher: `📊 Bars` $\rightarrow$ `〰 Wave` $\rightarrow$ `⏹ Off`.

### 3. 👥 3-Tier Audiophile Library Navigator (Artists $\rightarrow$ Albums $\rightarrow$ Tracks)
- **Artists Explorer**: Search and browse all 99 artists with instant filter search.
- **Albums Discography**: Inspect artist albums with release dates.
- **Tracklist & 1-Click Batch Queueing**: Expand album tracks with durations and track numbers; click *"➕ Add Album to Queue"* to queue entire albums at once.

### 4. 🎛 Full Transport & Queue Power Tools
- Big responsive transport controls (Play/Pause, Stop, Prev/Next, `-10s` / `+10s` seek jumps).
- **Smooth Scrubbable Seek Bar**: Drag and release to scrub anywhere in the track.
- **Track Reordering**: Move queued tracks Up (`▲`) or Down (`▼`) live via `playlistmove`.
- **"🎯 Playing" Button**: Instantly auto-scrolls to and centers the currently playing track in large queues (e.g., 2,385+ tracks).
- **"▶ Play Next"**: Inserts tracks immediately after the active song.
- Full queue search filter and instant queue stats banner (`2,385 tracks • 81h 32m`).
- Playback modes: **Repeat** (`🔁`), **Random / Shuffle** (`🔀`), **Single** (`🔂`), **Consume** (`🍽`).

### 5. 📜 Stored Playlists Manager
- Discover and inspect saved server playlists (`listplaylists`).
- **Load & Play**, **Append to Queue**, **Save Current Queue as New Playlist**, and **Delete Playlist**.

### 6. 🎚 DSP, Crossfade & ReplayGain
- **Live Crossfade Slider**: Adjust smooth track transitions (0 to 15 seconds) synced with MPD (`crossfade`).
- **ReplayGain Switcher**: Toggle between `off`, `track`, `album`, and `auto`.

### 7. 🔊 Multi-Sink Audio Output Control
- Enumerate all audio outputs configured on the MPD server (ALSA, PipeWire, PulseAudio, DAC, HTTP streams).
- Real-time enable/disable toggle per output.

### 8. 🗗 Floating Mini-Player Mode
- Click the **"🗗 Mini-Player"** button to collapse the application into an ultra-compact floating desktop widget (album art, title, artist, timeline scrubber, transport buttons, volume slider).
- Click **"⛶ Full"** to restore full studio view anytime.

### 9. 💻 Server Stats & Raw MPD Console
- Server metrics: total artists, albums, songs, uptime, and database play time.
- Interactive raw command prompt to test and execute any custom MPD protocol command.

---

## ⌨ Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| <kbd>Space</kbd> | Play / Pause Toggle |
| <kbd>Left</kbd> / <kbd>Right</kbd> | Seek -5s / +5s (<kbd>Shift</kbd> + Arrow for -30s / +30s) |
| <kbd>Up</kbd> / <kbd>Down</kbd> | Volume +/- 5% |
| <kbd>M</kbd> | Toggle Mute |
| <kbd>N</kbd> / <kbd>P</kbd> | Next / Previous Track |
| <kbd>S</kbd> | Stop Playback |
| <kbd>R</kbd> | Toggle Random / Shuffle Mode |
| <kbd>L</kbd> | Toggle Repeat Mode |

---

## 🚀 Running the App

Double-click [`run.bat`](file:///d:/Programming/mpd-controller/run.bat) or run:

```powershell
cd d:\Programming\mpd-controller
.\mpd-controller.exe
```
