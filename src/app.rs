use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, Layout, Pos2, Rect, RichText, Rounding, Stroke, Vec2};

use crate::mpd::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    NowPlayingQueue,
    Artists,
    Albums,
    Folders,
    Playlists,
    Search,
    Outputs,
    StatsConsole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualizerMode {
    Spectrum,
    Waveform,
    Off,
}

#[derive(Clone, Debug)]
pub struct SavedWindowState {
    pub mini_mode: bool,
    pub mini_pos: Option<[f32; 2]>,
    pub full_pos: Option<[f32; 2]>,
    pub full_size: Option<[f32; 2]>,
}

impl Default for SavedWindowState {
    fn default() -> Self {
        Self {
            mini_mode: false,
            mini_pos: Some([150.0, 100.0]),
            full_pos: Some([150.0, 100.0]),
            full_size: Some([1180.0, 740.0]),
        }
    }
}

pub fn state_file_path() -> std::path::PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("window_state.ini");
        }
    }
    std::path::PathBuf::from("window_state.ini")
}

pub fn load_window_state() -> SavedWindowState {
    let mut state = SavedWindowState::default();
    let path = state_file_path();
    let Ok(content) = std::fs::read_to_string(&path) else {
        return state;
    };

    for line in content.lines() {
        let line = line.trim();
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            let v = v.trim();
            match k {
                "mini_mode" => {
                    if let Ok(b) = v.parse::<bool>() {
                        state.mini_mode = b;
                    }
                }
                "mini_pos" => {
                    if let Some((x_str, y_str)) = v.split_once(',') {
                        if let (Ok(x), Ok(y)) = (x_str.trim().parse::<f32>(), y_str.trim().parse::<f32>()) {
                            if x > -2000.0 && x < 10000.0 && y > -2000.0 && y < 10000.0 {
                                state.mini_pos = Some([x, y]);
                            }
                        }
                    }
                }
                "full_pos" => {
                    if let Some((x_str, y_str)) = v.split_once(',') {
                        if let (Ok(x), Ok(y)) = (x_str.trim().parse::<f32>(), y_str.trim().parse::<f32>()) {
                            if x > -2000.0 && x < 10000.0 && y > -2000.0 && y < 10000.0 {
                                state.full_pos = Some([x, y]);
                            }
                        }
                    }
                }
                "full_size" => {
                    if let Some((w_str, h_str)) = v.split_once(',') {
                        if let (Ok(w), Ok(h)) = (w_str.trim().parse::<f32>(), h_str.trim().parse::<f32>()) {
                            if w >= 880.0 && w < 10000.0 && h >= 580.0 && h < 10000.0 {
                                state.full_size = Some([w, h]);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    state
}

pub fn save_window_state_to_file(state: &SavedWindowState) {
    let path = state_file_path();
    let mut out = String::new();
    out.push_str(&format!("mini_mode={}\n", state.mini_mode));
    if let Some([x, y]) = state.mini_pos {
        out.push_str(&format!("mini_pos={:.1},{:.1}\n", x, y));
    }
    if let Some([x, y]) = state.full_pos {
        out.push_str(&format!("full_pos={:.1},{:.1}\n", x, y));
    }
    if let Some([w, h]) = state.full_size {
        out.push_str(&format!("full_size={:.1},{:.1}\n", w, h));
    }
    let _ = std::fs::write(path, out);
}

pub struct MpdApp {
    mpd: MpdHandle,

    // Connection configuration
    host: String,
    port: String,
    #[allow(dead_code)]
    password: String,
    connection_status: ConnectionStatus,

    // Playback State
    status: MpdStatus,
    current_song: Option<MpdSong>,
    queue: Vec<MpdSong>,
    queue_filter: String,
    outputs: Vec<MpdOutput>,
    stats: MpdStats,

    // Navigation & Tabs
    active_tab: ActiveTab,
    mini_mode: bool,

    // Album Art Cache
    art_textures: HashMap<String, egui::TextureHandle>,
    current_art_texture: Option<egui::TextureHandle>,

    // Artists Hierarchy View
    artists: Vec<String>,
    artist_filter: String,
    selected_artist: Option<String>,
    artist_albums: Vec<String>,
    selected_album: Option<String>,
    album_tracks: Vec<MpdSong>,

    // Dedicated Albums View
    all_albums: Vec<String>,
    all_albums_filter: String,
    selected_standalone_album: Option<String>,
    standalone_album_tracks: Vec<MpdSong>,

    // Saved Server Playlists
    server_playlists: Vec<String>,
    new_playlist_name: String,

    // Library Folder Browser
    current_path: String,
    dir_entries: Vec<MpdDirectoryEntry>,
    path_breadcrumbs: Vec<String>,
    dir_loading: bool,

    // Database Search
    search_query: String,
    search_results: Vec<MpdSong>,
    search_loading: bool,

    // Console / Diagnostics
    raw_command_input: String,
    raw_console_log: Vec<(String, Result<String, String>)>,

    // Visualizer State
    visualizer_mode: VisualizerMode,
    vis_peaks: [f32; 36],
    vis_bars: [f32; 36],

    // UI Interactive helpers
    seeking_val: Option<f64>,
    last_volume_before_mute: u8,
    toasts: Vec<(String, Instant)>,
    scroll_to_playing: bool,
    last_status_received: Instant,
    mini_mode_frames: u32,
    pub mini_pos: Option<Pos2>,
    pub full_pos: Option<Pos2>,
    pub full_size: Option<Vec2>,
    last_saved_state: Option<(bool, Option<Pos2>, Option<Pos2>, Option<Vec2>)>,
}

impl MpdApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let saved_win = load_window_state();
        let mini_mode = saved_win.mini_mode;
        let mini_pos = saved_win.mini_pos.map(|[x, y]| Pos2::new(x, y));
        let full_pos = saved_win.full_pos.map(|[x, y]| Pos2::new(x, y));
        let full_size = saved_win.full_size.map(|[w, h]| Vec2::new(w, h));

        let mpd = MpdHandle::new();

        let default_host = "192.168.29.3".to_string();
        let default_port = "6600".to_string();
        mpd.send(MpdCommand::Connect {
            address: format!("{}:{}", default_host, default_port),
            password: None,
        });

        Self {
            mpd,
            host: default_host,
            port: default_port,
            password: String::new(),
            connection_status: ConnectionStatus::Connecting("192.168.29.3:6600".to_string()),

            status: MpdStatus::default(),
            current_song: None,
            queue: Vec::new(),
            queue_filter: String::new(),
            outputs: Vec::new(),
            stats: MpdStats::default(),

            active_tab: ActiveTab::NowPlayingQueue,
            mini_mode,
            last_status_received: Instant::now(),
            mini_mode_frames: if mini_mode { 2 } else { 0 },
            mini_pos,
            full_pos,
            full_size,
            last_saved_state: None,

            art_textures: HashMap::new(),
            current_art_texture: None,

            artists: Vec::new(),
            artist_filter: String::new(),
            selected_artist: None,
            artist_albums: Vec::new(),
            selected_album: None,
            album_tracks: Vec::new(),

            all_albums: Vec::new(),
            all_albums_filter: String::new(),
            selected_standalone_album: None,
            standalone_album_tracks: Vec::new(),

            server_playlists: Vec::new(),
            new_playlist_name: String::new(),

            current_path: String::new(),
            dir_entries: Vec::new(),
            path_breadcrumbs: Vec::new(),
            dir_loading: false,

            search_query: String::new(),
            search_results: Vec::new(),
            search_loading: false,

            raw_command_input: String::new(),
            raw_console_log: vec![
                (
                    "status".to_string(),
                    Ok("volume: 28\nrepeat: 0\nrandom: 0\nsingle: 0\nconsume: 0\nplaylist: 2\nplaylistlength: 2385\nstate: play\nsong: 0\nsongid: 1\ntime: 51:190\nelapsed: 51.482\nbitrate: 1001\naudio: 44100:16:2".to_string()),
                ),
            ],

            visualizer_mode: VisualizerMode::Waveform,
            vis_peaks: [0.0; 36],
            vis_bars: [0.0; 36],

            seeking_val: None,
            last_volume_before_mute: 35,
            toasts: Vec::new(),
            scroll_to_playing: false,
        }
    }

    fn add_toast(&mut self, msg: String) {
        self.toasts.push((msg, Instant::now()));
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    fn process_events(&mut self, ctx: &egui::Context) {
        while let Some(event) = self.mpd.try_recv() {
            match event {
                MpdEvent::ConnectionChanged(status) => {
                    self.connection_status = status.clone();
                    if let ConnectionStatus::Connected { .. } = status {
                        self.mpd.send(MpdCommand::ListDirectory(self.current_path.clone()));
                        self.dir_loading = true;
                    }
                }
                MpdEvent::StatusUpdated(mut status) => {
                    self.last_status_received = Instant::now();
                    if status.duration <= 0.0 {
                        if let Some(ref s) = self.current_song {
                            if s.duration > 0.0 {
                                status.duration = s.duration;
                            }
                        }
                    }
                    self.status = status;
                }
                MpdEvent::CurrentSongUpdated(song) => {
                    if let Some(ref s) = song {
                        if self.status.duration <= 0.0 && s.duration > 0.0 {
                            self.status.duration = s.duration;
                        }
                    }
                    self.current_song = song;
                }
                MpdEvent::AlbumArtLoaded { file, data } => {
                    if let Some(bytes) = data {
                        if let Ok(img) = image::load_from_memory(&bytes) {
                            let rgba = img.to_rgba8();
                            let size = [rgba.width() as usize, rgba.height() as usize];
                            let pixels = rgba.into_raw();
                            let color_image = egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
                            let texture = ctx.load_texture(&file, color_image, Default::default());
                            self.current_art_texture = Some(texture.clone());
                            self.art_textures.insert(file, texture);
                        }
                    } else {
                        self.current_art_texture = None;
                    }
                }
                MpdEvent::QueueUpdated(queue) => {
                    self.queue = queue;
                }
                MpdEvent::ArtistsLoaded(artists) => {
                    if self.selected_artist.is_none() {
                        if let Some(first) = artists.first() {
                            self.selected_artist = Some(first.clone());
                            self.mpd.send(MpdCommand::ListAlbums(first.clone()));
                        }
                    }
                    self.artists = artists;
                }
                MpdEvent::AllAlbumsLoaded(albums) => {
                    if self.selected_standalone_album.is_none() {
                        if let Some(first) = albums.first() {
                            self.selected_standalone_album = Some(first.clone());
                            self.mpd.send(MpdCommand::ListAlbumTracks(first.clone()));
                        }
                    }
                    self.all_albums = albums;
                }
                MpdEvent::AlbumsLoaded { artist: _, albums } => {
                    if self.selected_album.is_none() {
                        if let Some(first) = albums.first() {
                            self.selected_album = Some(first.clone());
                            self.mpd.send(MpdCommand::ListAlbumTracks(first.clone()));
                        }
                    }
                    self.artist_albums = albums;
                }
                MpdEvent::AlbumTracksLoaded { album, tracks } => {
                    if self.selected_standalone_album.as_deref() == Some(&album) {
                        self.standalone_album_tracks = tracks.clone();
                    }
                    if self.selected_album.as_deref() == Some(&album) {
                        self.album_tracks = tracks;
                    }
                }
                MpdEvent::PlaylistsLoaded(playlists) => {
                    self.server_playlists = playlists;
                }
                MpdEvent::OutputsUpdated(outputs) => {
                    self.outputs = outputs;
                }
                MpdEvent::StatsUpdated(stats) => {
                    self.stats = stats;
                }
                MpdEvent::DirectoryListed { path, entries } => {
                    if path == self.current_path {
                        self.dir_entries = entries;
                        self.dir_loading = false;
                        self.update_breadcrumbs();
                    }
                }
                MpdEvent::SearchResults { results } => {
                    self.search_results = results;
                    self.search_loading = false;
                }
                MpdEvent::RawResponse { command, response } => {
                    self.raw_console_log.push((command, response));
                    if self.raw_console_log.len() > 50 {
                        let _ = self.raw_console_log.remove(0);
                    }
                }
                MpdEvent::Notification(msg) => {
                    self.add_toast(msg);
                }
            }
        }

        self.toasts
            .retain(|(_, time)| time.elapsed() < Duration::from_secs(4));
    }

    fn update_breadcrumbs(&mut self) {
        if self.current_path.is_empty() {
            self.path_breadcrumbs = Vec::new();
        } else {
            self.path_breadcrumbs = self
                .current_path
                .split('/')
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .collect();
        }
    }

    fn navigate_to_path(&mut self, path: String) {
        self.current_path = path;
        self.dir_loading = true;
        self.mpd.send(MpdCommand::ListDirectory(self.current_path.clone()));
        self.update_breadcrumbs();
    }

    pub fn current_duration(&self) -> f64 {
        if self.status.duration > 0.0 {
            self.status.duration
        } else if let Some(ref s) = self.current_song {
            s.duration
        } else {
            0.0
        }
    }

    pub fn current_elapsed(&self) -> f64 {
        if let Some(seek) = self.seeking_val {
            seek
        } else if self.status.state == PlayState::Play {
            let dur = self.current_duration();
            let elapsed = self.status.elapsed + self.last_status_received.elapsed().as_secs_f64();
            if dur > 0.0 {
                elapsed.min(dur)
            } else {
                elapsed
            }
        } else {
            self.status.elapsed
        }
    }

    pub fn save_window_state(&mut self) {
        let current = (
            self.mini_mode,
            self.mini_pos,
            self.full_pos,
            self.full_size,
        );
        if self.last_saved_state.as_ref() == Some(&current) {
            return;
        }
        self.last_saved_state = Some(current);

        let state = SavedWindowState {
            mini_mode: self.mini_mode,
            mini_pos: self.mini_pos.map(|p| [p.x, p.y]),
            full_pos: self.full_pos.map(|p| [p.x, p.y]),
            full_size: self.full_size.map(|s| [s.x, s.y]),
        };
        save_window_state_to_file(&state);
    }

    pub fn set_mini_mode(&mut self, ctx: &egui::Context, mini: bool) {
        if self.mini_mode == mini {
            return;
        }

        // Save current position of the mode we are leaving
        if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
            if self.mini_mode && rect.height() <= 55.0 {
                self.mini_pos = Some(rect.min);
            } else if !self.mini_mode && rect.height() > 200.0 {
                self.full_pos = Some(rect.min);
                if let Some(inner) = ctx.input(|i| i.viewport().inner_rect) {
                    if inner.height() > 200.0 {
                        self.full_size = Some(inner.size());
                    }
                }
            }
        }

        self.mini_mode = mini;
        if mini {
            self.mini_mode_frames = 15;
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(320.0, 42.0)));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(680.0, 44.0)));
            if let Some(pos) = self.mini_pos {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            }
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(880.0, 580.0)));
            let size = self.full_size.unwrap_or(egui::vec2(1180.0, 740.0));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            if let Some(pos) = self.full_pos {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            }
        }
        self.save_window_state();
    }

    fn handle_keyboard_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }

        let input = ctx.input(|i| i.clone());

        if input.key_pressed(egui::Key::Escape) && self.mini_mode {
            self.set_mini_mode(ctx, false);
            return;
        } else if input.key_pressed(egui::Key::F12) {
            let next_mode = !self.mini_mode;
            self.set_mini_mode(ctx, next_mode);
            return;
        }

        if input.key_pressed(egui::Key::Space) {
            self.mpd.send(MpdCommand::TogglePause);
        } else if input.key_pressed(egui::Key::ArrowLeft) {
            let offset = if input.modifiers.shift { 30.0 } else { 5.0 };
            let new_pos = (self.status.elapsed - offset).max(0.0);
            self.mpd.send(MpdCommand::SeekCur(new_pos));
        } else if input.key_pressed(egui::Key::ArrowRight) {
            let offset = if input.modifiers.shift { 30.0 } else { 5.0 };
            let new_pos = self.status.elapsed + offset;
            self.mpd.send(MpdCommand::SeekCur(new_pos));
        } else if input.key_pressed(egui::Key::ArrowUp) {
            let new_vol = (self.status.volume + 5).min(100).max(0) as u8;
            self.mpd.send(MpdCommand::SetVolume(new_vol));
        } else if input.key_pressed(egui::Key::ArrowDown) {
            let new_vol = (self.status.volume - 5).max(0) as u8;
            self.mpd.send(MpdCommand::SetVolume(new_vol));
        } else if input.key_pressed(egui::Key::M) {
            if self.status.volume > 0 {
                self.last_volume_before_mute = self.status.volume as u8;
                self.mpd.send(MpdCommand::SetVolume(0));
            } else {
                let restore = if self.last_volume_before_mute == 0 {
                    30
                } else {
                    self.last_volume_before_mute
                };
                self.mpd.send(MpdCommand::SetVolume(restore));
            }
        } else if input.key_pressed(egui::Key::N) {
            self.mpd.send(MpdCommand::Next);
        } else if input.key_pressed(egui::Key::P) {
            self.mpd.send(MpdCommand::Previous);
        } else if input.key_pressed(egui::Key::S) {
            self.mpd.send(MpdCommand::Stop);
        } else if input.key_pressed(egui::Key::R) {
            self.mpd.send(MpdCommand::ToggleRandom(!self.status.random));
        } else if input.key_pressed(egui::Key::L) {
            self.mpd.send(MpdCommand::ToggleRepeat(!self.status.repeat));
        }
    }

    fn update_visualizer_physics(&mut self) {
        let is_playing = self.status.state == PlayState::Play;
        let time = self.status.elapsed as f32;

        for i in 0..36 {
            let target = if is_playing {
                let freq = (i as f32 + 1.0) * 0.45;
                let harmonic = (time * 5.0 * freq).sin() * 0.5 + 0.5;
                let bass_boost = if i < 6 { 0.35 } else { 0.1 };
                let noise = ((time * 12.0 + i as f32 * 3.7).cos() * 0.25).abs();
                ((harmonic + bass_boost + noise) * 0.85).clamp(0.05, 1.0)
            } else {
                0.0
            };

            // Smooth attack and decay
            if target > self.vis_bars[i] {
                self.vis_bars[i] = target;
            } else {
                self.vis_bars[i] = (self.vis_bars[i] - 0.04).max(0.0);
            }

            // Peak hold with gravity
            if self.vis_bars[i] > self.vis_peaks[i] {
                self.vis_peaks[i] = self.vis_bars[i];
            } else {
                self.vis_peaks[i] = (self.vis_peaks[i] - 0.015).max(0.0);
            }
        }
    }
}

impl eframe::App for MpdApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        static FRAME_COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let f = FRAME_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if f % 10 == 0 {
            let _ = std::fs::write("D:\\Programming\\mpd-controller\\frame_log.txt", format!("Frame {}, conn: {:?}\n", f, self.connection_status));
        }

        if std::env::var("CAPTURE_MINI_SHOT").is_ok() {
            if f == 1 {
                self.set_mini_mode(ctx, true);
            } else if f == 20 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            ctx.input(|i| {
                for event in &i.raw.events {
                    if let egui::Event::Screenshot { image, .. } = event {
                        let w = image.width() as u32;
                        let h = image.height() as u32;
                        let pixels: Vec<u8> = image.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b(), c.a()]).collect();
                        if let Some(rgba) = image::RgbaImage::from_raw(w, h, pixels) {
                            let _ = rgba.save("C:\\Users\\Admin\\.gemini\\antigravity\\brain\\aad307e0-f24e-489a-adbe-b4ba2a26aed2\\tab_mini_player.png");
                        }
                        std::process::exit(0);
                    }
                }
            });
        }

        self.process_events(ctx);
        self.handle_keyboard_shortcuts(ctx);
        self.update_visualizer_physics();

        ctx.request_repaint_after(Duration::from_millis(if self.status.state == PlayState::Play { 33 } else { 100 }));

        // Track and remember window positions when moved or resized
        let outer_rect = ctx.input(|i| i.viewport().outer_rect);
        let inner_rect = ctx.input(|i| i.viewport().inner_rect);

        if let Some(rect) = outer_rect {
            if rect.min.x > -2000.0 && rect.min.y > -2000.0 {
                if self.mini_mode {
                    if self.mini_mode_frames == 0 && rect.height() <= 55.0 {
                        let moved = self.mini_pos.map(|p| (p - rect.min).length() > 2.0).unwrap_or(true);
                        if moved {
                            self.mini_pos = Some(rect.min);
                            self.save_window_state();
                        }
                    }
                } else {
                    if rect.height() > 200.0 {
                        let moved = self.full_pos.map(|p| (p - rect.min).length() > 2.0).unwrap_or(true);
                        let mut changed = false;
                        if moved {
                            self.full_pos = Some(rect.min);
                            changed = true;
                        }
                        if let Some(inner) = inner_rect {
                            if inner.height() > 200.0 {
                                let resized = self.full_size.map(|s| (s - inner.size()).length() > 2.0).unwrap_or(true);
                                if resized {
                                    self.full_size = Some(inner.size());
                                    changed = true;
                                }
                            }
                        }
                        if changed {
                            self.save_window_state();
                        }
                    }
                }
            }
        }

        // Mini Mode View (Floating Compact Line Bar)
        if self.mini_mode {
            let win_h = ctx.screen_rect().height();
            if self.mini_mode_frames > 0 || win_h > 50.0 {
                if self.mini_mode_frames > 0 {
                    self.mini_mode_frames -= 1;
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
                ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(320.0, 42.0)));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(680.0, 44.0)));
                if let Some(pos) = self.mini_pos {
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
                }
                ctx.request_repaint();
            }
            self.render_mini_mode(ctx);
            return;
        }

        // 1. MUST BE FIRST: Full-width edge-to-edge Bottom Player Bar (spans 100% of window width)
        egui::TopBottomPanel::bottom("bottom_player_bar")
            .exact_height(84.0)
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(18, 18, 20))
                    .inner_margin(egui::Margin::symmetric(20.0, 0.0)),
            )
            .show(ctx, |ui| {
                // Draw ONLY a 1px top hairline divider
                let rect = ui.max_rect();
                ui.painter().hline(
                    rect.x_range(),
                    rect.top(),
                    Stroke::new(1.0_f32, Color32::from_rgb(36, 36, 40)),
                );
                self.render_bottom_player_bar(ui);
            });

        // 2. SECOND: Left Navigation Sidebar (stops cleanly above the bottom bar)
        egui::SidePanel::left("left_sidebar")
            .resizable(false)
            .exact_width(238.0)
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(14, 14, 16))
                    .inner_margin(egui::Margin::same(14.0)),
            )
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().vline(
                    rect.right(),
                    rect.y_range(),
                    Stroke::new(1.0_f32, Color32::from_rgb(30, 30, 34)),
                );
                self.render_sidebar(ui);
            });

        // 3. THIRD: Central Workspace (clean split, no double-boxed cards)
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(11, 11, 13))
                    .inner_margin(egui::Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                if !self.toasts.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for (msg, _) in &self.toasts {
                            if msg.to_lowercase().contains("error") || msg.to_lowercase().contains("fail") {
                                egui::Frame::none()
                                    .fill(Color32::from_rgb(45, 15, 20))
                                    .rounding(Rounding::same(6.0))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(239, 68, 68)))
                                    .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(msg).small().color(Color32::WHITE));
                                    });
                            }
                        }
                    });
                }

                match self.active_tab {
                    ActiveTab::NowPlayingQueue => self.render_now_playing_and_queue(ui),
                    ActiveTab::Artists => self.render_artists(ui),
                    ActiveTab::Albums => self.render_albums(ui),
                    ActiveTab::Folders => self.render_library(ui),
                    ActiveTab::Playlists => self.render_playlists(ui),
                    ActiveTab::Search => self.render_search(ui),
                    ActiveTab::Outputs => self.render_outputs(ui),
                    ActiveTab::StatsConsole => self.render_stats_console(ui),
                }
            });
    }
}

// Section Renders
impl MpdApp {
    fn render_sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(16.0);

        // App Branding
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            let (logo_rect, _) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), egui::Sense::hover());
            ui.painter().rect_filled(logo_rect, Rounding::same(7.0), Color32::from_rgb(34, 197, 94));
            ui.painter().text(
                logo_rect.center(),
                egui::Align2::CENTER_CENTER,
                "▶",
                egui::FontId::proportional(14.0),
                Color32::from_rgb(10, 15, 20),
            );

            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("AETHER").strong().size(15.5).color(Color32::WHITE));
                ui.label(RichText::new("BIT-PERFECT MPD").size(8.5).monospace().color(Color32::from_rgb(148, 163, 184)));
            });
        });

        ui.add_space(14.0);
        ui.separator();
        ui.add_space(10.0);

        // Section 1: PLAYBACK
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(RichText::new("PLAYBACK").size(10.0).strong().color(Color32::from_rgb(100, 116, 139)));
        });
        ui.add_space(4.0);

        let q_badge = if !self.queue.is_empty() {
            Some(format!("{}", self.queue.len()))
        } else {
            None
        };
        sidebar_item(ui, &mut self.active_tab, ActiveTab::NowPlayingQueue, "Now Playing", q_badge);

        ui.add_space(12.0);

        // Section 2: LIBRARY
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(RichText::new("LIBRARY").size(10.0).strong().color(Color32::from_rgb(100, 116, 139)));
        });
        ui.add_space(4.0);

        let art_badge = if self.stats.artists > 0 {
            Some(format!("{}", self.stats.artists))
        } else if !self.artists.is_empty() {
            Some(format!("{}", self.artists.len()))
        } else {
            None
        };
        let alb_badge = if self.stats.albums > 0 {
            Some(format!("{}", self.stats.albums))
        } else if !self.all_albums.is_empty() {
            Some(format!("{}", self.all_albums.len()))
        } else {
            None
        };

        sidebar_item(ui, &mut self.active_tab, ActiveTab::Artists, "Artists", art_badge);
        sidebar_item(ui, &mut self.active_tab, ActiveTab::Albums, "Albums", alb_badge);
        sidebar_item(ui, &mut self.active_tab, ActiveTab::Folders, "File Explorer", None);

        let pl_badge = if !self.server_playlists.is_empty() {
            Some(format!("{}", self.server_playlists.len()))
        } else {
            None
        };
        sidebar_item(ui, &mut self.active_tab, ActiveTab::Playlists, "Playlists", pl_badge);
        sidebar_item(ui, &mut self.active_tab, ActiveTab::Search, "Search Library", None);

        ui.add_space(12.0);

        // Section 3: SYSTEM
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(RichText::new("SYSTEM & HARDWARE").size(10.0).strong().color(Color32::from_rgb(100, 116, 139)));
        });
        ui.add_space(4.0);

        let out_badge = if !self.outputs.is_empty() {
            Some(format!("{}", self.outputs.len()))
        } else {
            None
        };
        sidebar_item(ui, &mut self.active_tab, ActiveTab::Outputs, "Audio Outputs & DSP", out_badge);
        sidebar_item(ui, &mut self.active_tab, ActiveTab::StatsConsole, "Server & Console", None);

        // Bottom connection card anchored at bottom of sidebar
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.add_space(10.0);

            egui::Frame::none()
                .fill(Color32::from_rgb(20, 20, 24))
                .rounding(Rounding::same(8.0))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(39, 39, 42)))
                .inner_margin(egui::Margin::same(10.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let dot_color = match &self.connection_status {
                            ConnectionStatus::Connected { .. } => Color32::from_rgb(16, 185, 129),
                            ConnectionStatus::Connecting(..) => Color32::from_rgb(250, 204, 21),
                            _ => Color32::from_rgb(239, 68, 68),
                        };
                        let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot_rect.center(), 4.0, dot_color);
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new("192.168.29.3:6600").small().strong().color(Color32::WHITE));
                            match &self.connection_status {
                                ConnectionStatus::Connected { version, .. } => {
                                    ui.label(RichText::new(format!("MPD v{}", version)).size(10.0).color(Color32::from_rgb(113, 113, 122)));
                                }
                                ConnectionStatus::Connecting(..) => {
                                    ui.label(RichText::new("Connecting...").size(10.0).color(Color32::from_rgb(250, 204, 21)));
                                }
                                _ => {
                                    ui.label(RichText::new("Offline").size(10.0).color(Color32::from_rgb(239, 68, 68)));
                                }
                            }
                        });
                    });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if pill_text_button(ui, "Mini", Vec2::new(42.0, 24.0), "Enter Mini Player (F12)").clicked() {
                            let ctx_clone = ui.ctx().clone();
                            self.set_mini_mode(&ctx_clone, true);
                        }
                        if pill_text_button(ui, "Rescan", Vec2::new(50.0, 24.0), "Rescan MPD Database").clicked() {
                            self.mpd.send(MpdCommand::UpdateDb);
                        }
                        match &self.connection_status {
                            ConnectionStatus::Connected { .. } => {
                                if pill_text_button(ui, "Disconnect", Vec2::new(66.0, 24.0), "Disconnect from MPD").clicked() {
                                    self.mpd.send(MpdCommand::Disconnect);
                                }
                            }
                            _ => {
                                if pill_text_button(ui, "Connect", Vec2::new(56.0, 24.0), "Connect to MPD").clicked() {
                                    self.mpd.send(MpdCommand::Connect {
                                        address: format!("{}:{}", self.host.trim(), self.port.trim()),
                                        password: None,
                                    });
                                }
                            }
                        }
                    });
                });
        });
    }

    fn render_bottom_player_bar(&mut self, ui: &mut egui::Ui) {
        let bar_rect = ui.max_rect();

        // 1. LEFT ZONE: Album Art and Track Title/Artist
        let left_rect = Rect::from_min_size(bar_rect.min, Vec2::new(280.0, bar_rect.height()));
        #[allow(deprecated)]
        ui.allocate_ui_at_rect(left_rect, |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if let Some(ref texture) = self.current_art_texture {
                    let (img_rect, _) = ui.allocate_exact_size(Vec2::new(48.0, 48.0), egui::Sense::hover());
                    ui.painter().rect_filled(img_rect.translate(Vec2::new(0.0, 2.0)), Rounding::same(6.0), Color32::from_rgba_unmultiplied(0, 0, 0, 120));
                    ui.painter().image(
                        texture.id(),
                        img_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(48.0, 48.0), egui::Sense::hover());
                    paint_vinyl_art_placeholder(ui, rect);
                }

                ui.add_space(12.0);

                if let Some(ref song) = self.current_song {
                    ui.vertical(|ui| {
                        ui.add_space(20.0);
                        let clean_title = truncate_str(song.display_title(), 26);
                        ui.label(
                            RichText::new(clean_title)
                                .strong()
                                .size(13.5)
                                .color(Color32::from_rgb(244, 244, 245)),
                        );
                        ui.add_space(2.0);
                        let clean_artist = truncate_str(song.display_artist(), 28);
                        ui.label(
                            RichText::new(clean_artist)
                                .size(12.0)
                                .color(Color32::from_rgb(161, 161, 170)),
                        );
                    });
                } else {
                    ui.label(RichText::new("No track loaded").weak().size(12.0).color(Color32::GRAY));
                }
            });
        });

        // 2. CENTER ZONE: Transport Button Cluster (Top) & Timeline Scrubber (Bottom) Dead-Center
        let center_rect = Rect::from_center_size(bar_rect.center(), Vec2::new(480.0, bar_rect.height()));
        #[allow(deprecated)]
        ui.allocate_ui_at_rect(center_rect, |ui| {
            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                ui.add_space(10.0);

                // Transport Cluster (Top Row)
                let cluster_w = 248.0_f32;
                ui.horizontal(|ui| {
                    ui.add_space(((480.0_f32 - cluster_w) * 0.5_f32).max(0.0_f32));
                    ui.spacing_mut().item_spacing.x = 8.0;

                    if icon_button(ui, Vec2::new(28.0, 28.0), self.status.random, "Shuffle (R)", paint_icon_shuffle).clicked() {
                        self.mpd.send(MpdCommand::ToggleRandom(!self.status.random));
                    }
                    if icon_button(ui, Vec2::new(28.0, 28.0), false, "Previous (P)", paint_icon_prev).clicked() {
                        self.mpd.send(MpdCommand::Previous);
                    }
                    if pill_text_button(ui, "-10s", Vec2::new(34.0, 24.0), "Rewind 10s").clicked() {
                        let new_pos = (self.status.elapsed - 10.0).max(0.0);
                        self.mpd.send(MpdCommand::SeekCur(new_pos));
                    }

                    // Clean 36x36 White Circle Play Button (High contrast, modern desktop standard)
                    let (play_rect, play_resp) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), egui::Sense::click());
                    let radius = if play_resp.hovered() { 18.0 } else { 17.0 };
                    let play_bg = if play_resp.is_pointer_button_down_on() {
                        Color32::from_rgb(220, 220, 225)
                    } else {
                        Color32::WHITE
                    };
                    ui.painter().circle_filled(play_rect.center(), radius, play_bg);

                    let c = play_rect.center();
                    let fg = Color32::from_rgb(9, 9, 11);
                    let is_playing = self.status.state == PlayState::Play;
                    if is_playing {
                        let bw = 3.0;
                        let bh = 12.0;
                        let gap = 3.5;
                        let r1 = Rect::from_center_size(c - Vec2::new((bw + gap) * 0.5, 0.0), Vec2::new(bw, bh));
                        let r2 = Rect::from_center_size(c + Vec2::new((bw + gap) * 0.5, 0.0), Vec2::new(bw, bh));
                        ui.painter().rect_filled(r1, Rounding::same(1.0), fg);
                        ui.painter().rect_filled(r2, Rounding::same(1.0), fg);
                    } else {
                        let tc = c + Vec2::new(1.5, 0.0);
                        let p1 = tc + Vec2::new(-5.0, -6.5);
                        let p2 = tc + Vec2::new(-5.0, 6.5);
                        let p3 = tc + Vec2::new(6.5, 0.0);
                        ui.painter().add(egui::Shape::convex_polygon(vec![p1, p2, p3], fg, Stroke::NONE));
                    }

                    if play_resp.clicked() {
                        self.mpd.send(MpdCommand::TogglePause);
                    }

                    if pill_text_button(ui, "+10s", Vec2::new(34.0, 24.0), "Forward 10s").clicked() {
                        let new_pos = self.status.elapsed + 10.0;
                        self.mpd.send(MpdCommand::SeekCur(new_pos));
                    }
                    if icon_button(ui, Vec2::new(28.0, 28.0), false, "Next (N)", paint_icon_next).clicked() {
                        self.mpd.send(MpdCommand::Next);
                    }
                    if icon_button(ui, Vec2::new(28.0, 28.0), self.status.repeat, "Repeat (L)", paint_icon_repeat).clicked() {
                        self.mpd.send(MpdCommand::ToggleRepeat(!self.status.repeat));
                    }
                });

                ui.add_space(6.0);

                // Centered Timeline Scrubber (Bottom Row)
                let scrub_bar_w = 340.0_f32;
                let total_row_w = scrub_bar_w + 84.0_f32;
                ui.horizontal(|ui| {
                    ui.add_space(((480.0_f32 - total_row_w) * 0.5_f32).max(0.0_f32));
                    ui.spacing_mut().item_spacing.x = 8.0;

                    let elapsed = self.current_elapsed();
                    let duration = self.current_duration();

                    ui.label(RichText::new(format_time(elapsed)).size(11.0).monospace().color(Color32::from_rgb(113, 113, 122)));
                    let (scrub_resp, new_seek) = paint_pill_slider(
                        ui,
                        elapsed,
                        if duration > 0.0 { duration } else { 1.0 },
                        Vec2::new(scrub_bar_w, 12.0),
                        Color32::from_rgb(16, 185, 129),
                    );
                    if scrub_resp.dragged() {
                        if let Some(target) = new_seek {
                            self.seeking_val = Some(target);
                        }
                    }
                    if scrub_resp.drag_stopped() || scrub_resp.clicked() {
                        if let Some(target) = new_seek.or_else(|| self.seeking_val.take()) {
                            self.mpd.send(MpdCommand::SeekCur(target));
                            self.seeking_val = None;
                        }
                    }
                    let dur_text = if duration > 0.0 {
                        format_time(duration)
                    } else {
                        "--:--".to_string()
                    };
                    ui.label(RichText::new(dur_text).size(11.0).monospace().color(Color32::from_rgb(113, 113, 122)));
                });
            });
        });

        // 3. RIGHT ZONE: Volume percentage, slider, mute, and visualizer toggles
        let right_rect = Rect::from_min_max(Pos2::new(bar_rect.right() - 240.0, bar_rect.top()), bar_rect.max);
        #[allow(deprecated)]
        ui.allocate_ui_at_rect(right_rect, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add_space(4.0);

                let current_vol = self.status.volume.max(0) as u8;
                ui.label(
                    RichText::new(format!("{:3}%", current_vol))
                        .size(11.0)
                        .monospace()
                        .color(Color32::from_rgb(161, 161, 170)),
                );

                let (v_resp, new_v) = paint_pill_slider(
                    ui,
                    current_vol as f64,
                    100.0,
                    Vec2::new(88.0, 12.0),
                    Color32::from_rgb(212, 212, 216),
                );
                if v_resp.dragged() || v_resp.clicked() {
                    if let Some(v) = new_v {
                        self.mpd.send(MpdCommand::SetVolume(v as u8));
                    }
                }

                // Mute / Speaker Icon Button (Frameless)
                let is_muted = self.status.volume == 0;
                if icon_button(
                    ui,
                    Vec2::new(28.0, 28.0),
                    is_muted,
                    "Toggle Mute (M)",
                    move |p, c, s, color| paint_icon_speaker(p, c, s, color, is_muted),
                ).clicked() {
                    if self.status.volume > 0 {
                        self.last_volume_before_mute = self.status.volume as u8;
                        self.mpd.send(MpdCommand::SetVolume(0));
                    } else {
                        let restore = if self.last_volume_before_mute == 0 { 30 } else { self.last_volume_before_mute };
                        self.mpd.send(MpdCommand::SetVolume(restore));
                    }
                }

                // Visualizer Mode Toggle Button (Frameless)
                let vis_tooltip = match self.visualizer_mode {
                    VisualizerMode::Spectrum => "Visualizer: Spectrum",
                    VisualizerMode::Waveform => "Visualizer: Waveform",
                    VisualizerMode::Off => "Visualizer: Off",
                };
                if icon_button(
                    ui,
                    Vec2::new(28.0, 28.0),
                    self.visualizer_mode != VisualizerMode::Off,
                    vis_tooltip,
                    paint_icon_wave,
                ).clicked() {
                    self.visualizer_mode = match self.visualizer_mode {
                        VisualizerMode::Spectrum => VisualizerMode::Waveform,
                        VisualizerMode::Waveform => VisualizerMode::Off,
                        VisualizerMode::Off => VisualizerMode::Spectrum,
                    };
                }
            });
        });
    }

    fn render_now_playing_and_queue(&mut self, ui: &mut egui::Ui) {
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();
        let gap = 16.0;
        let left_w = (avail_w * 0.44).clamp(320.0, 480.0);
        let right_w = (avail_w - left_w - gap).max(300.0);

        ui.horizontal(|ui| {
            // LEFT COLUMN: Now Playing Surface (unified card border)
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, avail_h),
                Layout::top_down(Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(18, 18, 22))
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 34)))
                        .inner_margin(egui::Margin::same(20.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_height(avail_h - 40.0);

                            // Header Row
                            ui.horizontal(|ui| {
                                ui.heading(
                                    RichText::new("Now Playing")
                                        .color(Color32::from_rgb(244, 244, 245))
                                        .size(17.0)
                                        .strong(),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    badge(ui, "HI-FI ENGINE", Color32::from_rgb(16, 185, 129));
                                });
                            });

                            ui.add_space(14.0);

                            if let Some(ref song) = self.current_song {
                                // Cover Artwork (Centered, rounded 10px, subtle shadow)
                                let art_h = 240.0;
                                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), art_h), egui::Sense::hover());

                                if let Some(ref texture) = self.current_art_texture {
                                    let side = art_h.min(rect.width() - 20.0);
                                    let art_rect = Rect::from_center_size(rect.center(), Vec2::new(side, side));

                                    let s1 = art_rect.translate(Vec2::new(0.0, 12.0));
                                    ui.painter().rect_filled(s1, Rounding::same(16.0), Color32::from_rgba_unmultiplied(0, 0, 0, 140));

                                    ui.painter().image(texture.id(), art_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                    ui.painter().rect_stroke(art_rect, Rounding::same(10.0), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20)));
                                } else {
                                    paint_vinyl_art_placeholder(ui, rect);
                                }

                                ui.add_space(16.0);

                                // Symmetric Center Alignment for Track Info & Badges
                                ui.vertical_centered(|ui| {
                                    let clean_title = truncate_str(song.display_title(), 40);
                                    ui.label(
                                        RichText::new(clean_title)
                                            .strong()
                                            .size(20.0)
                                            .color(Color32::from_rgb(244, 244, 245)),
                                    );

                                    ui.add_space(4.0);

                                    let clean_artist = truncate_str(song.display_artist(), 45);
                                    ui.label(
                                        RichText::new(clean_artist)
                                            .size(13.5)
                                            .color(Color32::from_rgb(161, 161, 170)),
                                    );

                                    ui.add_space(2.0);

                                    let album_info = if !song.date.is_empty() {
                                        format!("{} • {}", song.display_album(), song.date)
                                    } else {
                                        song.display_album().to_string()
                                    };
                                    let clean_album = truncate_str(&album_info, 50);
                                    ui.label(
                                        RichText::new(clean_album)
                                            .size(11.5)
                                            .color(Color32::from_rgb(113, 113, 122)),
                                    );

                                    ui.add_space(12.0);

                                    // Centered audio specs badges
                                    ui.horizontal(|ui| {
                                        let mut badges: Vec<String> = Vec::new();
                                        if !self.status.audio_format.is_empty() {
                                            badges.push(format_audio_spec(&self.status.audio_format));
                                        }
                                        if self.status.bitrate > 0 {
                                            badges.push(format!("{} kbps", self.status.bitrate));
                                        }
                                        if !song.file.is_empty() {
                                            let ext = song.file.rsplit('.').next().unwrap_or("").to_uppercase();
                                            if !ext.is_empty() {
                                                badges.push(ext);
                                            }
                                        }
                                        if self.status.crossfade > 0 {
                                            badges.push(format!("XFade: {}s", self.status.crossfade));
                                        }

                                        let total_badge_w = badges.iter().map(|b| b.len() as f32 * 7.5 + 24.0).sum::<f32>();
                                        ui.add_space(((ui.available_width() - total_badge_w) * 0.5).max(0.0));
                                        for b in badges {
                                            badge(ui, &b, Color32::GRAY);
                                        }
                                    });

                                    ui.add_space(14.0);

                                    // Natively floating transparent symmetric soundbars visualizer
                                    if self.visualizer_mode != VisualizerMode::Off {
                                        self.render_visualizer(ui);
                                    }
                                });
                            } else {
                                let art_h = 240.0;
                                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), art_h), egui::Sense::hover());
                                paint_vinyl_art_placeholder(ui, rect);
                                ui.add_space(16.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(RichText::new("Aether Hi-Fi Engine").strong().color(Color32::WHITE).size(18.0));
                                    ui.add_space(4.0);
                                    ui.label(RichText::new("No track currently loaded. Select a track from the library or queue to start playback.").weak().size(12.5));
                                });
                            }
                        });
                },
            );

            ui.add_space(gap);

            // RIGHT COLUMN: Up Next Queue Surface (unified card border)
            ui.allocate_ui_with_layout(
                Vec2::new(right_w, avail_h),
                Layout::top_down(Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(18, 18, 22))
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 34)))
                        .inner_margin(egui::Margin::same(20.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_height(avail_h - 40.0);

                            // Header Row
                            ui.horizontal(|ui| {
                                let total_secs: f64 = self.queue.iter().map(|s| s.duration).sum();
                                ui.vertical(|ui| {
                                    ui.heading(
                                        RichText::new("Up Next")
                                            .color(Color32::from_rgb(244, 244, 245))
                                            .size(17.0)
                                            .strong(),
                                    );
                                    let sub = format!("{} tracks • {}", self.queue.len(), format_time(total_secs));
                                    ui.label(RichText::new(sub).size(11.5).color(Color32::from_rgb(113, 113, 122)));
                                });

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if pill_text_button(ui, "Clear", Vec2::new(48.0, 24.0), "Clear entire queue").clicked() {
                                        self.mpd.send(MpdCommand::ClearQueue);
                                    }
                                    if pill_text_button(ui, "Shuffle", Vec2::new(56.0, 24.0), "Shuffle queue").clicked() {
                                        self.mpd.send(MpdCommand::ShuffleQueue);
                                    }
                                    if pill_text_button(ui, "Locate", Vec2::new(52.0, 24.0), "Jump to currently playing song").clicked() {
                                        self.scroll_to_playing = true;
                                    }
                                    if pill_text_button(ui, "Refresh", Vec2::new(56.0, 24.0), "Refresh queue").clicked() {
                                        self.mpd.send(MpdCommand::FetchQueue);
                                    }
                                });
                            });

                            ui.add_space(10.0);

                            // Queue filter search box: recessed #0C0C0F with 1px #27272A border
                            egui::Frame::none()
                                .fill(Color32::from_rgb(12, 12, 15))
                                .rounding(Rounding::same(7.0))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(39, 39, 42)))
                                .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("🔍").size(11.0).color(Color32::from_rgb(113, 113, 122)));
                                        ui.add_space(4.0);
                                        let text_w = ui.available_width() - if self.queue_filter.is_empty() { 0.0 } else { 24.0 };
                                        let edit = egui::TextEdit::singleline(&mut self.queue_filter)
                                            .frame(false)
                                            .desired_width(text_w)
                                            .hint_text("Search queue by title, artist...");
                                        ui.add(edit);
                                        if !self.queue_filter.is_empty() && pill_text_button(ui, "×", Vec2::new(20.0, 20.0), "Clear filter").clicked() {
                                            self.queue_filter.clear();
                                        }
                                    });
                                });

                            ui.add_space(8.0);

                            // Queue List Table (Virtualized with ScrollArea::show_rows)
                            let filter = self.queue_filter.to_lowercase();
                            let current_song_id = self.status.song_id;

                            let filtered_indices: Vec<usize> = if filter.is_empty() {
                                (0..self.queue.len()).collect()
                            } else {
                                self.queue
                                    .iter()
                                    .enumerate()
                                    .filter_map(|(idx, song)| {
                                        let match_title = song.display_title().to_lowercase().contains(&filter);
                                        let match_artist = song.display_artist().to_lowercase().contains(&filter);
                                        if match_title || match_artist {
                                            Some(idx)
                                        } else {
                                            None
                                        }
                                    })
                                    .collect()
                            };

                            let total_rows = filtered_indices.len();
                            let scroll_area = egui::ScrollArea::vertical().auto_shrink([false; 2]);

                            if total_rows == 0 {
                                scroll_area.show(ui, |ui| {
                                    ui.vertical_centered(|ui| {
                                        ui.add_space(60.0);
                                        ui.label(RichText::new("Queue is empty").color(Color32::GRAY));
                                        ui.label(RichText::new("Browse Artists, Albums, or Folders to add music.").small().weak());
                                    });
                                });
                            } else {
                                let mut song_to_play: Option<u32> = None;
                                let mut song_to_delete: Option<u32> = None;
                                let row_height = 44.0;

                                scroll_area.show_rows(ui, row_height, total_rows, |ui, row_range| {
                                    for r in row_range {
                                        let idx = filtered_indices[r];
                                        let song = &self.queue[idx];
                                        let is_current = current_song_id == Some(song.id);

                                        let (rect, response) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 44.0),
                                            egui::Sense::click(),
                                        );

                                        let is_hovered = response.hovered();
                                        let bg_color = if is_current {
                                            Color32::from_rgba_unmultiplied(16, 185, 129, 30)
                                        } else if is_hovered {
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 10)
                                        } else {
                                            Color32::TRANSPARENT
                                        };

                                        ui.painter().rect_filled(rect, Rounding::same(6.0), bg_color);

                                        if is_current {
                                            let accent_rect = Rect::from_min_max(
                                                Pos2::new(rect.left(), rect.top() + 6.0),
                                                Pos2::new(rect.left() + 3.0, rect.bottom() - 6.0),
                                            );
                                            ui.painter().rect_filled(accent_rect, Rounding::same(1.5), Color32::from_rgb(16, 185, 129));
                                        }

                                        // 12px horizontal internal padding
                                        let content_rect = rect.shrink2(Vec2::new(12.0, 4.0));
                                        #[allow(deprecated)]
                                        ui.allocate_ui_at_rect(content_rect, |row_ui| {
                                            row_ui.with_layout(Layout::left_to_right(Align::Center), |row_ui| {
                                                // 1. Index or Play glyph (cleanly indented)
                                                if is_current {
                                                    row_ui.label(RichText::new("▶").color(Color32::from_rgb(16, 185, 129)).strong().size(12.0));
                                                } else {
                                                    row_ui.label(RichText::new(format!("{:02}", idx + 1)).monospace().size(11.5).color(Color32::from_rgb(113, 113, 122)));
                                                }

                                                row_ui.add_space(12.0);

                                                // 2. Title & Decluttered Artist
                                                let middle_w = (content_rect.width() - 95.0).max(100.0);
                                                row_ui.allocate_ui_with_layout(
                                                    Vec2::new(middle_w, content_rect.height()),
                                                    Layout::top_down(Align::Min),
                                                    |ui| {
                                                        ui.add_space(2.0);
                                                        let clean_title = truncate_str(song.display_title(), 36);
                                                        let title_color = if is_current { Color32::from_rgb(52, 211, 153) } else { Color32::from_rgb(244, 244, 245) };
                                                        ui.label(RichText::new(clean_title).strong().size(13.0).color(title_color));

                                                        let clean_artist = truncate_str(song.display_artist(), 32);
                                                        ui.label(RichText::new(clean_artist).size(11.0).color(Color32::from_rgb(113, 113, 122)));
                                                    },
                                                );

                                                // 3. Right: Monospace Duration and Hover Delete Button
                                                row_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                    if is_hovered {
                                                        if ui.button(RichText::new("×").size(14.0).strong().color(Color32::from_rgb(239, 68, 68))).on_hover_text("Remove from queue").clicked() {
                                                            song_to_delete = Some(song.id);
                                                        }
                                                    }
                                                    ui.label(
                                                        RichText::new(song.format_duration())
                                                            .size(11.0)
                                                            .monospace()
                                                            .color(Color32::from_rgb(113, 113, 122)),
                                                    );
                                                });
                                            });
                                        });

                                        if response.clicked() {
                                            song_to_play = Some(song.id);
                                        }

                                        if is_current && self.scroll_to_playing {
                                            response.scroll_to_me(Some(Align::Center));
                                            self.scroll_to_playing = false;
                                        }

                                        ui.add_space(2.0);
                                    }
                                });

                                if let Some(id) = song_to_play {
                                    self.mpd.send(MpdCommand::PlayId(id));
                                }
                                if let Some(id) = song_to_delete {
                                    self.mpd.send(MpdCommand::DeleteId(id));
                                }
                            }
                        });
                },
            );
        });
    }

    fn render_visualizer(&self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), egui::Sense::hover());
        let center_y = rect.center().y;

        if self.visualizer_mode == VisualizerMode::Spectrum {
            let bar_count = self.vis_bars.len().max(1);
            let gap = 3.0;
            let bar_w = ((rect.width() - (gap * (bar_count as f32 - 1.0))) / bar_count as f32).max(2.0);

            for i in 0..bar_count {
                let x = rect.left() + i as f32 * (bar_w + gap);
                let amp = (self.vis_bars[i] * (rect.height() * 0.85)).clamp(3.0, rect.height());
                let half_h = amp * 0.5;

                let bar_rect = Rect::from_min_max(
                    Pos2::new(x, center_y - half_h),
                    Pos2::new(x + bar_w, center_y + half_h),
                );

                ui.painter().rect_filled(
                    bar_rect,
                    Rounding::same(bar_w * 0.5),
                    Color32::from_rgba_unmultiplied(16, 185, 129, 190),
                );
            }
        } else if self.visualizer_mode == VisualizerMode::Waveform {
            // Clean floating luminous dual-mirrored oscilloscope wave (zero solid polygon bottom fill)
            let points_count = 64;
            let mut points: Vec<Pos2> = Vec::with_capacity(points_count);
            let mut points_mirror: Vec<Pos2> = Vec::with_capacity(points_count);
            let time = ui.input(|i| i.time) as f32;
            let is_playing = self.status.state == PlayState::Play;
            let max_idx = self.vis_bars.len().saturating_sub(1);

            for i in 0..points_count {
                let pct = i as f32 / (points_count - 1) as f32;
                let x = rect.left() + pct * rect.width();
                let bar_idx = if max_idx > 0 { ((pct * max_idx as f32) as usize).min(max_idx) } else { 0 };
                let dyn_amp = if !self.vis_bars.is_empty() { self.vis_bars[bar_idx] * (rect.height() * 0.40) } else { 0.0 };
                let ambient_amp = if is_playing { 3.5 } else { 2.0 };
                let amp = dyn_amp + ambient_amp;

                let wave1 = (pct * 10.0 - time * 3.5).sin();
                let wave2 = (pct * 20.0 + time * 5.0).sin() * 0.35;
                let offset = (wave1 + wave2) * amp;
                let y = (center_y + offset).clamp(rect.top() + 2.0, rect.bottom() - 2.0);
                let y_mirror = (center_y - offset).clamp(rect.top() + 2.0, rect.bottom() - 2.0);
                points.push(Pos2::new(x, y));
                points_mirror.push(Pos2::new(x, y_mirror));
            }

            // Outer soft glow passes
            for window in points.windows(2) {
                ui.painter().line_segment([window[0], window[1]], Stroke::new(4.0_f32, Color32::from_rgba_unmultiplied(16, 185, 129, 45)));
            }
            for window in points_mirror.windows(2) {
                ui.painter().line_segment([window[0], window[1]], Stroke::new(4.0_f32, Color32::from_rgba_unmultiplied(16, 185, 129, 45)));
            }

            // Sharp neon lines
            for window in points.windows(2) {
                ui.painter().line_segment([window[0], window[1]], Stroke::new(2.0_f32, Color32::from_rgb(52, 211, 153)));
            }
            for window in points_mirror.windows(2) {
                ui.painter().line_segment([window[0], window[1]], Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(52, 211, 153, 160)));
            }
        }
    }

    fn render_artists(&mut self, ui: &mut egui::Ui) {
        let avail_h = ui.available_height();
        let gap = 14.0;
        let col_w = ((ui.available_width() - (gap * 2.0) - 6.0) / 3.0).max(180.0);

        ui.spacing_mut().item_spacing.x = gap;

        let mut artist_to_select: Option<String> = None;
        let mut album_to_select: Option<String> = None;
        let mut track_to_add: Option<String> = None;

        ui.horizontal(|ui| {
            // COLUMN 1: ARTISTS
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, avail_h),
                Layout::top_down(Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(18, 18, 22))
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 34)))
                        .inner_margin(egui::Margin::same(16.0))
                        .show(ui, |ui| {
                            ui.set_width(col_w - 32.0);
                            ui.set_height(avail_h - 40.0);

                            ui.label(RichText::new("Artists").size(16.0).strong().color(Color32::from_rgb(244, 244, 245)));
                            ui.add_space(10.0);

                            // Framed Search Box
                            egui::Frame::none()
                                .fill(Color32::from_rgb(12, 12, 15))
                                .rounding(Rounding::same(6.0))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(39, 39, 46)))
                                .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                                .show(ui, |ui| {
                                    ui.add_sized(
                                        Vec2::new(ui.available_width(), 18.0),
                                        egui::TextEdit::singleline(&mut self.artist_filter)
                                            .hint_text("Search artists...")
                                            .frame(false),
                                    );
                                });

                            ui.add_space(10.0);

                            egui::ScrollArea::vertical().id_salt("artists_scroll").auto_shrink([false, false]).show(ui, |ui| {
                                for artist in &self.artists {
                                    if !self.artist_filter.is_empty()
                                        && !artist.to_lowercase().contains(&self.artist_filter.to_lowercase())
                                    {
                                        continue;
                                    }
                                    let selected = self.selected_artist.as_deref() == Some(artist.as_str());
                                    let (row_rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 32.0),
                                        egui::Sense::click(),
                                    );
                                    if selected || resp.hovered() {
                                        let bg = if selected {
                                            Color32::from_rgba_unmultiplied(16, 185, 129, 30)
                                        } else {
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 8)
                                        };
                                        ui.painter().rect_filled(row_rect, Rounding::same(6.0), bg);
                                    }
                                    let fg = if selected {
                                        Color32::from_rgb(52, 211, 153)
                                    } else {
                                        Color32::from_rgb(228, 228, 231)
                                    };
                                    ui.painter().text(
                                        Pos2::new(row_rect.left() + 10.0, row_rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        truncate_str(artist, 30),
                                        egui::FontId::proportional(13.0),
                                        fg,
                                    );
                                    if resp.clicked() {
                                        artist_to_select = Some(artist.clone());
                                    }
                                    ui.add_space(2.0);
                                }
                            });
                        });
                },
            );

            // COLUMN 2: ALBUMS
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, avail_h),
                Layout::top_down(Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(18, 18, 22))
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 34)))
                        .inner_margin(egui::Margin::same(16.0))
                        .show(ui, |ui| {
                            ui.set_width(col_w - 32.0);
                            ui.set_height(avail_h - 40.0);

                            let artist_title = self.selected_artist.as_deref().unwrap_or("Select an Artist");
                            ui.label(RichText::new(format!("Albums ({})", self.artist_albums.len())).size(16.0).strong().color(Color32::from_rgb(244, 244, 245)));
                            ui.label(RichText::new(artist_title).size(11.5).color(Color32::from_rgb(113, 113, 122)));
                            ui.add_space(10.0);

                            egui::ScrollArea::vertical().id_salt("albums_scroll").auto_shrink([false, false]).show(ui, |ui| {
                                if self.artist_albums.is_empty() {
                                    ui.label(RichText::new("No albums to display").weak().size(12.0));
                                } else {
                                    for album in &self.artist_albums {
                                        let selected = self.selected_album.as_deref() == Some(album.as_str());
                                        let (row_rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 32.0),
                                            egui::Sense::click(),
                                        );
                                        if selected || resp.hovered() {
                                            let bg = if selected {
                                                Color32::from_rgba_unmultiplied(16, 185, 129, 30)
                                            } else {
                                                Color32::from_rgba_unmultiplied(255, 255, 255, 8)
                                            };
                                            ui.painter().rect_filled(row_rect, Rounding::same(6.0), bg);
                                        }
                                        let fg = if selected {
                                            Color32::from_rgb(52, 211, 153)
                                        } else {
                                            Color32::from_rgb(228, 228, 231)
                                        };
                                        ui.painter().text(
                                            Pos2::new(row_rect.left() + 10.0, row_rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            truncate_str(album, 30),
                                            egui::FontId::proportional(13.0),
                                            fg,
                                        );
                                        if resp.clicked() {
                                            album_to_select = Some(album.clone());
                                        }
                                        ui.add_space(2.0);
                                    }
                                }
                            });
                        });
                },
            );

            // COLUMN 3: ALBUM TRACKS
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, avail_h),
                Layout::top_down(Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(18, 18, 22))
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 34)))
                        .inner_margin(egui::Margin::same(16.0))
                        .show(ui, |ui| {
                            ui.set_width(col_w - 32.0);
                            ui.set_height(avail_h - 40.0);

                            let album_title = self.selected_album.as_deref().unwrap_or("Select an Album");
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Album Tracks").size(16.0).strong().color(Color32::from_rgb(244, 244, 245)));
                                    ui.label(RichText::new(album_title).size(11.5).color(Color32::from_rgb(113, 113, 122)));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if !self.album_tracks.is_empty() && pill_text_button(ui, "+ Add Album", Vec2::new(82.0, 24.0), "Add entire album to queue").clicked() {
                                        for track in &self.album_tracks {
                                            self.mpd.send(MpdCommand::Add(track.file.clone()));
                                        }
                                    }
                                });
                            });

                            ui.add_space(10.0);

                            egui::ScrollArea::vertical().id_salt("tracks_scroll").auto_shrink([false, false]).show(ui, |ui| {
                                if self.album_tracks.is_empty() {
                                    ui.label(RichText::new("No tracks loaded").weak().size(12.0));
                                } else {
                                    for track in &self.album_tracks {
                                        let (row_rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 32.0),
                                            egui::Sense::click(),
                                        );
                                        let add_btn_rect = Rect::from_center_size(
                                            Pos2::new(row_rect.right() - 20.0, row_rect.center().y),
                                            Vec2::new(24.0, 20.0),
                                        );
                                        let add_hovered = ui.rect_contains_pointer(add_btn_rect);

                                        if resp.hovered() && !add_hovered {
                                            ui.painter().rect_filled(row_rect, Rounding::same(6.0), Color32::from_rgba_unmultiplied(255, 255, 255, 8));
                                        }

                                        let num_str = if track.track.is_empty() { "•".to_string() } else { track.track.clone() };
                                        ui.painter().text(
                                            Pos2::new(row_rect.left() + 8.0, row_rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            num_str,
                                            egui::FontId::monospace(11.0),
                                            Color32::from_rgb(113, 113, 122),
                                        );

                                        ui.painter().text(
                                            Pos2::new(row_rect.left() + 32.0, row_rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            truncate_str(track.display_title(), 26),
                                            egui::FontId::proportional(12.5),
                                            Color32::from_rgb(228, 228, 231),
                                        );

                                        // Duration
                                        ui.painter().text(
                                            Pos2::new(row_rect.right() - 40.0, row_rect.center().y),
                                            egui::Align2::RIGHT_CENTER,
                                            track.format_duration(),
                                            egui::FontId::monospace(11.0),
                                            Color32::from_rgb(113, 113, 122),
                                        );

                                        // Add "+" button
                                        let btn_bg = if add_hovered { Color32::from_rgb(16, 185, 129) } else { Color32::from_rgb(28, 28, 34) };
                                        let btn_fg = if add_hovered { Color32::BLACK } else { Color32::from_rgb(212, 212, 216) };
                                        ui.painter().rect_filled(add_btn_rect, Rounding::same(4.0), btn_bg);
                                        ui.painter().text(add_btn_rect.center(), egui::Align2::CENTER_CENTER, "+", egui::FontId::proportional(12.0), btn_fg);

                                        if resp.clicked() {
                                            track_to_add = Some(track.file.clone());
                                        }
                                        ui.add_space(2.0);
                                    }
                                }
                            });
                        });
                },
            );
        });

        if let Some(artist) = artist_to_select {
            self.selected_artist = Some(artist.clone());
            self.selected_album = None;
            self.album_tracks.clear();
            self.mpd.send(MpdCommand::ListAlbums(artist));
        }

        if let Some(album) = album_to_select {
            self.selected_album = Some(album.clone());
            self.mpd.send(MpdCommand::ListAlbumTracks(album));
        }

        if let Some(file) = track_to_add {
            self.mpd.send(MpdCommand::Add(file));
        }
    }

    fn render_albums(&mut self, ui: &mut egui::Ui) {
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();
        let gap = 16.0;
        let left_w = (avail_w * 0.38).clamp(280.0, 420.0);
        let right_w = (avail_w - left_w - gap).max(300.0);

        let mut album_to_select: Option<String> = None;
        let mut track_to_add: Option<String> = None;
        let mut play_album_tracks: Option<Vec<String>> = None;
        let mut add_all_album_tracks: Option<Vec<String>> = None;

        ui.horizontal(|ui| {
            // LEFT COLUMN: All Albums List Card
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, avail_h),
                Layout::top_down(Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(18, 18, 22))
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 34)))
                        .inner_margin(egui::Margin::same(16.0))
                        .show(ui, |ui| {
                            let inner_w = left_w - 32.0;
                            ui.set_width(inner_w);
                            ui.set_max_width(inner_w);
                            ui.set_height(avail_h - 32.0);

                            // Header
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Albums").size(16.0).strong().color(Color32::from_rgb(244, 244, 245)));
                                    let count_str = format!("{} albums in library", self.all_albums.len());
                                    ui.label(RichText::new(count_str).size(11.0).color(Color32::from_rgb(113, 113, 122)));
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if pill_text_button(ui, "Refresh", Vec2::new(60.0, 24.0), "Fetch all albums").clicked() {
                                        self.mpd.send(MpdCommand::ListAllAlbums);
                                    }
                                });
                            });

                            ui.add_space(10.0);

                            // Recessed Search Input: #0C0C0F with 1px #27272A border
                            egui::Frame::none()
                                .fill(Color32::from_rgb(12, 12, 15))
                                .rounding(Rounding::same(6.0))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(39, 39, 42)))
                                .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("🔍").size(11.0).color(Color32::from_rgb(113, 113, 122)));
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.all_albums_filter)
                                                .desired_width(ui.available_width())
                                                .hint_text("Search albums...")
                                                .text_color(Color32::WHITE)
                                                .frame(false),
                                        );
                                    });
                                });

                            ui.add_space(10.0);

                            // All Albums Scroll Area
                            egui::ScrollArea::vertical().id_salt("all_albums_scroll").auto_shrink([false, false]).show(ui, |ui| {
                                if self.all_albums.is_empty() {
                                    ui.add_space(20.0);
                                    ui.label(RichText::new("No albums loaded").weak().size(12.0));
                                } else {
                                    let filter = self.all_albums_filter.trim().to_lowercase();
                                    for album in &self.all_albums {
                                        if !filter.is_empty() && !album.to_lowercase().contains(&filter) {
                                            continue;
                                        }

                                        let is_selected = self.selected_standalone_album.as_deref() == Some(album.as_str());
                                        let (row_rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 36.0),
                                            egui::Sense::click(),
                                        );

                                        let row_bg = if is_selected {
                                            Color32::from_rgba_unmultiplied(16, 185, 129, 30)
                                        } else if resp.hovered() {
                                            Color32::from_rgb(34, 34, 40)
                                        } else {
                                            Color32::from_rgb(24, 24, 27)
                                        };
                                        ui.painter().rect_filled(row_rect, Rounding::same(6.0), row_bg);

                                        // Left indicator when selected
                                        if is_selected {
                                            let bar = Rect::from_min_max(
                                                Pos2::new(row_rect.left() + 3.0, row_rect.top() + 8.0),
                                                Pos2::new(row_rect.left() + 5.5, row_rect.bottom() - 8.0),
                                            );
                                            ui.painter().rect_filled(bar, Rounding::same(1.0), Color32::from_rgb(16, 185, 129));
                                        }

                                        let text_col = if is_selected { Color32::from_rgb(52, 211, 153) } else if resp.hovered() { Color32::from_rgb(228, 228, 231) } else { Color32::from_rgb(161, 161, 170) };
                                        ui.painter().text(
                                            Pos2::new(row_rect.left() + 12.0, row_rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            truncate_str(album, 32),
                                            egui::FontId::proportional(13.0),
                                            text_col,
                                        );

                                        if resp.clicked() {
                                            album_to_select = Some(album.clone());
                                        }

                                        ui.add_space(2.0);
                                    }
                                }
                            });
                        });
                },
            );

            // RIGHT COLUMN: Selected Album Tracks & Playback Controls
            ui.allocate_ui_with_layout(
                Vec2::new(right_w, avail_h),
                Layout::top_down(Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(18, 18, 22))
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 34)))
                        .inner_margin(egui::Margin::same(20.0))
                        .show(ui, |ui| {
                            let inner_w = right_w - 40.0;
                            ui.set_width(inner_w);
                            ui.set_max_width(inner_w);
                            ui.set_height(avail_h - 40.0);

                            if let Some(ref album_title) = self.selected_standalone_album {
                                let total_secs: f64 = self.standalone_album_tracks.iter().map(|s| s.duration).sum();
                                let artist_name = self.standalone_album_tracks.first().map(|s| s.display_artist()).unwrap_or("Various Artists");

                                // Header Banner
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(album_title).size(18.0).strong().color(Color32::WHITE));
                                        let meta = format!("{} • {} track{} • {}", artist_name, self.standalone_album_tracks.len(), if self.standalone_album_tracks.len() == 1 { "" } else { "s" }, format_time(total_secs));
                                        ui.label(RichText::new(meta).size(11.5).color(Color32::from_rgb(148, 163, 184)));
                                    });

                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if !self.standalone_album_tracks.is_empty() {
                                            if pill_text_button(ui, "+ Queue All", Vec2::new(82.0, 26.0), "Append all album tracks to queue").clicked() {
                                                add_all_album_tracks = Some(self.standalone_album_tracks.iter().map(|t| t.file.clone()).collect());
                                            }

                                            // Play Album emerald pill
                                            let (play_rect, play_resp) = ui.allocate_exact_size(Vec2::new(96.0, 26.0), egui::Sense::click());
                                            let play_bg = if play_resp.is_pointer_button_down_on() {
                                                Color32::from_rgb(13, 148, 103)
                                            } else if play_resp.hovered() {
                                                Color32::from_rgb(16, 185, 129)
                                            } else {
                                                Color32::from_rgba_unmultiplied(16, 185, 129, 35)
                                            };
                                            ui.painter().rect_filled(play_rect, Rounding::same(6.0), play_bg);
                                            let play_fg = if play_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(16, 185, 129) };
                                            ui.painter().text(play_rect.center(), egui::Align2::CENTER_CENTER, "▶ Play Album", egui::FontId::proportional(11.5), play_fg);
                                            if play_resp.clicked() {
                                                play_album_tracks = Some(self.standalone_album_tracks.iter().map(|t| t.file.clone()).collect());
                                            }
                                        }
                                    });
                                });

                                ui.add_space(14.0);
                                ui.separator();
                                ui.add_space(10.0);

                                // Track Listing
                                egui::ScrollArea::vertical().id_salt("standalone_album_tracks_scroll").show(ui, |ui| {
                                    if self.standalone_album_tracks.is_empty() {
                                        ui.add_space(20.0);
                                        ui.label(RichText::new("Loading tracks...").weak().size(12.0));
                                    } else {
                                        for track in &self.standalone_album_tracks {
                                            let (row_rect, resp) = ui.allocate_exact_size(
                                                Vec2::new(ui.available_width(), 36.0),
                                                egui::Sense::click(),
                                            );
                                            let add_btn_rect = Rect::from_center_size(
                                                Pos2::new(row_rect.right() - 20.0, row_rect.center().y),
                                                Vec2::new(26.0, 22.0),
                                            );
                                            let add_hovered = ui.rect_contains_pointer(add_btn_rect);

                                            if resp.hovered() && !add_hovered {
                                                ui.painter().rect_filled(row_rect, Rounding::same(6.0), Color32::from_rgba_unmultiplied(255, 255, 255, 8));
                                            }

                                            let num_str = if track.track.is_empty() { "•".to_string() } else { track.track.clone() };
                                            ui.painter().text(
                                                Pos2::new(row_rect.left() + 10.0, row_rect.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                num_str,
                                                egui::FontId::monospace(11.5),
                                                Color32::from_rgb(113, 113, 122),
                                            );

                                            ui.painter().text(
                                                Pos2::new(row_rect.left() + 40.0, row_rect.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                truncate_str(track.display_title(), 36),
                                                egui::FontId::proportional(13.0),
                                                Color32::from_rgb(240, 240, 245),
                                            );

                                            // Duration
                                            ui.painter().text(
                                                Pos2::new(row_rect.right() - 44.0, row_rect.center().y),
                                                egui::Align2::RIGHT_CENTER,
                                                track.format_duration(),
                                                egui::FontId::monospace(11.0),
                                                Color32::from_rgb(113, 113, 122),
                                            );

                                            // Add "+" button
                                            let btn_bg = if add_hovered { Color32::from_rgb(16, 185, 129) } else { Color32::from_rgb(28, 28, 34) };
                                            let btn_fg = if add_hovered { Color32::BLACK } else { Color32::from_rgb(212, 212, 216) };
                                            ui.painter().rect_filled(add_btn_rect, Rounding::same(4.0), btn_bg);
                                            ui.painter().text(add_btn_rect.center(), egui::Align2::CENTER_CENTER, "+", egui::FontId::proportional(12.0), btn_fg);

                                            if resp.clicked() {
                                                track_to_add = Some(track.file.clone());
                                            }
                                            ui.add_space(2.0);
                                        }
                                    }
                                });
                            } else {
                                ui.vertical_centered(|ui| {
                                    ui.add_space(60.0);
                                    ui.label(RichText::new("No Album Selected").size(15.0).strong().color(Color32::from_rgb(161, 161, 170)));
                                    ui.add_space(6.0);
                                    ui.label(RichText::new("Select an album from the list on the left to browse its tracks and play.").size(12.0).color(Color32::from_rgb(113, 113, 122)));
                                });
                            }
                        });
                },
            );
        });

        if let Some(album) = album_to_select {
            self.selected_standalone_album = Some(album.clone());
            self.standalone_album_tracks.clear();
            self.mpd.send(MpdCommand::ListAlbumTracks(album));
        }

        if let Some(file) = track_to_add {
            self.mpd.send(MpdCommand::Add(file));
        }

        if let Some(files) = add_all_album_tracks {
            for f in files {
                self.mpd.send(MpdCommand::Add(f));
            }
        }

        if let Some(files) = play_album_tracks {
            self.mpd.send(MpdCommand::ClearQueue);
            for f in files {
                self.mpd.send(MpdCommand::Add(f));
            }
            self.mpd.send(MpdCommand::Play);
        }
    }

    fn render_playlists(&mut self, ui: &mut egui::Ui) {
        let total_h = ui.available_height();
        egui::Frame::none()
            .fill(Color32::from_rgb(18, 18, 22))
            .rounding(Rounding::same(10.0))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 34)))
            .inner_margin(egui::Margin::same(20.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(total_h - 40.0);

                // Header
                ui.horizontal(|ui| {
                    let (badge_rect, _) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), egui::Sense::hover());
                    ui.painter().rect_filled(badge_rect, Rounding::same(6.0), Color32::from_rgba_unmultiplied(16, 185, 129, 25));
                    ui.painter().text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "📋",
                        egui::FontId::proportional(14.0),
                        Color32::from_rgb(16, 185, 129),
                    );

                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Stored Playlists").strong().size(16.0).color(Color32::from_rgb(240, 240, 245)));
                        let subtitle = format!("{} saved playlist{}", self.server_playlists.len(), if self.server_playlists.len() == 1 { "" } else { "s" });
                        ui.label(RichText::new(subtitle).size(11.0).color(Color32::from_rgb(113, 113, 122)));
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if pill_text_button(ui, "Refresh", Vec2::new(62.0, 26.0), "Refresh playlists from server").clicked() {
                            self.mpd.send(MpdCommand::ListPlaylists);
                        }
                    });
                });

                ui.add_space(14.0);

                // Save Queue Section: Recessed #0C0C0F Box with 38.0px height & horizontal_centered
                let mut save_playlist = false;
                egui::Frame::none()
                    .fill(Color32::from_rgb(12, 12, 15))
                    .rounding(Rounding::same(8.0))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(39, 39, 42)))
                    .inner_margin(egui::Margin::symmetric(12.0, 4.0))
                    .show(ui, |ui| {
                        ui.set_height(38.0);
                        ui.horizontal_centered(|ui| {
                            ui.label(RichText::new("Save Queue As:").size(12.0).color(Color32::from_rgb(148, 163, 184)));
                            let avail = (ui.available_width() - 80.0).max(120.0);
                            let text_edit = egui::TextEdit::singleline(&mut self.new_playlist_name)
                                .desired_width(avail)
                                .hint_text("Enter new playlist name...")
                                .text_color(Color32::WHITE)
                                .frame(false);
                            let resp = ui.add(text_edit);
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                save_playlist = true;
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if pill_text_button(ui, "Save", Vec2::new(60.0, 24.0), "Save current queue").clicked() {
                                    save_playlist = true;
                                }
                            });
                        });
                    });

                if save_playlist && !self.new_playlist_name.trim().is_empty() {
                    self.mpd.send(MpdCommand::SavePlaylist(self.new_playlist_name.trim().to_string()));
                    self.new_playlist_name.clear();
                }

                ui.add_space(14.0);

                // Playlists List
                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        if self.server_playlists.is_empty() {
                            ui.add_space(40.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new("No stored playlists found on server").size(13.0).color(Color32::from_rgb(113, 113, 122)));
                                ui.add_space(4.0);
                                ui.label(RichText::new("Save your current queue using the input above to create one.").size(11.0).color(Color32::from_rgb(82, 82, 91)));
                            });
                        } else {
                            let mut pl_to_delete: Option<String> = None;
                            let mut pl_to_play: Option<String> = None;
                            let mut pl_to_append: Option<String> = None;

                            for pl in &self.server_playlists {
                                let row_h = 36.0;
                                let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), egui::Sense::hover());
                                let is_hovered = row_resp.hovered();

                                let bg = if is_hovered {
                                    Color32::from_rgb(34, 34, 40)
                                } else {
                                    Color32::from_rgb(24, 24, 27)
                                };
                                ui.painter().rect_filled(row_rect, Rounding::same(6.0), bg);

                                let content_rect = row_rect.shrink(6.0);
                                #[allow(deprecated)]
                                ui.allocate_ui_at_rect(content_rect, |row_ui| {
                                    row_ui.horizontal(|row_ui| {
                                        let (icon_rect, _) = row_ui.allocate_exact_size(Vec2::new(18.0, 18.0), egui::Sense::hover());
                                        row_ui.painter().text(
                                            icon_rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "🎵",
                                            egui::FontId::proportional(12.0),
                                            Color32::from_rgb(16, 185, 129),
                                        );

                                        row_ui.add_space(6.0);
                                        row_ui.label(RichText::new(pl).size(13.0).strong().color(Color32::WHITE));

                                        row_ui.with_layout(Layout::right_to_left(Align::Center), |row_ui| {
                                            if pill_text_button(row_ui, "Delete", Vec2::new(54.0, 24.0), "Delete playlist").clicked() {
                                                pl_to_delete = Some(pl.clone());
                                            }

                                            if pill_text_button(row_ui, "+ Append", Vec2::new(66.0, 24.0), "Append tracks to queue").clicked() {
                                                pl_to_append = Some(pl.clone());
                                            }

                                            // Load & Play pill with emerald accent
                                            let (btn_rect, btn_resp) = row_ui.allocate_exact_size(Vec2::new(82.0, 24.0), egui::Sense::click());
                                            let btn_bg = if btn_resp.is_pointer_button_down_on() {
                                                Color32::from_rgb(13, 148, 103)
                                            } else if btn_resp.hovered() {
                                                Color32::from_rgb(16, 185, 129)
                                            } else {
                                                Color32::from_rgba_unmultiplied(16, 185, 129, 35)
                                            };
                                            row_ui.painter().rect_filled(btn_rect, Rounding::same(6.0), btn_bg);
                                            let btn_fg = if btn_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(16, 185, 129) };
                                            row_ui.painter().text(btn_rect.center(), egui::Align2::CENTER_CENTER, "▶ Play", egui::FontId::proportional(11.0), btn_fg);
                                            if btn_resp.clicked() {
                                                pl_to_play = Some(pl.clone());
                                            }
                                        });
                                    });
                                });

                                ui.add_space(4.0);
                            }

                            if let Some(pl) = pl_to_delete {
                                self.mpd.send(MpdCommand::DeletePlaylist(pl));
                            }
                            if let Some(pl) = pl_to_append {
                                self.mpd.send(MpdCommand::LoadPlaylist(pl));
                            }
                            if let Some(pl) = pl_to_play {
                                self.mpd.send(MpdCommand::ClearQueue);
                                self.mpd.send(MpdCommand::LoadPlaylist(pl));
                                self.mpd.send(MpdCommand::Play);
                            }
                        }
                    });
            });
    }

    fn render_library(&mut self, ui: &mut egui::Ui) {
        egui::Frame::none()
            .fill(Color32::from_rgb(18, 18, 22))
            .rounding(Rounding::same(10.0))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 34)))
            .inner_margin(egui::Margin::same(20.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new("File System Browser").color(Color32::from_rgb(244, 244, 245)).size(17.0).strong());
                    ui.add_space(10.0);

                    if self.dir_loading {
                        ui.spinner();
                        ui.label(RichText::new("Loading directory...").small().color(Color32::from_rgb(148, 163, 184)));
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if pill_text_button(ui, "Refresh", Vec2::new(64.0, 26.0), "Refresh folder").clicked() {
                            self.mpd.send(MpdCommand::ListDirectory(self.current_path.clone()));
                            self.dir_loading = true;
                        }
                        if !self.current_path.is_empty() && pill_text_button(ui, "+ Add Folder to Queue", Vec2::new(150.0, 26.0), "Add entire directory to playback queue").clicked() {
                            self.mpd.send(MpdCommand::Add(self.current_path.clone()));
                        }
                    });
                });

                ui.add_space(8.0);

                // Breadcrumbs Navigation Bar
                ui.horizontal(|ui| {
                    if pill_text_button(ui, "Root", Vec2::new(44.0, 24.0), "Return to root").clicked() {
                        self.navigate_to_path(String::new());
                    }

                    let mut accumulated = String::new();
                    let breadcrumbs = self.path_breadcrumbs.clone();
                    for crumb in breadcrumbs {
                        ui.label(RichText::new("/").color(Color32::from_rgb(100, 116, 139)));
                        if !accumulated.is_empty() {
                            accumulated.push('/');
                        }
                        accumulated.push_str(&crumb);
                        let target_path = accumulated.clone();

                        let crumb_w = (crumb.len() as f32 * 7.5 + 16.0).max(36.0);
                        if pill_text_button(ui, &crumb, Vec2::new(crumb_w, 24.0), "Navigate to folder").clicked() {
                            self.navigate_to_path(target_path);
                        }
                    }
                });

                ui.add_space(10.0);

                egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;

                    if self.dir_entries.is_empty() && !self.dir_loading {
                        ui.vertical_centered(|ui| {
                            ui.add_space(40.0);
                            ui.label(RichText::new("Folder is empty").color(Color32::GRAY));
                        });
                        return;
                    }

                    let mut navigate_to: Option<String> = None;
                    let mut path_to_add: Option<String> = None;

                    if !self.current_path.is_empty() {
                        let parent_path = if let Some(idx) = self.current_path.rfind('/') {
                            self.current_path[..idx].to_string()
                        } else {
                            String::new()
                        };

                        let (row_rect, row_resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 36.0),
                            egui::Sense::click(),
                        );
                        if row_resp.hovered() {
                            ui.painter().rect_filled(row_rect, Rounding::same(6.0), Color32::from_rgba_unmultiplied(255, 255, 255, 8));
                        }
                        ui.painter().text(
                            Pos2::new(row_rect.left() + 14.0, row_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            "📁 ↩  .. (Parent Directory)",
                            egui::FontId::proportional(13.0),
                            Color32::from_rgb(161, 161, 170),
                        );
                        if row_resp.clicked() {
                            navigate_to = Some(parent_path);
                        }
                    }

                    for entry in &self.dir_entries {
                        match entry {
                            MpdDirectoryEntry::Directory(dir_path) => {
                                let folder_name = dir_path.rsplit('/').next().unwrap_or(dir_path);
                                let (row_rect, row_resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 36.0),
                                    egui::Sense::click(),
                                );

                                let add_rect = Rect::from_center_size(
                                    Pos2::new(row_rect.right() - 38.0, row_rect.center().y),
                                    Vec2::new(52.0, 24.0),
                                );
                                let add_hovered = ui.rect_contains_pointer(add_rect);

                                let row_bg = if row_resp.hovered() && !add_hovered {
                                    Color32::from_rgb(34, 34, 40)
                                } else {
                                    Color32::from_rgb(24, 24, 27)
                                };
                                ui.painter().rect_filled(row_rect, Rounding::same(6.0), row_bg);

                                ui.painter().text(
                                    Pos2::new(row_rect.left() + 14.0, row_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    "📁",
                                    egui::FontId::proportional(13.5),
                                    Color32::from_rgb(16, 185, 129),
                                );
                                ui.painter().text(
                                    Pos2::new(row_rect.left() + 38.0, row_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    folder_name,
                                    egui::FontId::proportional(13.0),
                                    Color32::from_rgb(244, 244, 245),
                                );

                                let add_bg = if add_hovered { Color32::from_rgb(16, 185, 129) } else { Color32::from_rgb(32, 32, 38) };
                                let add_fg = if add_hovered { Color32::BLACK } else { Color32::from_rgb(212, 212, 216) };
                                ui.painter().rect_filled(add_rect, Rounding::same(5.0), add_bg);
                                ui.painter().text(
                                    add_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "+ Add",
                                    egui::FontId::proportional(11.5),
                                    add_fg,
                                );

                                if row_resp.clicked() {
                                    if add_hovered {
                                        path_to_add = Some(dir_path.clone());
                                    } else {
                                        navigate_to = Some(dir_path.clone());
                                    }
                                }
                            }
                            MpdDirectoryEntry::File(song) => {
                                let (row_rect, row_resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 36.0),
                                    egui::Sense::click(),
                                );

                                let add_rect = Rect::from_center_size(
                                    Pos2::new(row_rect.right() - 38.0, row_rect.center().y),
                                    Vec2::new(52.0, 24.0),
                                );
                                let add_hovered = ui.rect_contains_pointer(add_rect);

                                let row_bg = if row_resp.hovered() && !add_hovered {
                                    Color32::from_rgb(34, 34, 40)
                                } else {
                                    Color32::from_rgb(24, 24, 27)
                                };
                                ui.painter().rect_filled(row_rect, Rounding::same(6.0), row_bg);

                                ui.painter().text(
                                    Pos2::new(row_rect.left() + 14.0, row_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    "♪",
                                    egui::FontId::proportional(13.5),
                                    Color32::from_rgb(56, 189, 248),
                                );

                                let text_label = if !song.artist.is_empty() {
                                    format!("{} — {}", song.display_title(), song.display_artist())
                                } else {
                                    song.display_title().to_string()
                                };
                                ui.painter().text(
                                    Pos2::new(row_rect.left() + 38.0, row_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    truncate_str(&text_label, 50),
                                    egui::FontId::proportional(13.0),
                                    Color32::from_rgb(244, 244, 245),
                                );

                                if song.duration > 0.0 {
                                    ui.painter().text(
                                        Pos2::new(row_rect.right() - 74.0, row_rect.center().y),
                                        egui::Align2::RIGHT_CENTER,
                                        song.format_duration(),
                                        egui::FontId::monospace(11.0),
                                        Color32::from_rgb(113, 113, 122),
                                    );
                                }

                                let add_bg = if add_hovered { Color32::from_rgb(16, 185, 129) } else { Color32::from_rgb(32, 32, 38) };
                                let add_fg = if add_hovered { Color32::BLACK } else { Color32::from_rgb(212, 212, 216) };
                                ui.painter().rect_filled(add_rect, Rounding::same(5.0), add_bg);
                                ui.painter().text(
                                    add_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "+ Add",
                                    egui::FontId::proportional(11.5),
                                    add_fg,
                                );

                                if row_resp.clicked() {
                                    path_to_add = Some(song.file.clone());
                                }
                            }
                            MpdDirectoryEntry::Playlist(pl) => {
                                let (row_rect, row_resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 38.0),
                                    egui::Sense::click(),
                                );

                                let load_rect = Rect::from_center_size(
                                    Pos2::new(row_rect.right() - 38.0, row_rect.center().y),
                                    Vec2::new(52.0, 24.0),
                                );
                                let load_hovered = ui.rect_contains_pointer(load_rect);

                                let row_bg = if row_resp.hovered() && !load_hovered {
                                    Color32::from_rgb(26, 26, 32)
                                } else {
                                    Color32::from_rgb(14, 14, 18)
                                };
                                ui.painter().rect_filled(row_rect, Rounding::same(6.0), row_bg);

                                ui.painter().text(
                                    Pos2::new(row_rect.left() + 14.0, row_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    "≡",
                                    egui::FontId::proportional(14.0),
                                    Color32::from_rgb(168, 85, 247),
                                );
                                ui.painter().text(
                                    Pos2::new(row_rect.left() + 38.0, row_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    pl,
                                    egui::FontId::proportional(13.0),
                                    Color32::from_rgb(244, 244, 245),
                                );

                                let load_bg = if load_hovered { Color32::from_rgb(168, 85, 247) } else { Color32::from_rgb(32, 32, 38) };
                                let load_fg = if load_hovered { Color32::WHITE } else { Color32::from_rgb(212, 212, 216) };
                                ui.painter().rect_filled(load_rect, Rounding::same(5.0), load_bg);
                                ui.painter().text(
                                    load_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "Load",
                                    egui::FontId::proportional(11.5),
                                    load_fg,
                                );

                                if row_resp.clicked() {
                                    path_to_add = Some(pl.clone());
                                }
                            }
                        }
                    }

                    if let Some(path) = navigate_to {
                        self.navigate_to_path(path);
                    }
                    if let Some(file) = path_to_add {
                        self.mpd.send(MpdCommand::Add(file));
                    }
                });
            });
    }

    fn render_search(&mut self, ui: &mut egui::Ui) {
        let total_h = ui.available_height();
        egui::Frame::none()
            .fill(Color32::from_rgb(18, 18, 22))
            .rounding(Rounding::same(10.0))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 34)))
            .inner_margin(egui::Margin::same(20.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(total_h - 40.0);

                // Header
                ui.horizontal(|ui| {
                    let (badge_rect, _) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), egui::Sense::hover());
                    ui.painter().rect_filled(badge_rect, Rounding::same(6.0), Color32::from_rgba_unmultiplied(16, 185, 129, 25));
                    ui.painter().text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "🔍",
                        egui::FontId::proportional(13.0),
                        Color32::from_rgb(16, 185, 129),
                    );

                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Search Music Database").strong().size(16.0).color(Color32::from_rgb(240, 240, 245)));
                        let subtitle = if self.search_results.is_empty() {
                            "Search across tracks, artists, and albums".to_string()
                        } else {
                            format!("Found {} result{}", self.search_results.len(), if self.search_results.len() == 1 { "" } else { "s" })
                        };
                        ui.label(RichText::new(subtitle).size(11.0).color(Color32::from_rgb(113, 113, 122)));
                    });
                });

                ui.add_space(14.0);

                // Recessed Search Input Bar: #0C0C0F with 1px #27272A border
                let mut do_search = false;
                egui::Frame::none()
                    .fill(Color32::from_rgb(12, 12, 15))
                    .rounding(Rounding::same(8.0))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(39, 39, 42)))
                    .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("🔍").size(12.0).color(Color32::from_rgb(113, 113, 122)));
                            let avail = (ui.available_width() - 80.0).max(120.0);
                            let text_edit = egui::TextEdit::singleline(&mut self.search_query)
                                .desired_width(avail)
                                .hint_text("Search title, artist, album, genre...")
                                .text_color(Color32::WHITE)
                                .frame(false);
                            let resp = ui.add(text_edit);
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                do_search = true;
                            }

                            if self.search_loading {
                                ui.spinner();
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if pill_text_button(ui, "Search", Vec2::new(64.0, 24.0), "Execute database search").clicked() {
                                    do_search = true;
                                }
                            });
                        });
                    });

                if do_search && !self.search_query.trim().is_empty() {
                    self.search_loading = true;
                    self.mpd.send(MpdCommand::Search(self.search_query.trim().to_string()));
                }

                ui.add_space(14.0);

                // Search Results List
                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        if self.search_results.is_empty() && !self.search_loading {
                            ui.add_space(40.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new("Enter a search term above and press Enter").size(13.0).color(Color32::from_rgb(113, 113, 122)));
                                ui.add_space(4.0);
                                ui.label(RichText::new("Query MPD tags for artists, track names, albums, and release years.").size(11.0).color(Color32::from_rgb(82, 82, 91)));
                            });
                            return;
                        }

                        let mut song_to_add: Option<String> = None;

                        for song in &self.search_results {
                            let row_h = 36.0;
                            let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), egui::Sense::hover());
                            let is_hovered = row_resp.hovered();

                            let bg = if is_hovered {
                                Color32::from_rgb(34, 34, 40)
                            } else {
                                Color32::from_rgb(24, 24, 27)
                            };
                            ui.painter().rect_filled(row_rect, Rounding::same(6.0), bg);

                            let content_rect = row_rect.shrink(6.0);
                            #[allow(deprecated)]
                            ui.allocate_ui_at_rect(content_rect, |row_ui| {
                                row_ui.horizontal(|row_ui| {
                                    let (icon_rect, _) = row_ui.allocate_exact_size(Vec2::new(18.0, 18.0), egui::Sense::hover());
                                    row_ui.painter().text(
                                        icon_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        "♪",
                                        egui::FontId::proportional(13.0),
                                        Color32::from_rgb(16, 185, 129),
                                    );

                                    row_ui.add_space(6.0);
                                    row_ui.vertical(|row_ui| {
                                        row_ui.label(RichText::new(song.display_title()).size(13.0).strong().color(Color32::WHITE));
                                        let meta = format!("{} • {} ({})", song.display_artist(), song.display_album(), song.date);
                                        row_ui.label(RichText::new(meta).size(11.0).color(Color32::from_rgb(148, 163, 184)));
                                    });

                                    row_ui.with_layout(Layout::right_to_left(Align::Center), |row_ui| {
                                        if pill_text_button(row_ui, "+ Add", Vec2::new(54.0, 24.0), "Add track to queue").clicked() {
                                            song_to_add = Some(song.file.clone());
                                        }

                                        if song.duration > 0.0 {
                                            row_ui.add_space(8.0);
                                            row_ui.label(RichText::new(song.format_duration()).size(11.0).monospace().color(Color32::from_rgb(148, 163, 184)));
                                        }
                                    });
                                });
                            });

                            ui.add_space(4.0);
                        }

                        if let Some(file) = song_to_add {
                            self.mpd.send(MpdCommand::Add(file));
                        }
                    });
            });
    }

    fn render_outputs(&mut self, ui: &mut egui::Ui) {
        let total_h = ui.available_height();
        egui::Frame::none()
            .fill(Color32::from_rgb(18, 18, 22))
            .rounding(Rounding::same(10.0))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 34)))
            .inner_margin(egui::Margin::same(20.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(total_h - 40.0);

                // Header
                ui.horizontal(|ui| {
                    let (badge_rect, _) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), egui::Sense::hover());
                    ui.painter().rect_filled(badge_rect, Rounding::same(6.0), Color32::from_rgba_unmultiplied(16, 185, 129, 25));
                    ui.painter().text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "🎛️",
                        egui::FontId::proportional(14.0),
                        Color32::from_rgb(16, 185, 129),
                    );

                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Audio Sinks & DSP").strong().size(16.0).color(Color32::from_rgb(240, 240, 245)));
                        ui.label(RichText::new("Hardware outputs, transitions, and audio filters").size(11.0).color(Color32::from_rgb(113, 113, 122)));
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if pill_text_button(ui, "Refresh Outputs", Vec2::new(110.0, 26.0), "Query MPD audio output devices").clicked() {
                            self.mpd.send(MpdCommand::FetchOutputs);
                        }
                    });
                });

                ui.add_space(16.0);

                // DSP & Transitions Recessed Card: #0C0C0F with 1px #27272A border
                ui.label(RichText::new("DSP & TRANSITIONS").size(11.0).strong().color(Color32::from_rgb(113, 113, 122)));
                ui.add_space(6.0);

                egui::Frame::none()
                    .fill(Color32::from_rgb(12, 12, 15))
                    .rounding(Rounding::same(8.0))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(39, 39, 42)))
                    .inner_margin(egui::Margin::symmetric(14.0, 12.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Crossfade:").size(12.0).color(Color32::from_rgb(148, 163, 184)));
                            let mut xfade = self.status.crossfade;
                            let xf_slider = egui::Slider::new(&mut xfade, 0..=15).suffix("s");
                            if ui.add(xf_slider).changed() {
                                self.mpd.send(MpdCommand::SetCrossfade(xfade));
                            }

                            ui.add_space(24.0);

                            ui.label(RichText::new("ReplayGain:").size(12.0).color(Color32::from_rgb(148, 163, 184)));
                            let current_rg = if self.status.replay_gain_mode.is_empty() {
                                "off"
                            } else {
                                &self.status.replay_gain_mode
                            };
                            egui::ComboBox::from_id_salt("rg_mode")
                                .selected_text(current_rg)
                                .show_ui(ui, |ui| {
                                    for mode in &["off", "track", "album", "auto"] {
                                        if ui.selectable_label(current_rg == *mode, *mode).clicked() {
                                            self.mpd.send(MpdCommand::SetReplayGain(mode.to_string()));
                                        }
                                    }
                                });
                        });
                    });

                ui.add_space(16.0);

                // Audio Output Sinks
                ui.label(RichText::new("OUTPUT DEVICES").size(11.0).strong().color(Color32::from_rgb(113, 113, 122)));
                ui.add_space(6.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        if self.outputs.is_empty() {
                            ui.add_space(20.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new("No audio output devices detected").size(13.0).color(Color32::from_rgb(113, 113, 122)));
                            });
                        } else {
                            for output in &self.outputs {
                                let row_h = 36.0;
                                let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), egui::Sense::hover());
                                let is_hovered = row_resp.hovered();

                                let bg = if is_hovered {
                                    Color32::from_rgb(34, 34, 40)
                                } else {
                                    Color32::from_rgb(24, 24, 27)
                                };
                                ui.painter().rect_filled(row_rect, Rounding::same(6.0), bg);

                                let content_rect = row_rect.shrink(6.0);
                                #[allow(deprecated)]
                                ui.allocate_ui_at_rect(content_rect, |row_ui| {
                                    row_ui.horizontal(|row_ui| {
                                        let (dot_rect, _) = row_ui.allocate_exact_size(Vec2::new(10.0, 10.0), egui::Sense::hover());
                                        let dot_col = if output.enabled { Color32::from_rgb(16, 185, 129) } else { Color32::from_rgb(100, 116, 139) };
                                        row_ui.painter().circle_filled(dot_rect.center(), 4.0, dot_col);

                                        row_ui.add_space(8.0);
                                        row_ui.label(
                                            RichText::new(&output.name)
                                                .strong()
                                                .size(13.0)
                                                .color(if output.enabled { Color32::WHITE } else { Color32::from_rgb(148, 163, 184) }),
                                        );
                                        let plugin_str = format!("({})", output.plugin);
                                        row_ui.label(RichText::new(plugin_str).size(11.0).color(Color32::from_rgb(113, 113, 122)));

                                        row_ui.with_layout(Layout::right_to_left(Align::Center), |row_ui| {
                                            let btn_text = if output.enabled { "Active" } else { "Disabled" };
                                            let (btn_rect, btn_resp) = row_ui.allocate_exact_size(Vec2::new(74.0, 24.0), egui::Sense::click());
                                            let btn_bg = if output.enabled {
                                                if btn_resp.hovered() { Color32::from_rgb(16, 185, 129) } else { Color32::from_rgba_unmultiplied(16, 185, 129, 35) }
                                            } else {
                                                if btn_resp.hovered() { Color32::from_rgba_unmultiplied(255, 255, 255, 15) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 6) }
                                            };
                                            row_ui.painter().rect_filled(btn_rect, Rounding::same(6.0), btn_bg);
                                            let btn_fg = if output.enabled {
                                                if btn_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(16, 185, 129) }
                                            } else {
                                                Color32::from_rgb(161, 161, 170)
                                            };
                                            row_ui.painter().text(btn_rect.center(), egui::Align2::CENTER_CENTER, btn_text, egui::FontId::proportional(11.0), btn_fg);

                                            if btn_resp.clicked() {
                                                let state = !output.enabled;
                                                self.mpd.send(MpdCommand::ToggleOutput(output.id, state));
                                            }
                                        });
                                    });
                                });

                                ui.add_space(4.0);
                            }
                        }
                    });
            });
    }

    fn render_stats_console(&mut self, ui: &mut egui::Ui) {
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();
        let gap = 16.0;
        let col_w = ((avail_w - gap) / 2.0).max(280.0);

        ui.spacing_mut().item_spacing.x = gap;

        ui.horizontal(|ui| {
            // LEFT COLUMN: Server Statistics Card
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, avail_h),
                Layout::top_down(Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(18, 18, 22))
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 34)))
                        .inner_margin(egui::Margin::same(20.0))
                        .show(ui, |ui| {
                            let inner_w = col_w - 40.0;
                            ui.set_width(inner_w);
                            ui.set_max_width(inner_w);
                            ui.set_height(avail_h - 40.0);

                            // Header
                            ui.horizontal(|ui| {
                                let (badge_rect, _) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), egui::Sense::hover());
                                ui.painter().rect_filled(badge_rect, Rounding::same(6.0), Color32::from_rgba_unmultiplied(16, 185, 129, 25));
                                ui.painter().text(
                                    badge_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "📊",
                                    egui::FontId::proportional(14.0),
                                    Color32::from_rgb(16, 185, 129),
                                );

                                ui.add_space(8.0);
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Server Statistics").strong().size(16.0).color(Color32::from_rgb(240, 240, 245)));
                                    ui.label(RichText::new("Live metrics & daemon diagnostics").size(11.0).color(Color32::from_rgb(113, 113, 122)));
                                });

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if pill_text_button(ui, "Refresh", Vec2::new(62.0, 26.0), "Fetch updated statistics").clicked() {
                                        self.mpd.send(MpdCommand::FetchStats);
                                    }
                                });
                            });

                            ui.add_space(16.0);

                            // Server Instance Status Pill: recessed #0C0C0F with 1px #27272A border
                            egui::Frame::none()
                                .fill(Color32::from_rgb(12, 12, 15))
                                .rounding(Rounding::same(8.0))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(39, 39, 42)))
                                .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                                        let (dot_col, status_text) = match &self.connection_status {
                                            ConnectionStatus::Connected { version, .. } => (Color32::from_rgb(16, 185, 129), format!("MPD v{}", version)),
                                            ConnectionStatus::Connecting(..) => (Color32::from_rgb(250, 204, 21), "Connecting...".to_string()),
                                            _ => (Color32::from_rgb(239, 68, 68), "Offline".to_string()),
                                        };
                                        ui.painter().circle_filled(dot_rect.center(), 4.0, dot_col);
                                        ui.add_space(4.0);
                                        ui.label(RichText::new("Instance:").size(12.0).color(Color32::from_rgb(148, 163, 184)));
                                        ui.label(RichText::new(format!("{}:{}", self.host, self.port)).size(12.0).strong().color(Color32::WHITE));

                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.label(RichText::new(status_text).size(11.0).color(Color32::from_rgb(16, 185, 129)));
                                        });
                                    });
                                });

                            ui.add_space(16.0);

                            // Metric summary cards: 3 metrics in a row (Artists, Albums, Songs)
                            ui.horizontal(|ui| {
                                let card_gap = 8.0;
                                let metric_w = ((inner_w - (card_gap * 2.0)) / 3.0).max(60.0);
                                ui.spacing_mut().item_spacing.x = card_gap;

                                render_metric_card(ui, metric_w, "ARTISTS", &self.stats.artists.to_string(), Color32::from_rgb(16, 185, 129));
                                render_metric_card(ui, metric_w, "ALBUMS", &self.stats.albums.to_string(), Color32::from_rgb(56, 189, 248));
                                render_metric_card(ui, metric_w, "TRACKS", &self.stats.songs.to_string(), Color32::from_rgb(168, 85, 247));
                            });

                            ui.add_space(16.0);

                            // Section label
                            ui.label(RichText::new("RUNTIME & DATABASE").size(11.0).strong().color(Color32::from_rgb(113, 113, 122)));
                            ui.add_space(6.0);

                            // Runtime info rows
                            egui::Frame::none()
                                .fill(Color32::from_rgb(12, 12, 15))
                                .rounding(Rounding::same(8.0))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(39, 39, 42)))
                                .inner_margin(egui::Margin::symmetric(14.0, 12.0))
                                .show(ui, |ui| {
                                    render_styled_stat_row(ui, "Server Uptime", &format_time(self.stats.uptime as f64));
                                    ui.add_space(8.0);
                                    ui.separator();
                                    ui.add_space(8.0);
                                    render_styled_stat_row(ui, "Total Playtime", &format_time(self.stats.playtime as f64));
                                    ui.add_space(8.0);
                                    ui.separator();
                                    ui.add_space(8.0);
                                    render_styled_stat_row(ui, "Database Playtime", &format_time(self.stats.db_playtime as f64));
                                    if self.stats.db_update > 0 {
                                        ui.add_space(8.0);
                                        ui.separator();
                                        ui.add_space(8.0);
                                        render_styled_stat_row(ui, "Last DB Update", &format!("Epoch {}", self.stats.db_update));
                                    }
                                });

                            ui.add_space(16.0);

                            // Database management quick actions
                            ui.horizontal(|ui| {
                                if pill_text_button(ui, "Update Database", Vec2::new(120.0, 28.0), "Scan for new files in music library").clicked() {
                                    self.mpd.send(MpdCommand::UpdateDb);
                                }
                            });
                        });
                },
            );

            // RIGHT COLUMN: Raw MPD Console Card
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, avail_h),
                Layout::top_down(Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(18, 18, 22))
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 34)))
                        .inner_margin(egui::Margin::same(20.0))
                        .show(ui, |ui| {
                            let inner_w = col_w - 40.0;
                            ui.set_width(inner_w);
                            ui.set_max_width(inner_w);
                            ui.set_height(avail_h - 40.0);

                            // Header
                            ui.horizontal(|ui| {
                                let (badge_rect, _) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), egui::Sense::hover());
                                ui.painter().rect_filled(badge_rect, Rounding::same(6.0), Color32::from_rgba_unmultiplied(56, 189, 248, 25));
                                ui.painter().text(
                                    badge_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    ">_",
                                    egui::FontId::monospace(13.0),
                                    Color32::from_rgb(56, 189, 248),
                                );

                                ui.add_space(8.0);
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Raw MPD Console").strong().size(16.0).color(Color32::from_rgb(240, 240, 245)));
                                    ui.label(RichText::new("Direct line-protocol command execution").size(11.0).color(Color32::from_rgb(113, 113, 122)));
                                });

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if pill_text_button(ui, "Clear", Vec2::new(52.0, 26.0), "Clear console history").clicked() {
                                        self.raw_console_log.clear();
                                    }
                                });
                            });

                            ui.add_space(14.0);

                            // Recessed Command Input Box: #0C0C0F with 1px #27272A border
                            let mut execute_cmd = false;
                            egui::Frame::none()
                                .fill(Color32::from_rgb(12, 12, 15))
                                .rounding(Rounding::same(8.0))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(39, 39, 42)))
                                .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("mpd>").monospace().size(12.0).strong().color(Color32::from_rgb(16, 185, 129)));
                                        let input_w = (ui.available_width() - 66.0).max(60.0);
                                        let text_edit = egui::TextEdit::singleline(&mut self.raw_command_input)
                                            .desired_width(input_w)
                                            .hint_text("status, currentsong, stats...")
                                            .text_color(Color32::WHITE)
                                            .frame(false);
                                        let resp = ui.add(text_edit);
                                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                            execute_cmd = true;
                                        }

                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if pill_text_button(ui, "Send", Vec2::new(54.0, 24.0), "Send command").clicked() {
                                                execute_cmd = true;
                                            }
                                        });
                                    });
                                });

                            if execute_cmd && !self.raw_command_input.trim().is_empty() {
                                let cmd = self.raw_command_input.trim().to_string();
                                self.mpd.send(MpdCommand::SendRaw(cmd));
                                self.raw_command_input.clear();
                            }

                            ui.add_space(12.0);

                            // Terminal Box: #0C0C0F, 1px #27272A border, 12px padding
                            egui::Frame::none()
                                .fill(Color32::from_rgb(12, 12, 15))
                                .rounding(Rounding::same(8.0))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(39, 39, 42)))
                                .inner_margin(egui::Margin::same(12.0))
                                .show(ui, |ui| {
                                    let term_w = (inner_w - 24.0).max(100.0);
                                    let term_h = ui.available_height();
                                    ui.set_width(term_w);
                                    ui.set_max_width(term_w);
                                    ui.set_height(term_h);

                                    egui::ScrollArea::vertical()
                                        .auto_shrink([false; 2])
                                        .stick_to_bottom(true)
                                        .show(ui, |ui| {
                                            if self.raw_console_log.is_empty() {
                                                ui.add_space(20.0);
                                                ui.vertical_centered(|ui| {
                                                    ui.label(RichText::new("Terminal ready.").monospace().size(12.0).color(Color32::from_rgb(113, 113, 122)));
                                                    ui.add_space(4.0);
                                                    ui.label(RichText::new("Type an MPD command above and press Enter.").size(11.0).color(Color32::from_rgb(82, 82, 91)));
                                                });
                                            } else {
                                                for (cmd, resp) in &self.raw_console_log {
                                                    ui.horizontal(|ui| {
                                                        ui.label(RichText::new(">").monospace().strong().color(Color32::from_rgb(16, 185, 129)));
                                                        ui.label(RichText::new(cmd).monospace().strong().color(Color32::from_rgb(56, 189, 248)));
                                                    });
                                                    ui.add_space(2.0);
                                                    match resp {
                                                        Ok(text) => {
                                                            let clean_text = text.trim();
                                                            if clean_text.is_empty() {
                                                                ui.label(RichText::new("OK").monospace().size(11.0).color(Color32::from_rgb(16, 185, 129)));
                                                            } else {
                                                                ui.label(RichText::new(clean_text).monospace().size(11.0).color(Color32::from_rgb(203, 213, 225)));
                                                            }
                                                        }
                                                        Err(err) => {
                                                            ui.label(RichText::new(format!("Error: {}", err)).monospace().size(11.0).color(Color32::from_rgb(248, 113, 113)));
                                                        }
                                                    }
                                                    ui.add_space(8.0);
                                                    ui.separator();
                                                    ui.add_space(8.0);
                                                }
                                            }
                                        });
                                });
                        });
                },
            );
        });
    }

    fn render_mini_mode(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(16, 16, 20))
                    .inner_margin(egui::Margin::same(0.0)),
            )
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();
                let bar_rect = full_rect;

                // Instant Window Dragging: Any click down on the left/center non-control area immediately starts window drag
                if ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
                    if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                        if bar_rect.contains(pos) && pos.x < bar_rect.right() - 320.0 {
                            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }
                    }
                }

                // Bar background and subtle 1px border
                ui.painter().rect_filled(bar_rect, Rounding::same(8.0), Color32::from_rgb(16, 16, 20));
                ui.painter().rect_stroke(
                    bar_rect,
                    Rounding::same(8.0),
                    Stroke::new(1.0_f32, Color32::from_rgb(38, 38, 46)),
                );

                // Inner content layout - single line horizontal!
                let content_rect = bar_rect.shrink2(Vec2::new(8.0, 4.0));
                #[allow(deprecated)]
                ui.allocate_ui_at_rect(content_rect, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        // 1. Drag Grip Handle (⋮⋮)
                        let (grip_rect, grip_resp) = ui.allocate_exact_size(Vec2::new(10.0, 26.0), egui::Sense::click_and_drag());
                        let grip_color = if grip_resp.hovered() { Color32::WHITE } else { Color32::from_rgb(110, 110, 125) };
                        let gc = grip_rect.center();
                        for dy in [-6.0, -2.0, 2.0, 6.0] {
                            ui.painter().circle_filled(Pos2::new(gc.x - 2.0, gc.y + dy), 1.2, grip_color);
                            ui.painter().circle_filled(Pos2::new(gc.x + 2.0, gc.y + dy), 1.2, grip_color);
                        }
                        if grip_resp.dragged() || (grip_resp.hovered() && ui.input(|i| i.pointer.primary_pressed())) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }
                        grip_resp.on_hover_text("Drag to move floating bar");

                        // 2. Mini album art / vinyl icon (26x26)
                        let (art_rect, _) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), egui::Sense::hover());
                        if let Some(ref texture) = self.current_art_texture {
                            ui.painter().rect_filled(art_rect, Rounding::same(5.0), Color32::BLACK);
                            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                            ui.painter().image(texture.id(), art_rect, uv, Color32::WHITE);
                            ui.painter().rect_stroke(
                                art_rect,
                                Rounding::same(5.0),
                                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
                            );
                        } else {
                            paint_vinyl_art_placeholder(ui, art_rect);
                        }

                        // Right side cluster width:
                        // Transport buttons (5 * 24 = 120) + Progress Bar (235) + Actions (Full 34 + Close 20 + gaps = ~65) ≈ 435px
                        let right_cluster_w = 435.0_f32;
                        let title_avail_w = (ui.available_width() - right_cluster_w).max(40.0);

                        // 3. Track Name & Artist (with smooth marquee scrolling animation if text overflows)
                        let title = self.current_song.as_ref().map(|s| s.display_title()).unwrap_or("No track loaded");
                        let artist = self.current_song.as_ref().map(|s| s.display_artist()).unwrap_or("MPD Idle");

                        let full_str = format!("{}  •  {}", title, artist);
                        let estimated_w = full_str.len() as f32 * 6.0;

                        let (title_rect, title_resp) = ui.allocate_exact_size(Vec2::new(title_avail_w, 24.0), egui::Sense::click_and_drag());
                        if title_resp.dragged() || (title_resp.hovered() && ui.input(|i| i.pointer.primary_pressed())) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }

                        // Marquee offset if text exceeds width
                        let offset_x = if estimated_w > title_avail_w {
                            let overflow = estimated_w - title_avail_w;
                            let time = ctx.input(|i| i.time) as f32;
                            let cycle = (time * 24.0) % (overflow * 2.0 + 40.0);
                            if cycle < overflow + 20.0 {
                                (cycle - 10.0).clamp(0.0, overflow)
                            } else {
                                (overflow * 2.0 + 30.0 - cycle).clamp(0.0, overflow)
                            }
                        } else {
                            0.0
                        };

                        let text_pos = Pos2::new(title_rect.left() - offset_x, title_rect.center().y);
                        let mut job = egui::text::LayoutJob::default();
                        job.append(
                            title,
                            0.0,
                            egui::text::TextFormat {
                                font_id: egui::FontId::proportional(11.0),
                                color: Color32::WHITE,
                                ..Default::default()
                            },
                        );
                        job.append(
                            "  •  ",
                            0.0,
                            egui::text::TextFormat {
                                font_id: egui::FontId::proportional(9.0),
                                color: Color32::from_rgb(113, 113, 122),
                                ..Default::default()
                            },
                        );
                        job.append(
                            artist,
                            0.0,
                            egui::text::TextFormat {
                                font_id: egui::FontId::proportional(10.0),
                                color: Color32::from_rgb(16, 185, 129),
                                ..Default::default()
                            },
                        );
                        job.wrap.max_width = f32::INFINITY;
                        job.wrap.max_rows = 1;

                        // Clip text rendering strictly to title_rect
                        let painter = ui.painter().with_clip_rect(title_rect);
                        painter.galley(text_pos - Vec2::new(0.0, 6.5), ui.fonts(|f| f.layout_job(job)), Color32::WHITE);

                        let elapsed = self.current_elapsed();
                        let duration = self.current_duration();
                        let dur_str = if duration > 0.0 { format_time(duration) } else { "--:--".to_string() };
                        title_resp.on_hover_text(format!("{} / {}", format_time(elapsed), dur_str));

                        // 4. Right side cluster: Transport Controls, Dedicated Progress Bar, Actions
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;

                            // Close button (vector X)
                            let (close_rect, close_resp) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), egui::Sense::click());
                            let is_hov = close_resp.hovered();
                            let close_bg = if is_hov {
                                Color32::from_rgb(220, 38, 38)
                            } else {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 6)
                            };
                            ui.painter().rect_filled(close_rect, Rounding::same(4.0), close_bg);
                            let c = close_rect.center();
                            let x_color = if is_hov { Color32::WHITE } else { Color32::from_rgb(161, 161, 170) };
                            let stroke = Stroke::new(1.3_f32, x_color);
                            ui.painter().line_segment([c + Vec2::new(-3.5, -3.5), c + Vec2::new(3.5, 3.5)], stroke);
                            ui.painter().line_segment([c + Vec2::new(-3.5, 3.5), c + Vec2::new(3.5, -3.5)], stroke);
                            if close_resp.on_hover_text("Close application").clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }

                            // Full button (restore to full window)
                            if pill_text_button(ui, "Full", Vec2::new(34.0, 22.0), "Restore Full Player (Esc / F12)").clicked() {
                                let ctx_clone = ui.ctx().clone();
                                self.set_mini_mode(&ctx_clone, false);
                            }

                            ui.add_space(2.0);

                            // Repeat
                            if icon_button(ui, Vec2::new(22.0, 22.0), self.status.repeat, "Repeat (L)", paint_icon_repeat).clicked() {
                                self.mpd.send(MpdCommand::ToggleRepeat(!self.status.repeat));
                            }

                            // Next
                            if icon_button(ui, Vec2::new(22.0, 22.0), false, "Next (N)", paint_icon_next).clicked() {
                                self.mpd.send(MpdCommand::Next);
                            }

                            // Play / Pause Circle (24x24)
                            let (play_rect, play_resp) = ui.allocate_exact_size(Vec2::new(24.0, 24.0), egui::Sense::click());
                            let play_bg = if play_resp.is_pointer_button_down_on() {
                                Color32::from_rgb(210, 210, 215)
                            } else if play_resp.hovered() {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(240, 240, 245)
                            };
                            ui.painter().circle_filled(play_rect.center(), 12.0, play_bg);

                            let c = play_rect.center();
                            let fg = Color32::from_rgb(12, 12, 15);
                            let is_playing = self.status.state == PlayState::Play;
                            if is_playing {
                                let bw = 2.2;
                                let bh = 9.0;
                                let gap = 2.8;
                                let r1 = Rect::from_center_size(c - Vec2::new((bw + gap) * 0.5, 0.0), Vec2::new(bw, bh));
                                let r2 = Rect::from_center_size(c + Vec2::new((bw + gap) * 0.5, 0.0), Vec2::new(bw, bh));
                                ui.painter().rect_filled(r1, Rounding::same(1.0), fg);
                                ui.painter().rect_filled(r2, Rounding::same(1.0), fg);
                            } else {
                                let tc = c + Vec2::new(1.0, 0.0);
                                let p1 = tc + Vec2::new(-3.5, -5.0);
                                let p2 = tc + Vec2::new(-3.5, 5.0);
                                let p3 = tc + Vec2::new(5.0, 0.0);
                                ui.painter().add(egui::Shape::convex_polygon(vec![p1, p2, p3], fg, Stroke::NONE));
                            }
                            if play_resp.on_hover_text("Play / Pause (Space)").clicked() {
                                self.mpd.send(MpdCommand::TogglePause);
                            }

                            // Previous
                            if icon_button(ui, Vec2::new(22.0, 22.0), false, "Previous (P)", paint_icon_prev).clicked() {
                                self.mpd.send(MpdCommand::Previous);
                            }

                            // Shuffle
                            if icon_button(ui, Vec2::new(22.0, 22.0), self.status.random, "Shuffle (R)", paint_icon_shuffle).clicked() {
                                self.mpd.send(MpdCommand::ToggleRandom(!self.status.random));
                            }

                            ui.add_space(4.0);

                            // 5. DEDICATED PROGRESS BAR WITH TIME LABELS
                            ui.label(
                                RichText::new(dur_str)
                                    .size(10.0)
                                    .monospace()
                                    .color(Color32::from_rgb(148, 163, 184)),
                            );

                            let (scrub_resp, new_seek) = paint_pill_slider(
                                ui,
                                elapsed,
                                if duration > 0.0 { duration } else { 1.0 },
                                Vec2::new(155.0, 14.0),
                                Color32::from_rgb(16, 185, 129),
                            );
                            if scrub_resp.dragged() || scrub_resp.clicked() {
                                if let Some(target) = new_seek {
                                    self.seeking_val = Some(target);
                                }
                            }
                            if scrub_resp.drag_stopped() {
                                if let Some(target) = self.seeking_val.take() {
                                    self.mpd.send(MpdCommand::SeekCur(target));
                                }
                            }

                            ui.label(
                                RichText::new(format_time(elapsed))
                                    .size(10.0)
                                    .monospace()
                                    .color(Color32::from_rgb(148, 163, 184)),
                            );
                        });
                    });
                });
            });
    }
}

// Helpers
fn badge(ui: &mut egui::Ui, text: &str, _color: Color32) {
    egui::Frame::none()
        .fill(Color32::from_rgb(28, 28, 34))
        .rounding(Rounding::same(5.0))
        .inner_margin(egui::Margin::symmetric(7.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).monospace().color(Color32::from_rgb(161, 161, 170)));
        });
}

#[allow(dead_code)]
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
    )
}

fn paint_vinyl_art_placeholder(ui: &mut egui::Ui, rect: Rect) {
    let side = rect.width().min(rect.height());
    let center = rect.center();
    let r = side * 0.44;

    // Outer subtle card frame
    ui.painter().rect_filled(rect, Rounding::same(12.0), Color32::from_rgb(18, 18, 20));
    ui.painter().rect_stroke(rect, Rounding::same(12.0), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 15)));

    // Vinyl black record body
    ui.painter().circle_filled(center, r, Color32::from_rgb(12, 12, 14));
    ui.painter().circle_stroke(center, r, Stroke::new(1.5_f32, Color32::from_rgb(30, 30, 36)));

    // Concentric sound grooves
    let groove_ratios = [0.90, 0.83, 0.76, 0.69, 0.62, 0.55];
    for &ratio in &groove_ratios {
        ui.painter().circle_stroke(
            center,
            r * ratio,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 10)),
        );
    }

    // Center label circle (charcoal with emerald stroke)
    let label_r = r * 0.38;
    ui.painter().circle_filled(center, label_r, Color32::from_rgb(16, 50, 38));
    ui.painter().circle_stroke(center, label_r, Stroke::new(1.5_f32, Color32::from_rgb(16, 185, 129)));

    // Center music glyph
    ui.painter().text(
        center - Vec2::new(0.0, 3.0),
        egui::Align2::CENTER_CENTER,
        "♪",
        egui::FontId::proportional(r * 0.22),
        Color32::from_rgb(16, 185, 129),
    );
    ui.painter().text(
        center + Vec2::new(0.0, r * 0.16),
        egui::Align2::CENTER_CENTER,
        "AETHER HI-FI",
        egui::FontId::monospace(r * 0.08),
        Color32::from_rgb(212, 212, 216),
    );

    // Spindle hole
    let spindle_r = r * 0.07;
    ui.painter().circle_filled(center, spindle_r, Color32::from_rgb(8, 8, 10));
    ui.painter().circle_stroke(center, spindle_r, Stroke::new(1.0_f32, Color32::from_rgb(113, 113, 122)));
}

#[allow(dead_code)]
fn paint_sidebar_icon(painter: &egui::Painter, c: Pos2, tab: ActiveTab, color: Color32) {
    let stroke = Stroke::new(1.5_f32, color);
    match tab {
        ActiveTab::NowPlayingQueue => {
            painter.circle_filled(c + Vec2::new(-3.0, 3.0), 2.5, color);
            painter.vline(c.x - 0.5, (c.y - 5.0)..=(c.y + 3.0), stroke);
            painter.line_segment([c + Vec2::new(-0.5, -5.0), c + Vec2::new(4.0, -3.0)], stroke);
        }
        ActiveTab::Artists | ActiveTab::Albums => {
            painter.circle_stroke(c, 5.5, stroke);
            painter.circle_filled(c, 1.8, color);
        }
        ActiveTab::Folders => {
            let rect = Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(12.0, 8.0));
            painter.rect_stroke(rect, Rounding::same(1.5), stroke);
            painter.line_segment([c + Vec2::new(-6.0, -3.0), c + Vec2::new(-2.0, -3.0)], stroke);
        }
        ActiveTab::Playlists => {
            painter.hline((c.x - 5.5)..=(c.x + 5.5), c.y - 3.5, stroke);
            painter.hline((c.x - 5.5)..=(c.x + 5.5), c.y, stroke);
            painter.hline((c.x - 5.5)..=(c.x + 2.0), c.y + 3.5, stroke);
        }
        ActiveTab::Search => {
            let glass_c = c + Vec2::new(-1.5, -1.5);
            painter.circle_stroke(glass_c, 3.8, stroke);
            painter.line_segment([glass_c + Vec2::new(2.6, 2.6), c + Vec2::new(5.5, 5.5)], stroke);
        }
        ActiveTab::Outputs => {
            painter.vline(c.x - 3.5, (c.y - 5.0)..=(c.y + 5.0), Stroke::new(1.0_f32, color));
            painter.circle_filled(c + Vec2::new(-3.5, -1.0), 2.0, color);
            painter.vline(c.x + 3.5, (c.y - 5.0)..=(c.y + 5.0), Stroke::new(1.0_f32, color));
            painter.circle_filled(c + Vec2::new(3.5, 1.5), 2.0, color);
        }
        ActiveTab::StatsConsole => {
            painter.line_segment([c + Vec2::new(-4.5, -3.5), c + Vec2::new(-1.0, -0.5)], stroke);
            painter.line_segment([c + Vec2::new(-1.0, -0.5), c + Vec2::new(-4.5, 2.5)], stroke);
            painter.hline((c.x + 1.0)..=(c.x + 4.5), c.y + 3.0, stroke);
        }
    }
}

fn icon_button(
    ui: &mut egui::Ui,
    size: Vec2,
    active: bool,
    tooltip: &str,
    paint: impl FnOnce(&egui::Painter, Pos2, f32, Color32),
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let is_hovered = resp.hovered();
    let is_down = resp.is_pointer_button_down_on();

    let bg_color = if is_down {
        Color32::from_rgb(36, 36, 40)
    } else if is_hovered {
        Color32::from_rgba_unmultiplied(255, 255, 255, 12)
    } else {
        Color32::TRANSPARENT
    };

    ui.painter().rect_filled(rect, Rounding::same(6.0), bg_color);

    let fg_color = if active {
        Color32::from_rgb(16, 185, 129)
    } else if is_hovered {
        Color32::WHITE
    } else {
        Color32::from_rgb(161, 161, 170)
    };

    let icon_size = size.x.min(size.y) * 0.52;
    paint(ui.painter(), rect.center(), icon_size, fg_color);

    if active {
        let dot_pos = Pos2::new(rect.center().x, rect.bottom() - 3.0);
        ui.painter().circle_filled(dot_pos, 1.5, Color32::from_rgb(16, 185, 129));
    }

    resp.on_hover_text(tooltip)
}

fn pill_text_button(
    ui: &mut egui::Ui,
    text: &str,
    size: Vec2,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let is_hovered = resp.hovered();
    let is_down = resp.is_pointer_button_down_on();

    let bg = if is_down {
        Color32::from_rgb(36, 36, 40)
    } else if is_hovered {
        Color32::from_rgba_unmultiplied(255, 255, 255, 15)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 6)
    };

    ui.painter().rect_filled(rect, Rounding::same(6.0), bg);

    let fg = if is_hovered { Color32::WHITE } else { Color32::from_rgb(161, 161, 170) };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(11.0), fg);

    resp.on_hover_text(tooltip)
}

fn sidebar_item(
    ui: &mut egui::Ui,
    current_tab: &mut ActiveTab,
    tab: ActiveTab,
    title: &str,
    badge: Option<String>,
) {
    let desired_size = Vec2::new(ui.available_width(), 36.0);
    let (rect, resp) = ui.allocate_exact_size(desired_size, egui::Sense::click());
    let is_selected = *current_tab == tab;

    if is_selected || resp.hovered() {
        let bg = if is_selected {
            Color32::from_rgb(24, 24, 28)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 8)
        };
        ui.painter().rect_filled(rect, Rounding::same(8.0), bg);
    }

    if is_selected {
        // Left emerald indicator bar
        let bar = Rect::from_min_max(
            Pos2::new(rect.left() + 4.0, rect.top() + 9.0),
            Pos2::new(rect.left() + 7.0, rect.bottom() - 9.0),
        );
        ui.painter().rect_filled(bar, Rounding::same(1.5), Color32::from_rgb(16, 185, 129));
    }

    let text_color = if is_selected {
        Color32::WHITE
    } else if resp.hovered() {
        Color32::from_rgb(228, 228, 231)
    } else {
        Color32::from_rgb(161, 161, 170)
    };

    // Label text clipped before badge
    let max_text_x = if badge.is_some() { rect.right() - 44.0 } else { rect.right() - 10.0 };
    let text_clip = Rect::from_min_max(rect.min, Pos2::new(max_text_x, rect.max.y));
    let painter = ui.painter().with_clip_rect(text_clip);
    painter.text(
        Pos2::new(rect.left() + 16.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(13.0),
        text_color,
    );

    if let Some(count) = badge {
        let badge_bg = if is_selected {
            Color32::from_rgb(16, 185, 129)
        } else {
            Color32::from_rgb(32, 32, 38)
        };
        let badge_fg = if is_selected { Color32::BLACK } else { Color32::from_rgb(161, 161, 170) };
        let badge_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 22.0, rect.center().y),
            Vec2::new(32.0, 18.0),
        );
        ui.painter().rect_filled(badge_rect, Rounding::same(9.0), badge_bg);
        ui.painter().text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            count,
            egui::FontId::proportional(10.5),
            badge_fg,
        );
    }

    if resp.clicked() {
        *current_tab = tab;
    }
    ui.add_space(3.0);
}

fn paint_pill_slider(
    ui: &mut egui::Ui,
    val: f64,
    max_val: f64,
    size: Vec2,
    accent: Color32,
) -> (egui::Response, Option<f64>) {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let mut new_val = None;

    let max_v = if max_val > 0.0 { max_val } else { 1.0 };
    let pct = (val / max_v).clamp(0.0, 1.0) as f32;

    if response.dragged() || response.clicked() {
        if let Some(mouse_pos) = response.interact_pointer_pos() {
            let relative_x = (mouse_pos.x - rect.left()).clamp(0.0, rect.width());
            let new_pct = (relative_x / rect.width()) as f64;
            new_val = Some(new_pct * max_v);
        }
    }

    let track_h = 4.0;
    let track_rect = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), track_h));

    // Background track (dark charcoal)
    ui.painter().rect_filled(track_rect, Rounding::same(2.0), Color32::from_rgb(39, 39, 42));

    // Filled progress track (vibrant emerald)
    let fill_w = rect.width() * pct;
    if fill_w > 0.0 {
        let fill_rect = Rect::from_min_max(
            track_rect.min,
            Pos2::new(track_rect.left() + fill_w, track_rect.max.y),
        );
        ui.painter().rect_filled(fill_rect, Rounding::same(2.0), accent);
    }

    // Glowing grab handle
    let handle_x = (rect.left() + fill_w).clamp(rect.left() + 4.0, rect.right() - 4.0);
    let handle_c = Pos2::new(handle_x, rect.center().y);
    let is_active = response.hovered() || response.dragged();

    if is_active {
        ui.painter().circle_filled(handle_c, 8.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 65));
        ui.painter().circle_filled(handle_c, 5.5, Color32::WHITE);
    } else {
        ui.painter().circle_filled(handle_c, 4.5, Color32::from_rgb(228, 228, 231));
    }

    (response, new_val)
}

fn paint_icon_shuffle(painter: &egui::Painter, c: Pos2, s: f32, color: Color32) {
    let half = s * 0.5;
    let stroke = Stroke::new(1.5_f32, color);
    painter.line_segment([c + Vec2::new(-half, -half * 0.6), c + Vec2::new(half * 0.3, half * 0.6)], stroke);
    painter.line_segment([c + Vec2::new(half * 0.3, half * 0.6), c + Vec2::new(half, half * 0.6)], stroke);
    painter.line_segment([c + Vec2::new(half * 0.6, half * 0.2), c + Vec2::new(half, half * 0.6)], stroke);
    painter.line_segment([c + Vec2::new(half * 0.6, half), c + Vec2::new(half, half * 0.6)], stroke);

    painter.line_segment([c + Vec2::new(-half, half * 0.6), c + Vec2::new(-half * 0.3, half * 0.6)], stroke);
    painter.line_segment([c + Vec2::new(half * 0.3, -half * 0.6), c + Vec2::new(half, -half * 0.6)], stroke);
    painter.line_segment([c + Vec2::new(half * 0.6, -half), c + Vec2::new(half, -half * 0.6)], stroke);
    painter.line_segment([c + Vec2::new(half * 0.6, -half * 0.2), c + Vec2::new(half, -half * 0.6)], stroke);
}

fn paint_icon_prev(painter: &egui::Painter, c: Pos2, s: f32, color: Color32) {
    let half = s * 0.5;
    let stroke = Stroke::new(1.6_f32, color);
    painter.vline(c.x - half, (c.y - half * 0.8)..=(c.y + half * 0.8), stroke);
    let p1 = c + Vec2::new(half, -half * 0.8);
    let p2 = c + Vec2::new(half, half * 0.8);
    let p3 = c + Vec2::new(-half + 1.5, 0.0);
    painter.add(egui::Shape::convex_polygon(vec![p1, p2, p3], color, Stroke::NONE));
}

fn paint_icon_next(painter: &egui::Painter, c: Pos2, s: f32, color: Color32) {
    let half = s * 0.5;
    let stroke = Stroke::new(1.6_f32, color);
    let p1 = c + Vec2::new(-half, -half * 0.8);
    let p2 = c + Vec2::new(-half, half * 0.8);
    let p3 = c + Vec2::new(half - 1.5, 0.0);
    painter.add(egui::Shape::convex_polygon(vec![p1, p2, p3], color, Stroke::NONE));
    painter.vline(c.x + half, (c.y - half * 0.8)..=(c.y + half * 0.8), stroke);
}

fn paint_icon_repeat(painter: &egui::Painter, c: Pos2, s: f32, color: Color32) {
    let stroke = Stroke::new(1.5_f32, color);
    let rect = Rect::from_center_size(c, Vec2::new(s * 0.85, s * 0.65));
    painter.rect_stroke(rect, Rounding::same(3.0), stroke);
    let tip = Pos2::new(rect.right() - 2.0, rect.bottom() + 1.0);
    painter.line_segment([tip + Vec2::new(-3.0, -3.0), tip], stroke);
    painter.line_segment([tip + Vec2::new(-3.0, 3.0), tip], stroke);
}

fn paint_icon_speaker(painter: &egui::Painter, c: Pos2, s: f32, color: Color32, muted: bool) {
    let half = s * 0.5;
    let p1 = c + Vec2::new(-half, -half * 0.35);
    let p2 = c + Vec2::new(-half * 0.3, -half * 0.35);
    let p3 = c + Vec2::new(half * 0.2, -half * 0.8);
    let p4 = c + Vec2::new(half * 0.2, half * 0.8);
    let p5 = c + Vec2::new(-half * 0.3, half * 0.35);
    let p6 = c + Vec2::new(-half, half * 0.35);
    painter.add(egui::Shape::convex_polygon(vec![p1, p2, p3, p4, p5, p6], color, Stroke::NONE));

    if muted {
        let x_c = c + Vec2::new(half * 0.6, 0.0);
        painter.line_segment([x_c + Vec2::new(-3.0, -3.0), x_c + Vec2::new(3.0, 3.0)], Stroke::new(1.8_f32, Color32::from_rgb(239, 68, 68)));
        painter.line_segment([x_c + Vec2::new(3.0, -3.0), x_c + Vec2::new(-3.0, 3.0)], Stroke::new(1.8_f32, Color32::from_rgb(239, 68, 68)));
    } else {
        painter.circle_stroke(c + Vec2::new(0.0, 0.0), half * 0.6, Stroke::new(1.2_f32, color));
        painter.circle_stroke(c + Vec2::new(0.0, 0.0), half * 0.9, Stroke::new(1.2_f32, color));
    }
}

fn paint_icon_wave(painter: &egui::Painter, c: Pos2, s: f32, color: Color32) {
    let stroke = Stroke::new(1.8_f32, color);
    let half = s * 0.5;
    painter.vline(c.x - half * 0.7, (c.y - half * 0.4)..=(c.y + half * 0.4), stroke);
    painter.vline(c.x - half * 0.2, (c.y - half * 0.9)..=(c.y + half * 0.9), stroke);
    painter.vline(c.x + half * 0.3, (c.y - half * 0.6)..=(c.y + half * 0.6), stroke);
    painter.vline(c.x + half * 0.8, (c.y - half * 0.3)..=(c.y + half * 0.3), stroke);
}

fn render_metric_card(ui: &mut egui::Ui, width: f32, title: &str, value: &str, accent: Color32) {
    egui::Frame::none()
        .fill(Color32::from_rgb(12, 12, 15))
        .rounding(Rounding::same(8.0))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(39, 39, 42)))
        .inner_margin(egui::Margin::symmetric(14.0, 12.0))
        .show(ui, |ui| {
            let inner_w = (width - 28.0).max(20.0);
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            ui.label(RichText::new(title).size(9.5).strong().color(Color32::from_rgb(113, 113, 122)));
            ui.add_space(4.0);
            ui.label(RichText::new(value).size(20.0).strong().color(accent));
        });
}

fn render_styled_stat_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).color(Color32::from_rgb(161, 161, 170)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).monospace().size(12.0).strong().color(Color32::WHITE));
        });
    });
}

fn format_audio_spec(spec: &str) -> String {
    let parts: Vec<&str> = spec.split(':').collect();
    if parts.len() >= 3 {
        let sample_rate = parts[0].parse::<f64>().unwrap_or(0.0) / 1000.0;
        let bits = parts[1];
        let channels = match parts[2] {
            "1" => "Mono",
            "2" => "Stereo",
            "6" => "5.1 Surround",
            _ => "Multi-ch",
        };
        format!("{:.1} kHz / {} bit / {}", sample_rate, bits, channels)
    } else {
        spec.to_string()
    }
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() > max_chars {
        let mut res: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        res.push('…');
        res
    } else {
        s.to_string()
    }
}
