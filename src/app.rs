use std::collections::{HashMap, HashSet};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MiniPlayerLayout {
    Widget,
    LineBar,
}

impl Default for MiniPlayerLayout {
    fn default() -> Self {
        Self::Widget
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineBarDock {
    Top,          // 0: Screen Top
    AboveTaskbar, // 1: Desktop Work Area (above taskbar)
    #[allow(dead_code)]
    OnTaskbar,    // 2: Legacy compatibility
}

impl LineBarDock {
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Top => 0,
            Self::AboveTaskbar => 1,
            Self::OnTaskbar => 2,
        }
    }
}

impl Default for LineBarDock {
    fn default() -> Self {
        Self::AboveTaskbar
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavedWindowState {
    pub mini_mode: bool,
    pub mini_layout: MiniPlayerLayout,
    pub widget_pos: Option<[f32; 2]>,
    pub line_pos: Option<[f32; 2]>,
    pub line_width: Option<f32>,
    pub line_height: Option<f32>,
    pub full_pos: Option<[f32; 2]>,
    pub full_size: Option<[f32; 2]>,
    pub always_on_top: bool,
    pub host: Option<String>,
    pub port: Option<String>,
    pub theme: crate::theme::AppTheme,
    pub custom_accent: Option<[u8; 3]>,
    pub sidebar_collapsed: bool,
    pub line_bar_dock: LineBarDock,
    pub vis_source: crate::visualizer::VisualizerSource,
    pub vis_stream_url: String,
    pub vis_sync_ms: i32,
}

impl Default for SavedWindowState {
    fn default() -> Self {
        Self {
            mini_mode: false,
            mini_layout: MiniPlayerLayout::Widget,
            widget_pos: Some([150.0, 100.0]),
            line_pos: Some([150.0, 100.0]),
            line_width: None,
            line_height: Some(42.0),
            full_pos: Some([150.0, 100.0]),
            full_size: Some([1180.0, 740.0]),
            always_on_top: true,
            host: Some("192.168.29.3".to_string()),
            port: Some("6600".to_string()),
            theme: crate::theme::AppTheme::EmeraldDark,
            custom_accent: Some([139, 92, 246]),
            sidebar_collapsed: false,
            line_bar_dock: LineBarDock::AboveTaskbar,
            vis_source: crate::visualizer::VisualizerSource::Auto,
            vis_stream_url: String::new(),
            vis_sync_ms: 550,
        }
    }
}

pub fn state_file_path() -> std::path::PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("window_state.ini");
            if p.exists() {
                return p;
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(config_home) = std::env::var("XDG_CONFIG_HOME") {
            let dir = std::path::PathBuf::from(config_home).join("mpd-controller");
            let _ = std::fs::create_dir_all(&dir);
            return dir.join("window_state.ini");
        } else if let Ok(home) = std::env::var("HOME") {
            let dir = std::path::PathBuf::from(home).join(".config").join("mpd-controller");
            let _ = std::fs::create_dir_all(&dir);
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
                "mini_layout" => {
                    match v.to_lowercase().as_str() {
                        "line" | "line_bar" | "linebar" => state.mini_layout = MiniPlayerLayout::LineBar,
                        _ => state.mini_layout = MiniPlayerLayout::Widget,
                    }
                }
                "widget_pos" => {
                    if let Some((x_str, y_str)) = v.split_once(',') {
                        if let (Ok(x), Ok(y)) = (x_str.trim().parse::<f32>(), y_str.trim().parse::<f32>()) {
                            if x > -2000.0 && x < 10000.0 && y > -2000.0 && y < 10000.0 {
                                state.widget_pos = Some([x, y]);
                            }
                        }
                    }
                }
                "line_pos" => {
                    if let Some((x_str, y_str)) = v.split_once(',') {
                        if let (Ok(x), Ok(y)) = (x_str.trim().parse::<f32>(), y_str.trim().parse::<f32>()) {
                            if x > -2000.0 && x < 10000.0 && y > -2000.0 && y < 10000.0 {
                                state.line_pos = Some([x, y]);
                            }
                        }
                    }
                }
                "line_width" => {
                    if let Ok(w) = v.parse::<f32>() {
                        state.line_width = Some(w.clamp(420.0, 10000.0));
                    }
                }
                "line_height" => {
                    if let Ok(h) = v.parse::<f32>() {
                        state.line_height = Some(h.clamp(36.0, 120.0));
                    }
                }
                "mini_pos" => {
                    // Backwards compatibility fallback if widget_pos / line_pos not yet set
                    if let Some((x_str, y_str)) = v.split_once(',') {
                        if let (Ok(x), Ok(y)) = (x_str.trim().parse::<f32>(), y_str.trim().parse::<f32>()) {
                            if x > -2000.0 && x < 10000.0 && y > -2000.0 && y < 10000.0 {
                                if state.widget_pos.is_none() {
                                    state.widget_pos = Some([x, y]);
                                }
                                if state.line_pos.is_none() {
                                    state.line_pos = Some([x, y]);
                                }
                            }
                        }
                    }
                }
                "always_on_top" | "aot" => {
                    if let Ok(b) = v.parse::<bool>() {
                        state.always_on_top = b;
                    }
                }
                "host" => {
                    if !v.is_empty() {
                        state.host = Some(v.to_string());
                    }
                }
                "port" => {
                    if !v.is_empty() {
                        state.port = Some(v.to_string());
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
                            if w >= 400.0 && w < 10000.0 && h >= 400.0 && h < 10000.0 {
                                state.full_size = Some([w, h]);
                            }
                        }
                    }
                }
                "theme" => {
                    state.theme = crate::theme::AppTheme::from_str(v);
                }
                "custom_accent" => {
                    let parts: Vec<&str> = v.split(',').collect();
                    if parts.len() == 3 {
                        if let (Ok(r), Ok(g), Ok(b)) = (parts[0].trim().parse::<u8>(), parts[1].trim().parse::<u8>(), parts[2].trim().parse::<u8>()) {
                            state.custom_accent = Some([r, g, b]);
                        }
                    }
                }
                "sidebar_collapsed" => {
                    if let Ok(b) = v.parse::<bool>() {
                        state.sidebar_collapsed = b;
                    }
                }
                "dock_mode" => {
                    match v.to_lowercase().as_str() {
                        "on_taskbar" | "on" | "above_taskbar" | "above" => state.line_bar_dock = LineBarDock::AboveTaskbar,
                        "top" => state.line_bar_dock = LineBarDock::Top,
                        _ => {}
                    }
                }
                "dock_above_taskbar" | "dock_taskbar" => {
                    if let Ok(b) = v.parse::<bool>() {
                        if b {
                            state.line_bar_dock = LineBarDock::AboveTaskbar;
                        } else {
                            state.line_bar_dock = LineBarDock::Top;
                        }
                    }
                }
                "vis_source" => {
                    state.vis_source = crate::visualizer::VisualizerSource::from_str(v);
                }
                "vis_stream_url" => {
                    state.vis_stream_url = v.trim().to_string();
                }
                "vis_sync_ms" => {
                    if let Ok(ms) = v.trim().parse::<i32>() {
                        state.vis_sync_ms = ms.clamp(80, 2000);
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
    out.push_str(&format!("mini_layout={}\n", match state.mini_layout {
        MiniPlayerLayout::Widget => "widget",
        MiniPlayerLayout::LineBar => "line",
    }));
    if let Some([x, y]) = state.widget_pos {
        out.push_str(&format!("widget_pos={:.1},{:.1}\n", x, y));
    }
    if let Some([x, y]) = state.line_pos {
        out.push_str(&format!("line_pos={:.1},{:.1}\n", x, y));
    }
    if let Some(w) = state.line_width {
        out.push_str(&format!("line_width={:.1}\n", w));
    }
    if let Some(h) = state.line_height {
        out.push_str(&format!("line_height={:.1}\n", h));
    }
    out.push_str(&format!("always_on_top={}\n", state.always_on_top));
    if let Some(ref h) = state.host {
        out.push_str(&format!("host={}\n", h));
    }
    if let Some(ref p) = state.port {
        out.push_str(&format!("port={}\n", p));
    }
    if let Some([x, y]) = state.full_pos {
        out.push_str(&format!("full_pos={:.1},{:.1}\n", x, y));
    }
    if let Some([w, h]) = state.full_size {
        out.push_str(&format!("full_size={:.1},{:.1}\n", w, h));
    }
    out.push_str(&format!("theme={}\n", state.theme.as_str()));
    if let Some([r, g, b]) = state.custom_accent {
        out.push_str(&format!("custom_accent={},{},{}\n", r, g, b));
    }
    out.push_str(&format!("sidebar_collapsed={}\n", state.sidebar_collapsed));
    let dock_str = match state.line_bar_dock {
        LineBarDock::Top => "top",
        _ => "above_taskbar",
    };
    out.push_str(&format!("dock_mode={}\n", dock_str));
    out.push_str(&format!("dock_above_taskbar={}\n", state.line_bar_dock != LineBarDock::Top));
    out.push_str(&format!("vis_source={}\n", state.vis_source.as_str()));
    if !state.vis_stream_url.trim().is_empty() {
        out.push_str(&format!("vis_stream_url={}\n", state.vis_stream_url.trim()));
    }
    out.push_str(&format!("vis_sync_ms={}\n", state.vis_sync_ms));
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
    dir_art_cache: HashMap<String, egui::TextureHandle>,
    in_flight_art: HashSet<String>,
    failed_art: HashSet<String>,
    current_art_texture: Option<egui::TextureHandle>,

    // Artists Hierarchy View
    artists: Vec<ArtistCardData>,
    artist_filter: String,
    selected_artist: Option<String>,
    selected_artist_view: Option<ArtistCardData>,
    artist_albums: Vec<String>,
    selected_album: Option<String>,
    album_tracks: Vec<MpdSong>,

    // Dedicated Albums View
    all_albums: Vec<AlbumCardData>,
    all_albums_filter: String,
    selected_standalone_album: Option<String>,
    selected_album_view: Option<AlbumCardData>,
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
    vis_wave_smooth: [f32; crate::visualizer::WAVEFORM_POINTS],
    vis_source: crate::visualizer::VisualizerSource,
    vis_stream_url: String,
    vis_stream_draft: String,
    vis_sync_ms: i32,
    vis_engine: crate::visualizer::VisualizerEngine,
    vis_snap: crate::visualizer::VisualizerSnapshot,

    // UI Interactive helpers
    seeking_val: Option<f64>,
    last_volume_before_mute: u8,
    toasts: Vec<(String, Instant)>,
    scroll_to_playing: bool,
    last_status_received: Instant,
    mini_mode_frames: u32,
    pub mini_layout: MiniPlayerLayout,
    pub widget_pos: Option<Pos2>,
    pub line_pos: Option<Pos2>,
    pub line_width: Option<f32>,
    pub line_height: Option<f32>,
    pub full_pos: Option<Pos2>,
    pub full_size: Option<Vec2>,
    pub always_on_top: bool,
    pub theme: crate::theme::AppTheme,
    pub custom_accent: Color32,
    pub sidebar_collapsed: bool,
    pub line_bar_dock: LineBarDock,
    last_saved_state: Option<SavedWindowState>,

    // Windows System Media Transport Controls (SMTC) & Taskbar Hover Controls
    smtc: Option<crate::smtc::SmtcManager>,
    #[cfg(not(target_os = "windows"))]
    smtc_init_attempted: bool,
    taskbar: Option<crate::taskbar::TaskbarManager>,

    // Cross-platform Context Menu State (for non-Windows platforms like Linux)
    #[cfg(not(target_os = "windows"))]
    linux_ctx_menu_open: bool,
    #[cfg(not(target_os = "windows"))]
    linux_ctx_menu_pos: Pos2,
    #[cfg(not(target_os = "windows"))]
    linux_ctx_menu_mode: u8,
}

#[cfg(target_os = "windows")]
#[link(name = "user32")]
extern "system" {
    fn SystemParametersInfoW(ui_action: u32, ui_param: u32, pv_param: *mut std::ffi::c_void, f_win_ini: u32) -> i32;
    fn GetSystemMetrics(n_index: i32) -> i32;
}

#[cfg(target_os = "windows")]
pub fn get_display_bounds() -> (f32, f32) {
    unsafe {
        let w = GetSystemMetrics(0) as f32;
        let h = GetSystemMetrics(1) as f32;
        (w.max(800.0), h.max(600.0))
    }
}

#[cfg(not(target_os = "windows"))]
static LINUX_MONITOR_W: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1920);
#[cfg(not(target_os = "windows"))]
static LINUX_MONITOR_H: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1080);

#[cfg(not(target_os = "windows"))]
pub fn get_display_bounds() -> (f32, f32) {
    let w = LINUX_MONITOR_W.load(std::sync::atomic::Ordering::Relaxed) as f32;
    let h = LINUX_MONITOR_H.load(std::sync::atomic::Ordering::Relaxed) as f32;
    (w.max(800.0), h.max(600.0))
}

#[cfg(target_os = "windows")]
pub fn get_display_work_area() -> (f32, f32, f32, f32) {
    let mut rect = [0i32; 4];
    unsafe {
        if SystemParametersInfoW(0x0030, 0, rect.as_mut_ptr() as *mut std::ffi::c_void, 0) != 0 {
            let left = rect[0] as f32;
            let top = rect[1] as f32;
            let right = rect[2] as f32;
            let bottom = rect[3] as f32;
            if (right - left) > 400.0 && (bottom - top) > 300.0 {
                return (left, top, right, bottom);
            }
        }
        let w = GetSystemMetrics(0) as f32;
        let h = GetSystemMetrics(1) as f32;
        (0.0, 0.0, w.max(1920.0), (h - 48.0).max(1032.0))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn get_display_work_area() -> (f32, f32, f32, f32) {
    let (w, h) = get_display_bounds();
    (0.0, 0.0, w, (h - 48.0).max(300.0))
}

pub fn get_display_width() -> f32 {
    let (l, _, r, _) = get_display_work_area();
    (r - l).max(420.0)
}

impl MpdApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let saved_win = load_window_state();
        let mini_mode = saved_win.mini_mode;
        let mini_layout = saved_win.mini_layout;
        let widget_pos = saved_win.widget_pos.map(|[x, y]| Pos2::new(x, y));
        let line_pos = saved_win.line_pos.map(|[x, y]| Pos2::new(x, y));
        let full_pos = saved_win.full_pos.map(|[x, y]| Pos2::new(x, y));
        let full_size = saved_win.full_size.map(|[w, h]| Vec2::new(w, h));
        let always_on_top = saved_win.always_on_top;
        let line_bar_dock = saved_win.line_bar_dock;
        let line_pos = if let Some(p) = line_pos {
            Some(p)
        } else {
            match line_bar_dock {
                LineBarDock::Top => line_pos,
                _ => {
                    let (_, _, _, wa_bottom) = get_display_work_area();
                    let h = saved_win.line_height.unwrap_or(42.0).clamp(36.0, 120.0);
                    let cur_x = line_pos.map(|p| p.x).unwrap_or(0.0);
                    Some(Pos2::new(cur_x, wa_bottom - h))
                }
            }
        };

        let taskbar = None;
        let smtc = None;

        let mpd = MpdHandle::new();

        let default_host = saved_win.host.clone().unwrap_or_else(|| "192.168.29.3".to_string());
        let default_port = saved_win.port.clone().unwrap_or_else(|| "6600".to_string());
        mpd.send(MpdCommand::Connect {
            address: format!("{}:{}", default_host.trim(), default_port.trim()),
            password: None,
        });

        Self {
            mpd,
            host: default_host.clone(),
            port: default_port.clone(),
            password: String::new(),
            connection_status: ConnectionStatus::Connecting(format!("{}:{}", default_host.trim(), default_port.trim())),

            status: MpdStatus::default(),
            current_song: None,
            queue: Vec::new(),
            queue_filter: String::new(),
            outputs: Vec::new(),
            stats: MpdStats::default(),

            active_tab: ActiveTab::NowPlayingQueue,
            mini_mode,
            mini_layout,
            last_status_received: Instant::now(),
            mini_mode_frames: if mini_mode { 2 } else { 0 },
            widget_pos,
            line_pos,
            line_width: saved_win.line_width,
            line_height: saved_win.line_height,
            full_pos,
            full_size,
            always_on_top,
            line_bar_dock,
            theme: saved_win.theme,
            custom_accent: saved_win.custom_accent.map(|[r, g, b]| Color32::from_rgb(r, g, b)).unwrap_or_else(|| Color32::from_rgb(139, 92, 246)),
            sidebar_collapsed: saved_win.sidebar_collapsed,
            last_saved_state: None,
            smtc,
            #[cfg(not(target_os = "windows"))]
            smtc_init_attempted: false,
            taskbar,
            #[cfg(not(target_os = "windows"))]
            linux_ctx_menu_open: false,
            #[cfg(not(target_os = "windows"))]
            linux_ctx_menu_pos: Pos2::ZERO,
            #[cfg(not(target_os = "windows"))]
            linux_ctx_menu_mode: 0,

            art_textures: HashMap::new(),
            dir_art_cache: HashMap::new(),
            in_flight_art: HashSet::new(),
            failed_art: HashSet::new(),
            current_art_texture: None,

            artists: Vec::new(),
            artist_filter: String::new(),
            selected_artist: None,
            selected_artist_view: None,
            artist_albums: Vec::new(),
            selected_album: None,
            album_tracks: Vec::new(),

            all_albums: Vec::new(),
            all_albums_filter: String::new(),
            selected_standalone_album: None,
            selected_album_view: None,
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
            raw_console_log: Vec::new(),

            visualizer_mode: VisualizerMode::Waveform,
            vis_peaks: [0.0; 36],
            vis_bars: [0.0; 36],
            vis_wave_smooth: [0.0; crate::visualizer::WAVEFORM_POINTS],
            vis_source: saved_win.vis_source,
            vis_stream_url: saved_win.vis_stream_url.clone(),
            vis_stream_draft: saved_win.vis_stream_url.clone(),
            vis_sync_ms: saved_win.vis_sync_ms,
            vis_engine: {
                let mut eng = crate::visualizer::VisualizerEngine::new();
                eng.set_sync_delay_ms(saved_win.vis_sync_ms);
                eng.configure(saved_win.vis_source, &saved_win.vis_stream_url);
                eng
            },
            vis_snap: crate::visualizer::VisualizerSnapshot::default(),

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

    pub fn get_or_fetch_art(&mut self, file: &str) -> Option<egui::TextureHandle> {
        if file.is_empty() {
            return None;
        }
        if let Some(tex) = self.art_textures.get(file) {
            return Some(tex.clone());
        }
        // Check if directory already has loaded art
        if let Some(idx) = file.rfind('/') {
            let dir = &file[..idx];
            if let Some(tex) = self.dir_art_cache.get(dir) {
                return Some(tex.clone());
            }
        }
        if self.failed_art.contains(file) || self.in_flight_art.contains(file) {
            return None;
        }
        self.in_flight_art.insert(file.to_string());
        self.mpd.send(MpdCommand::FetchAlbumArt(file.to_string()));
        None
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
                        if let Some(tex) = self.art_textures.get(&s.file) {
                            self.current_art_texture = Some(tex.clone());
                        } else if let Some(idx) = s.file.rfind('/') {
                            if let Some(dir_tex) = self.dir_art_cache.get(&s.file[..idx]) {
                                self.current_art_texture = Some(dir_tex.clone());
                            } else {
                                self.current_art_texture = None;
                                if !self.failed_art.contains(&s.file) && !self.in_flight_art.contains(&s.file) && !s.file.is_empty() {
                                    self.in_flight_art.insert(s.file.clone());
                                    self.mpd.send(MpdCommand::FetchAlbumArt(s.file.clone()));
                                }
                            }
                        } else {
                            self.current_art_texture = None;
                            if !self.failed_art.contains(&s.file) && !self.in_flight_art.contains(&s.file) && !s.file.is_empty() {
                                self.in_flight_art.insert(s.file.clone());
                                self.mpd.send(MpdCommand::FetchAlbumArt(s.file.clone()));
                            }
                        }
                    } else {
                        self.current_art_texture = None;
                    }
                    let song_changed = self.current_song.as_ref().map(|x| &x.file) != song.as_ref().map(|x| &x.file);
                    self.current_song = song;
                    if song_changed {
                        self.vis_engine.flush_stream();
                    }
                }
                MpdEvent::AlbumArtLoaded { file, width, height, rgba } => {
                    self.in_flight_art.remove(&file);
                    let color_image = egui::ColorImage::from_rgba_unmultiplied([width, height], &rgba);
                    let texture = ctx.load_texture(&format!("art_{}", file), color_image, Default::default());
                    if self.current_song.as_ref().map(|s| &s.file) == Some(&file) {
                        self.current_art_texture = Some(texture.clone());
                    }
                    if let Some(idx) = file.rfind('/') {
                        let dir = &file[..idx];
                        self.dir_art_cache.insert(dir.to_string(), texture.clone());
                    }
                    self.art_textures.insert(file, texture);
                }
                MpdEvent::AlbumArtFailed { file } => {
                    self.in_flight_art.remove(&file);
                    self.failed_art.insert(file.clone());
                    if self.current_song.as_ref().map(|s| &s.file) == Some(&file) {
                        self.current_art_texture = None;
                    }
                }
                MpdEvent::QueueUpdated(queue) => {
                    self.queue = queue;
                }
                MpdEvent::ArtistsLoaded(artists) => {
                    if self.selected_artist.is_none() {
                        if let Some(first) = artists.first() {
                            self.selected_artist = Some(first.name.clone());
                            self.mpd.send(MpdCommand::ListAlbums(first.name.clone()));
                        }
                    }
                    self.artists = artists;
                }
                MpdEvent::AllAlbumsLoaded(albums) => {
                    if self.selected_standalone_album.is_none() {
                        if let Some(first) = albums.first() {
                            self.selected_standalone_album = Some(first.name.clone());
                            self.mpd.send(MpdCommand::ListAlbumTracks(first.name.clone()));
                        }
                    }
                    self.all_albums = albums;
                }
                MpdEvent::AlbumsLoaded { artist, albums } => {
                    if self.selected_artist.as_deref() == Some(artist.as_str()) {
                        if self.selected_album.is_none() {
                            if let Some(first) = albums.first() {
                                self.selected_album = Some(first.clone());
                                self.mpd.send(MpdCommand::ListAlbumTracks(first.clone()));
                            }
                        }
                        self.artist_albums = albums;
                    }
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
                    let has_httpd = outputs.iter().any(|o| o.enabled && o.plugin == "httpd");
                    self.outputs = outputs;
                    if has_httpd && self.vis_stream_url.trim().is_empty() && !self.host.trim().is_empty() {
                        let auto_url = format!("http://{}:8000", self.host.trim());
                        self.vis_stream_url = auto_url.clone();
                        self.vis_stream_draft = auto_url;
                        let desired = if self.visualizer_mode == VisualizerMode::Off {
                            crate::visualizer::VisualizerSource::Procedural
                        } else {
                            self.vis_source
                        };
                        self.vis_engine.configure(desired, &self.vis_stream_url);
                    }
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

    #[inline]
    pub fn colors(&self) -> crate::theme::ThemeColors {
        if self.theme == crate::theme::AppTheme::Custom {
            crate::theme::AppTheme::custom_colors(self.custom_accent)
        } else {
            self.theme.colors()
        }
    }

    #[inline]
    pub fn theme_idx(&self) -> u8 {
        match self.theme {
            crate::theme::AppTheme::EmeraldDark => 0,
            crate::theme::AppTheme::CyberNeon => 1,
            crate::theme::AppTheme::NordicFrost => 2,
            crate::theme::AppTheme::RosePine => 3,
            crate::theme::AppTheme::OledBlack => 4,
            crate::theme::AppTheme::Synthwave => 5,
            crate::theme::AppTheme::Gruvbox => 6,
            crate::theme::AppTheme::Custom => 7,
        }
    }

    pub fn sync_egui_visuals(&self, ctx: &egui::Context) {
        let tc = self.colors();
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = tc.bg_card;
        visuals.panel_fill = tc.bg_app;
        visuals.extreme_bg_color = tc.bg_recessed;
        visuals.selection.bg_fill = tc.accent_subtle;
        visuals.selection.stroke = egui::Stroke::new(1.0_f32, tc.accent);

        visuals.window_rounding = egui::Rounding::same(10.0);
        visuals.menu_rounding = egui::Rounding::same(8.0);

        visuals.widgets.noninteractive.bg_fill = tc.bg_card;
        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, tc.border);
        visuals.widgets.noninteractive.rounding = egui::Rounding::same(6.0);

        visuals.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 10);
        visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
        visuals.widgets.inactive.rounding = egui::Rounding::same(6.0);
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, tc.text_secondary);

        visuals.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 20);
        visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
        visuals.widgets.hovered.rounding = egui::Rounding::same(6.0);
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);

        visuals.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 32);
        visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
        visuals.widgets.active.rounding = egui::Rounding::same(6.0);
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);

        ctx.set_visuals(visuals);
    }

    pub fn save_window_state(&mut self) {
        let current_accent = [self.custom_accent.r(), self.custom_accent.g(), self.custom_accent.b()];
        let state = SavedWindowState {
            mini_mode: self.mini_mode,
            mini_layout: self.mini_layout,
            widget_pos: self.widget_pos.map(|p| [p.x, p.y]),
            line_pos: self.line_pos.map(|p| [p.x, p.y]),
            line_width: self.line_width,
            line_height: self.line_height,
            full_pos: self.full_pos.map(|p| [p.x, p.y]),
            full_size: self.full_size.map(|s| [s.x, s.y]),
            always_on_top: self.always_on_top,
            host: Some(self.host.clone()),
            port: Some(self.port.clone()),
            theme: self.theme,
            custom_accent: Some(current_accent),
            sidebar_collapsed: self.sidebar_collapsed,
            line_bar_dock: self.line_bar_dock,
            vis_source: self.vis_source,
            vis_stream_url: self.vis_stream_url.clone(),
            vis_sync_ms: self.vis_sync_ms,
        };
        if self.last_saved_state.as_ref() == Some(&state) {
            return;
        }
        self.last_saved_state = Some(state.clone());
        save_window_state_to_file(&state);
    }

    pub fn handle_context_menu_action(&mut self, ctx: &egui::Context, cmd: u32) {
        match cmd {
            1 => self.mpd.send(MpdCommand::ToggleRandom(!self.status.random)),
            2 => self.mpd.send(MpdCommand::ToggleRepeat(!self.status.repeat)),
            3 => self.mpd.send(MpdCommand::Previous),
            4 => self.mpd.send(MpdCommand::TogglePause),
            5 => self.mpd.send(MpdCommand::Next),
            6 => {
                if self.status.volume == 0 {
                    let restore = if self.last_volume_before_mute > 0 { self.last_volume_before_mute } else { 25 };
                    self.mpd.send(MpdCommand::SetVolume(restore));
                } else {
                    self.last_volume_before_mute = self.status.volume.max(0) as u8;
                    self.mpd.send(MpdCommand::SetVolume(0));
                }
            }
            7 => {
                self.always_on_top = !self.always_on_top;
                let level = if self.always_on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                if let Some(ref tb) = self.taskbar {
                    crate::taskbar::set_window_topmost(tb.hwnd(), self.always_on_top);
                }
                self.save_window_state();
            }
            8 => {
                // Switch to Line Bar mode
                if !self.mini_mode {
                    self.mini_layout = MiniPlayerLayout::LineBar;
                    self.set_mini_mode(ctx, true);
                } else if self.mini_layout != MiniPlayerLayout::LineBar {
                    self.mini_layout = MiniPlayerLayout::LineBar;
                    self.mini_mode_frames = 5;
                    self.apply_viewport_for_current_mode(ctx);
                    self.save_window_state();
                }
            }
            9 => {
                // Restore Full Player
                self.set_mini_mode(ctx, false);
            }
            10 => {
                // Close Application
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            11 => {
                // Switch to Compact Widget mode
                if !self.mini_mode {
                    self.mini_layout = MiniPlayerLayout::Widget;
                    self.set_mini_mode(ctx, true);
                } else if self.mini_layout != MiniPlayerLayout::Widget {
                    self.mini_layout = MiniPlayerLayout::Widget;
                    self.mini_mode_frames = 5;
                    self.apply_viewport_for_current_mode(ctx);
                    self.save_window_state();
                }
            }
            12 => {
                // Width: Full Screen (100%)
                let (wa_l, wa_top, _wa_r, wa_bottom) = get_display_work_area();
                let (screen_w, _screen_h) = get_display_bounds();
                self.line_width = Some(screen_w);
                let h = self.line_height.unwrap_or(42.0).clamp(36.0, 120.0);
                let cur_y = match self.line_bar_dock {
                    LineBarDock::Top => self.line_pos.map(|p| p.y).unwrap_or(wa_top),
                    _ => wa_bottom - h,
                };
                self.line_pos = Some(Pos2::new(wa_l, cur_y));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(screen_w, h)));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(wa_l, cur_y)));
                self.save_window_state();
            }
            13 => {
                // Width: Wide (1200 px)
                let (wa_l, wa_top, wa_r, wa_bottom) = get_display_work_area();
                let (screen_w, _screen_h) = get_display_bounds();
                let target_w = 1200.0_f32.min(screen_w);
                self.line_width = Some(target_w);
                let cur_x = self.line_pos.map(|p| p.x).unwrap_or(wa_l + (screen_w - target_w) * 0.5);
                let h = self.line_height.unwrap_or(42.0).clamp(36.0, 120.0);
                let cur_y = match self.line_bar_dock {
                    LineBarDock::Top => self.line_pos.map(|p| p.y).unwrap_or(wa_top),
                    _ => wa_bottom - h,
                };
                let clamped_x = cur_x.min(wa_r - target_w).max(wa_l);
                self.line_pos = Some(Pos2::new(clamped_x, cur_y));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(target_w, h)));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(clamped_x, cur_y)));
                self.save_window_state();
            }
            14 => {
                // Width: Medium (850 px)
                let (wa_l, wa_top, wa_r, wa_bottom) = get_display_work_area();
                let (screen_w, _screen_h) = get_display_bounds();
                let target_w = 850.0_f32.min(screen_w);
                self.line_width = Some(target_w);
                let cur_x = self.line_pos.map(|p| p.x).unwrap_or(wa_l + (screen_w - target_w) * 0.5);
                let h = self.line_height.unwrap_or(42.0).clamp(36.0, 120.0);
                let cur_y = match self.line_bar_dock {
                    LineBarDock::Top => self.line_pos.map(|p| p.y).unwrap_or(wa_top),
                    _ => wa_bottom - h,
                };
                let clamped_x = cur_x.min(wa_r - target_w).max(wa_l);
                self.line_pos = Some(Pos2::new(clamped_x, cur_y));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(target_w, h)));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(clamped_x, cur_y)));
                self.save_window_state();
            }
            15 => {
                // Width: Compact (580 px)
                let (wa_l, wa_top, wa_r, wa_bottom) = get_display_work_area();
                let (screen_w, _screen_h) = get_display_bounds();
                let target_w = 580.0_f32.min(screen_w);
                self.line_width = Some(target_w);
                let cur_x = self.line_pos.map(|p| p.x).unwrap_or(wa_l + (screen_w - target_w) * 0.5);
                let h = self.line_height.unwrap_or(42.0).clamp(36.0, 120.0);
                let cur_y = match self.line_bar_dock {
                    LineBarDock::Top => self.line_pos.map(|p| p.y).unwrap_or(wa_top),
                    _ => wa_bottom - h,
                };
                let clamped_x = cur_x.min(wa_r - target_w).max(wa_l);
                self.line_pos = Some(Pos2::new(clamped_x, cur_y));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(target_w, h)));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(clamped_x, cur_y)));
                self.save_window_state();
            }
            16 => {
                // Center Bar Horizontally
                let (wa_l, wa_top, _wa_r, wa_bottom) = get_display_work_area();
                let (screen_w, _screen_h) = get_display_bounds();
                let w = self.line_width.unwrap_or(screen_w).clamp(420.0, screen_w);
                let new_x = (wa_l + (screen_w - w) * 0.5).max(wa_l);
                let h = self.line_height.unwrap_or(42.0).clamp(36.0, 120.0);
                let y = match self.line_bar_dock {
                    LineBarDock::Top => self.line_pos.map(|p| p.y).unwrap_or(wa_top),
                    _ => wa_bottom - h,
                };
                self.line_pos = Some(Pos2::new(new_x, y));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(new_x, y)));
                self.save_window_state();
            }
            17 | 18 => {
                // Toggle Dock on Top of Taskbar (Resting on Taskbar)
                self.line_bar_dock = if self.line_bar_dock == LineBarDock::Top {
                    LineBarDock::AboveTaskbar
                } else {
                    LineBarDock::Top
                };
                self.apply_line_bar_dock(ctx);
                self.save_window_state();
            }
            19 => {
                // Dock at Screen Top
                self.line_bar_dock = LineBarDock::Top;
                self.apply_line_bar_dock(ctx);
                self.save_window_state();
            }
            20 => { self.theme = crate::theme::AppTheme::EmeraldDark; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            21 => { self.theme = crate::theme::AppTheme::CyberNeon; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            22 => { self.theme = crate::theme::AppTheme::NordicFrost; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            23 => { self.theme = crate::theme::AppTheme::RosePine; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            24 => { self.theme = crate::theme::AppTheme::OledBlack; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            25 => { self.theme = crate::theme::AppTheme::Synthwave; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            26 => { self.theme = crate::theme::AppTheme::Gruvbox; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            27 => { self.theme = crate::theme::AppTheme::Custom; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            30 => { self.custom_accent = Color32::from_rgb(139, 92, 246); self.theme = crate::theme::AppTheme::Custom; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            31 => { self.custom_accent = Color32::from_rgb(249, 115, 22); self.theme = crate::theme::AppTheme::Custom; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            32 => { self.custom_accent = Color32::from_rgb(245, 158, 11); self.theme = crate::theme::AppTheme::Custom; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            33 => { self.custom_accent = Color32::from_rgb(239, 68, 68); self.theme = crate::theme::AppTheme::Custom; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            34 => { self.custom_accent = Color32::from_rgb(16, 185, 129); self.theme = crate::theme::AppTheme::Custom; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            35 => { self.custom_accent = Color32::from_rgb(6, 182, 212); self.theme = crate::theme::AppTheme::Custom; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            36 => { self.custom_accent = Color32::from_rgb(236, 72, 153); self.theme = crate::theme::AppTheme::Custom; self.sync_egui_visuals(ctx); self.save_window_state(); ctx.request_repaint(); }
            _ => {}
        }
    }

    pub fn apply_line_bar_dock(&mut self, ctx: &egui::Context) {
        let (wa_l, wa_top, wa_r, wa_bottom) = get_display_work_area();
        let (screen_w, _screen_h) = get_display_bounds();
        let width = self.line_width.unwrap_or(screen_w).clamp(420.0, screen_w);
        let height = self.line_height.unwrap_or(42.0).clamp(36.0, 120.0);
        let cur_x = self.line_pos.map(|p| p.x).unwrap_or(wa_l + (screen_w - width) * 0.5).clamp(wa_l, (wa_r - width).max(wa_l));
        let target_y = match self.line_bar_dock {
            LineBarDock::Top => wa_top,
            _ => {
                self.always_on_top = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
                wa_bottom - height
            }
        };
        self.line_pos = Some(Pos2::new(cur_x, target_y));
        if self.mini_mode && self.mini_layout == MiniPlayerLayout::LineBar {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(width, height)));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(cur_x, target_y)));
            if let Some(tb) = &self.taskbar {
                crate::taskbar::ensure_window_topmost(tb.hwnd());
            }
            ctx.request_repaint();
        }
    }

    pub fn apply_viewport_for_current_mode(&mut self, ctx: &egui::Context) {
        if self.mini_mode {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
            let level = if self.always_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));

            match self.mini_layout {
                MiniPlayerLayout::Widget => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(false));
                    let target_size = egui::vec2(520.0, 136.0);
                    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(target_size));
                    ctx.send_viewport_cmd(egui::ViewportCommand::MaxInnerSize(target_size));
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(target_size));
                    if let Some(pos) = self.widget_pos {
                        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
                    }
                }
                MiniPlayerLayout::LineBar => {
                    // LineBar is both horizontally and vertically resizable (width 420px to screen_w, height 36px to 120px)
                    ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(420.0, 36.0)));
                    let (wa_l, wa_top, _wa_r, wa_bottom) = get_display_work_area();
                    let (screen_w, _screen_h) = get_display_bounds();
                    ctx.send_viewport_cmd(egui::ViewportCommand::MaxInnerSize(egui::vec2(screen_w, 120.0)));
                    let width = self.line_width.unwrap_or(screen_w).clamp(420.0, screen_w);
                    let height = self.line_height.unwrap_or(42.0).clamp(36.0, 120.0);
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(width, height)));
                    let target_y = self.line_pos.map(|p| p.y).unwrap_or_else(|| {
                        match self.line_bar_dock {
                            LineBarDock::Top => wa_top,
                            _ => wa_bottom - height,
                        }
                    });
                    let target_x = self.line_pos.map(|p| p.x).unwrap_or(wa_l + (screen_w - width) * 0.5);
                    self.line_pos = Some(Pos2::new(target_x, target_y));
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(target_x, target_y)));
                    if let Some(tb) = &self.taskbar {
                        crate::taskbar::ensure_window_topmost(tb.hwnd());
                    }
                }
            };
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
            let level = if self.always_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
            ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(680.0, 480.0)));
            ctx.send_viewport_cmd(egui::ViewportCommand::MaxInnerSize(egui::vec2(10000.0, 10000.0)));
            let size = self.full_size.unwrap_or(egui::vec2(1180.0, 740.0));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            if let Some(pos) = self.full_pos {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            }
            if let Some(tb) = &self.taskbar {
                crate::taskbar::set_window_topmost(tb.hwnd(), self.always_on_top);
            }
        }
    }

    pub fn toggle_mini_layout(&mut self, ctx: &egui::Context) {
        if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
            match self.mini_layout {
                MiniPlayerLayout::Widget => self.widget_pos = Some(rect.min),
                MiniPlayerLayout::LineBar => self.line_pos = Some(rect.min),
            }
        }
        self.mini_layout = match self.mini_layout {
            MiniPlayerLayout::Widget => MiniPlayerLayout::LineBar,
            MiniPlayerLayout::LineBar => MiniPlayerLayout::Widget,
        };
        self.mini_mode_frames = 5;
        self.apply_viewport_for_current_mode(ctx);
        self.save_window_state();
    }

    pub fn set_mini_mode(&mut self, ctx: &egui::Context, mini: bool) {
        if self.mini_mode == mini {
            return;
        }

        // Save current position of the mode we are leaving
        if let Some(rect) = ctx.input(|i| i.viewport().outer_rect) {
            if self.mini_mode {
                match self.mini_layout {
                    MiniPlayerLayout::Widget => self.widget_pos = Some(rect.min),
                    MiniPlayerLayout::LineBar => self.line_pos = Some(rect.min),
                }
            } else if rect.height() > 200.0 {
                self.full_pos = Some(rect.min);
                if let Some(inner) = ctx.input(|i| i.viewport().inner_rect) {
                    if inner.height() > 200.0 {
                        self.full_size = Some(inner.size());
                    }
                }
            }
        }

        self.mini_mode = mini;
        self.mini_mode_frames = 10;
        self.apply_viewport_for_current_mode(ctx);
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
        } else if input.key_pressed(egui::Key::Tab) && self.mini_mode {
            self.toggle_mini_layout(ctx);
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

    fn update_visualizer_physics(&mut self, dt: f32) {
        let desired_source = if self.visualizer_mode == VisualizerMode::Off {
            crate::visualizer::VisualizerSource::Procedural
        } else {
            self.vis_source
        };
        self.vis_engine.set_sync_delay_ms(self.vis_sync_ms);
        self.vis_engine.configure(desired_source, &self.vis_stream_url);
        self.vis_snap = self.vis_engine.snapshot();

        let is_mpd_playing = self.status.state == PlayState::Play;
        let time = self.status.elapsed as f32;
        let use_procedural_fallback = !self.vis_snap.is_live
            && matches!(
                self.vis_source,
                crate::visualizer::VisualizerSource::Auto | crate::visualizer::VisualizerSource::Procedural
            );

        // Smooth frame-rate independent ballistics (prevents single-frame fizz/shimmer)
        let alpha_up = 1.0 - (-dt / 0.024).exp();
        let alpha_down = 1.0 - (-dt / 0.145).exp();
        let peak_drop = 0.42 * dt;

        for i in 0..36 {
            let target = if self.vis_snap.is_live {
                self.vis_snap.bands[i].clamp(0.0, 1.0)
            } else if use_procedural_fallback && is_mpd_playing {
                let freq = (i as f32 + 1.0) * 0.45;
                let harmonic = (time * 5.0 * freq).sin() * 0.5 + 0.5;
                let bass_boost = if i < 6 { 0.35 } else { 0.1 };
                let noise = ((time * 12.0 + i as f32 * 3.7).cos() * 0.25).abs();
                ((harmonic + bass_boost + noise) * 0.85).clamp(0.05, 1.0)
            } else {
                0.0
            };

            let prev = self.vis_bars[i];
            let alpha = if target > prev { alpha_up } else { alpha_down };
            self.vis_bars[i] = (prev + (target - prev) * alpha).clamp(0.0, 1.0);

            // Peak hold with smooth gravity
            if self.vis_bars[i] > self.vis_peaks[i] {
                self.vis_peaks[i] = self.vis_bars[i];
            } else {
                self.vis_peaks[i] = (self.vis_peaks[i] - peak_drop).max(0.0);
            }
        }

        // Gentle temporal smoothing for live oscilloscope waveform
        let wave_alpha = 1.0 - (-dt / 0.020).exp();
        for i in 0..crate::visualizer::WAVEFORM_POINTS {
            let target_w = if self.vis_snap.is_live { self.vis_snap.waveform[i] } else { 0.0 };
            self.vis_wave_smooth[i] += (target_w - self.vis_wave_smooth[i]) * wave_alpha;
        }
    }
}

impl eframe::App for MpdApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        static FRAME_COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let f = FRAME_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        static TOUR_STAGE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if std::env::var("CAPTURE_TOUR").is_ok() {
            let stage = TOUR_STAGE.load(std::sync::atomic::Ordering::SeqCst);
            match stage {
                0 if f == 18 => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                }
                1 if f >= 45 => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                }
                2 if f >= 65 => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                }
                3 if f >= 90 => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                }
                4 if f >= 110 => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                }
                _ => {}
            }

            ctx.input(|i| {
                for event in &i.raw.events {
                    if let egui::Event::Screenshot { image, .. } = event {
                        let w = image.width() as u32;
                        let h = image.height() as u32;
                        let pixels: Vec<u8> = image.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b(), c.a()]).collect();
                        if let Some(rgba) = image::RgbaImage::from_raw(w, h, pixels) {
                            let dir = "C:\\Users\\Admin\\.gemini\\antigravity\\brain\\aad307e0-f24e-489a-adbe-b4ba2a26aed2";
                            let stage = TOUR_STAGE.load(std::sync::atomic::Ordering::SeqCst);
                            match stage {
                                0 => {
                                    let _ = rgba.save(format!("{}\\tab_now_playing.png", dir));
                                    TOUR_STAGE.store(1, std::sync::atomic::Ordering::SeqCst);
                                }
                                1 => {
                                    let _ = rgba.save(format!("{}\\tab_albums.png", dir));
                                    TOUR_STAGE.store(2, std::sync::atomic::Ordering::SeqCst);
                                }
                                2 => {
                                    let _ = rgba.save(format!("{}\\tab_album_details.png", dir));
                                    TOUR_STAGE.store(3, std::sync::atomic::Ordering::SeqCst);
                                }
                                3 => {
                                    let _ = rgba.save(format!("{}\\tab_artists.png", dir));
                                    TOUR_STAGE.store(4, std::sync::atomic::Ordering::SeqCst);
                                }
                                4 => {
                                    let _ = rgba.save(format!("{}\\tab_artist_details.png", dir));
                                    std::process::exit(0);
                                }
                                _ => {}
                            }
                        }
                    }
                }
            });

            // Stage transitions on the app state
            let current_stage = TOUR_STAGE.load(std::sync::atomic::Ordering::SeqCst);
            if current_stage == 1 && self.active_tab != ActiveTab::Albums {
                self.active_tab = ActiveTab::Albums;
                self.selected_album_view = None;
            } else if current_stage == 2 && self.selected_album_view.is_none() {
                if let Some(first) = self.all_albums.first().cloned() {
                    self.selected_album_view = Some(first.clone());
                    self.selected_standalone_album = Some(first.name.clone());
                    self.mpd.send(MpdCommand::ListAlbumTracks(first.name));
                }
            } else if current_stage == 3 && self.active_tab != ActiveTab::Artists {
                self.active_tab = ActiveTab::Artists;
                self.selected_artist_view = None;
            } else if current_stage == 4 && self.selected_artist_view.is_none() {
                if let Some(first) = self.artists.first().cloned() {
                    self.selected_artist_view = Some(first.clone());
                    self.selected_artist = Some(first.name.clone());
                    self.mpd.send(MpdCommand::ListAlbums(first.name));
                }
            }
        }


        if std::env::var("CAPTURE_MINI_SHOT").is_ok() {
            static MINI_STAGE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let stage = MINI_STAGE.load(std::sync::atomic::Ordering::SeqCst);
            match stage {
                0 => {
                    self.mini_mode = true;
                    self.mini_layout = MiniPlayerLayout::Widget;
                    self.apply_viewport_for_current_mode(ctx);
                    MINI_STAGE.store(1, std::sync::atomic::Ordering::SeqCst);
                }
                1 if f == 25 => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                }
                2 => {
                    self.mini_layout = MiniPlayerLayout::LineBar;
                    self.apply_viewport_for_current_mode(ctx);
                    MINI_STAGE.store(3, std::sync::atomic::Ordering::SeqCst);
                }
                3 if f == 55 => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                }
                _ => {}
            }

            ctx.input(|i| {
                for event in &i.raw.events {
                    if let egui::Event::Screenshot { image, .. } = event {
                        let w = image.width() as u32;
                        let h = image.height() as u32;
                        let pixels: Vec<u8> = image.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b(), c.a()]).collect();
                        if let Some(rgba) = image::RgbaImage::from_raw(w, h, pixels) {
                            let dir = "C:\\Users\\Admin\\.gemini\\antigravity\\brain\\aad307e0-f24e-489a-adbe-b4ba2a26aed2";
                            let current_stage = MINI_STAGE.load(std::sync::atomic::Ordering::SeqCst);
                            if current_stage == 1 {
                                let _ = rgba.save(format!("{}\\tab_mini_widget.png", dir));
                                MINI_STAGE.store(2, std::sync::atomic::Ordering::SeqCst);
                            } else if current_stage == 3 {
                                let _ = rgba.save(format!("{}\\tab_mini_linebar.png", dir));
                                std::process::exit(0);
                            }
                        }
                    }
                }
            });
        }

        self.process_events(ctx);
        self.handle_keyboard_shortcuts(ctx);

        // Windows SMTC Hardware Media Key Handling
        if let Some(ref smtc) = self.smtc {
            for event in smtc.poll_events() {
                match event {
                    souvlaki::MediaControlEvent::Play => self.mpd.send(MpdCommand::Play),
                    souvlaki::MediaControlEvent::Pause => self.mpd.send(MpdCommand::Pause),
                    souvlaki::MediaControlEvent::Toggle => self.mpd.send(MpdCommand::TogglePause),
                    souvlaki::MediaControlEvent::Next => self.mpd.send(MpdCommand::Next),
                    souvlaki::MediaControlEvent::Previous => self.mpd.send(MpdCommand::Previous),
                    souvlaki::MediaControlEvent::Stop => self.mpd.send(MpdCommand::Stop),
                    _ => {}
                }
            }
        }

        // Sync Metadata & Playback with Windows SMTC
        let elapsed = self.current_elapsed();
        let duration = self.current_duration();
        let is_playing = self.status.state == PlayState::Play;
        let title = self.current_song.as_ref().map(|s| s.display_title()).unwrap_or("");
        let artist = self.current_song.as_ref().map(|s| s.display_artist()).unwrap_or("");
        let album = self.current_song.as_ref().map(|s| s.display_album()).unwrap_or("");
        let cover_path = self.current_song.as_ref().map(|s| {
            crate::mpd::client::cache_art_dir().join(crate::mpd::client::hash_art_file(&s.file))
        });

        if let Some(ref mut smtc) = self.smtc {
            smtc.sync(is_playing, title, artist, album, cover_path.as_deref(), elapsed, duration);
        }

        // Initialize Taskbar Manager and SMTC once the application window is created and visible
        #[cfg(target_os = "windows")]
        if self.taskbar.is_none() {
            if let Some(tb) = crate::taskbar::TaskbarManager::new() {
                let hwnd = tb.hwnd();
                crate::taskbar::set_window_topmost(hwnd, self.always_on_top);
                self.smtc = crate::smtc::SmtcManager::new(hwnd);
                self.taskbar = Some(tb);
            }
        }
        #[cfg(not(target_os = "windows"))]
        if !self.smtc_init_attempted {
            self.smtc_init_attempted = true;
            self.smtc = crate::smtc::SmtcManager::new(std::ptr::null_mut());
        }

        #[cfg(not(target_os = "windows"))]
        if let Some(mon_size) = ctx.input(|i| i.viewport().monitor_size) {
            if mon_size.x >= 640.0 && mon_size.y >= 400.0 {
                LINUX_MONITOR_W.store(mon_size.x.round() as u32, std::sync::atomic::Ordering::Relaxed);
                LINUX_MONITOR_H.store(mon_size.y.round() as u32, std::sync::atomic::Ordering::Relaxed);
            }
        }

        // Handle Taskbar Thumbnail Toolbar & Global System Hotkeys
        if let Some(ref taskbar) = self.taskbar {
            for cmd in taskbar.poll_commands() {
                match cmd {
                    crate::taskbar::TaskbarCommand::Previous => self.mpd.send(MpdCommand::Previous),
                    crate::taskbar::TaskbarCommand::TogglePlay => self.mpd.send(MpdCommand::TogglePause),
                    crate::taskbar::TaskbarCommand::Next => self.mpd.send(MpdCommand::Next),
                    crate::taskbar::TaskbarCommand::VolumeUp => {
                        let cur_vol = if self.status.volume >= 0 { self.status.volume as u8 } else { 50 };
                        self.mpd.send(MpdCommand::SetVolume((cur_vol + 5).min(100)));
                    }
                    crate::taskbar::TaskbarCommand::VolumeDown => {
                        let cur_vol = if self.status.volume >= 0 { self.status.volume as u8 } else { 50 };
                        self.mpd.send(MpdCommand::SetVolume(cur_vol.saturating_sub(5)));
                    }
                    crate::taskbar::TaskbarCommand::ToggleMini => {
                        self.set_mini_mode(ctx, !self.mini_mode);
                    }
                }
            }
        }

        // Sync Taskbar Hover Artwork Thumbnail, Layout Mode & Playback State
        if let Some(ref mut taskbar) = self.taskbar {
            let mode_num = if !self.mini_mode {
                0u8
            } else {
                match self.mini_layout {
                    MiniPlayerLayout::LineBar => 1u8,
                    MiniPlayerLayout::Widget => 2u8,
                }
            };
            taskbar.set_layout_mode(mode_num);
            taskbar.sync(is_playing, cover_path.as_deref());
            let is_paused = self.status.state == PlayState::Pause;
            let elapsed_secs = self.status.elapsed.max(0.0) as u64;
            let total_secs = self.status.duration.max(0.0) as u64;
            taskbar.update_progress(is_playing, is_paused, elapsed_secs, total_secs);
        }

        let dt = ctx.input(|i| i.stable_dt).clamp(0.004, 0.05);
        self.update_visualizer_physics(dt);

        let active_repaint_ms = if self.status.state == PlayState::Play || self.vis_snap.is_live { 16 } else { 100 };
        ctx.request_repaint_after(Duration::from_millis(active_repaint_ms));

        // Track and remember window positions when moved or resized
        let outer_rect = ctx.input(|i| i.viewport().outer_rect);
        let inner_rect = ctx.input(|i| i.viewport().inner_rect);

        if let Some(rect) = outer_rect {
            if rect.min.x > -2000.0 && rect.min.y > -2000.0 {
                if self.mini_mode {
                    if self.mini_mode_frames == 0 {
                        match self.mini_layout {
                            MiniPlayerLayout::Widget => {
                                let moved = self.widget_pos.map(|p| (p - rect.min).length() > 2.0).unwrap_or(true);
                                if moved {
                                    self.widget_pos = Some(rect.min);
                                    self.save_window_state();
                                }
                            }
                            MiniPlayerLayout::LineBar => {
                                let moved = self.line_pos.map(|p| (p - rect.min).length() > 2.0).unwrap_or(true);
                                let mut changed = false;
                                if moved {
                                    self.line_pos = Some(rect.min);
                                    changed = true;
                                }
                                if let Some(inner) = inner_rect {
                                    let w = inner.width().clamp(420.0, 10000.0);
                                    if (self.line_width.unwrap_or(w) - w).abs() > 2.0 {
                                        self.line_width = Some(w);
                                        changed = true;
                                    }
                                    let h = inner.height().clamp(36.0, 120.0);
                                    if (self.line_height.unwrap_or(42.0) - h).abs() > 1.5 {
                                        self.line_height = Some(h);
                                        changed = true;
                                    }
                                }
                                if changed {
                                    self.save_window_state();
                                }
                            }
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

        // Mini Mode View (Dual Modes: Compact Widget or Ultra-Thin Line Bar)
        if self.mini_mode {
            if self.mini_mode_frames > 0 {
                self.mini_mode_frames -= 1;
                self.apply_viewport_for_current_mode(ctx);
                ctx.request_repaint();
            }
            self.render_mini_mode(ctx);
            #[cfg(not(target_os = "windows"))]
            self.render_linux_context_menu(ctx);
            return;
        }

        #[cfg(not(target_os = "windows"))]
        self.handle_linux_window_resize_edges(ctx);

        let c = self.colors();

        // 0. App-Native Custom Window Title Bar & Header (Linear / Zed Dev-App Chrome)
        egui::TopBottomPanel::top("app_custom_title_bar")
            .exact_height(36.0)
            .frame(
                egui::Frame::none()
                    .fill(c.bg_header)
                    .inner_margin(egui::Margin::symmetric(12.0, 0.0)),
            )
            .show(ctx, |ui| {
                let bar_rect = ui.max_rect();

                // 1px hairline bottom divider
                ui.painter().hline(
                    bar_rect.x_range(),
                    bar_rect.bottom(),
                    Stroke::new(1.0_f32, c.border),
                );

                // Drag area excludes top 4px so top-border resize works cleanly
                let drag_rect = Rect::from_min_max(
                    Pos2::new(bar_rect.left(), bar_rect.top() + 4.0),
                    bar_rect.max,
                );
                let title_resp = ui.interact(drag_rect, ui.id().with("titlebar_drag"), egui::Sense::click_and_drag());
                if title_resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if title_resp.double_clicked() {
                    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                }

                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    // Sidebar Toggle Button (IDE PanelLeft geometric icon)
                    let (side_btn_rect, side_btn_resp) = ui.allocate_exact_size(Vec2::new(26.0, 24.0), egui::Sense::click());
                    let side_hov = side_btn_resp.hovered();
                    let side_bg = if side_hov { Color32::from_rgba_unmultiplied(255, 255, 255, 14) } else { Color32::TRANSPARENT };
                    ui.painter().rect_filled(side_btn_rect, Rounding::same(5.0), side_bg);
                    let side_fg = if side_hov { Color32::WHITE } else { c.text_secondary };
                    let panel_box = Rect::from_center_size(side_btn_rect.center(), Vec2::new(13.0, 11.0));
                    ui.painter().rect_stroke(panel_box, Rounding::same(2.0), Stroke::new(1.2_f32, side_fg));
                    ui.painter().vline(panel_box.left() + 4.2, panel_box.y_range(), Stroke::new(1.1_f32, side_fg));
                    if !self.sidebar_collapsed {
                        let fill_sb = Rect::from_min_max(
                            panel_box.min + Vec2::new(1.2, 1.2),
                            Pos2::new(panel_box.left() + 3.6, panel_box.bottom() - 1.2),
                        );
                        ui.painter().rect_filled(fill_sb, Rounding::same(0.5), c.accent);
                    }
                    if side_btn_resp.on_hover_text(if self.sidebar_collapsed { "Expand Sidebar" } else { "Collapse Sidebar" }).clicked() {
                        self.sidebar_collapsed = !self.sidebar_collapsed;
                        self.save_window_state();
                    }

                    // App mark + Dev Breadcrumb: AETHER / Tab
                    let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                    ui.painter().rect_filled(icon_rect, Rounding::same(4.0), c.accent_subtle);
                    ui.painter().rect_stroke(icon_rect, Rounding::same(4.0), Stroke::new(1.0_f32, c.accent));
                    ui.painter().circle_filled(icon_rect.center(), 3.0, c.accent);

                    let breadcrumb_sub = match self.active_tab {
                        ActiveTab::NowPlayingQueue => "now-playing",
                        ActiveTab::Artists => if let Some(ref a) = self.selected_artist_view { a.name.as_str() } else { "artists" },
                        ActiveTab::Albums => if let Some(ref a) = self.selected_album_view { a.name.as_str() } else { "albums" },
                        ActiveTab::Folders => if self.current_path.is_empty() { "explorer" } else { self.current_path.as_str() },
                        ActiveTab::Playlists => "playlists",
                        ActiveTab::Search => "search",
                        ActiveTab::Outputs => "outputs-dsp",
                        ActiveTab::StatsConsole => "console",
                    };

                    if ui.available_width() > 420.0 {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.label(RichText::new("aether").monospace().size(12.0).strong().color(c.text_primary));
                        ui.label(RichText::new("/").monospace().size(12.0).color(c.text_muted));
                        ui.label(RichText::new(truncate_str(breadcrumb_sub, 28)).monospace().size(11.5).color(c.text_secondary));
                    } else if ui.available_width() > 240.0 {
                        ui.label(RichText::new("aether").monospace().size(12.0).strong().color(c.text_primary));
                    }

                    // Live Daemon Connection Telemetry Pill (visible on wide titlebar)
                    if ui.available_width() > 540.0 {
                        ui.add_space(6.0);
                        let (dot_col, status_lbl) = match &self.connection_status {
                            ConnectionStatus::Connected { version, .. } => (c.accent, format!("{}:{} • v{}", self.host, self.port, version)),
                            ConnectionStatus::Connecting(..) => (Color32::from_rgb(250, 204, 21), format!("{}:{} • connecting", self.host, self.port)),
                            _ => (Color32::from_rgb(239, 68, 68), "daemon offline".to_string()),
                        };
                        egui::Frame::none()
                            .fill(c.bg_recessed)
                            .rounding(Rounding::same(5.0))
                            .stroke(Stroke::new(1.0_f32, c.border))
                            .inner_margin(egui::Margin::symmetric(8.0, 2.5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    let (d_rect, _) = ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                                    ui.painter().circle_filled(d_rect.center(), 3.0, dot_col);
                                    ui.label(RichText::new(status_lbl).monospace().size(10.0).color(c.text_muted));
                                });
                            });
                    }

                    // Window control buttons on the far right
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;

                        // Close Button (✕) with red hover
                        let (close_rect, close_resp) = ui.allocate_exact_size(Vec2::new(32.0, 24.0), egui::Sense::click());
                        let is_close_hov = close_resp.hovered();
                        let close_bg = if is_close_hov {
                            Color32::from_rgb(220, 38, 38)
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(close_rect, Rounding::same(4.0), close_bg);
                        let cc = close_rect.center();
                        let close_fg = if is_close_hov { Color32::WHITE } else { c.text_secondary };
                        let stroke = Stroke::new(1.3_f32, close_fg);
                        ui.painter().line_segment([cc + Vec2::new(-4.0, -4.0), cc + Vec2::new(4.0, 4.0)], stroke);
                        ui.painter().line_segment([cc + Vec2::new(-4.0, 4.0), cc + Vec2::new(4.0, -4.0)], stroke);
                        if close_resp.on_hover_text("Close application").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }

                        // Maximize / Restore Button
                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        let (max_rect, max_resp) = ui.allocate_exact_size(Vec2::new(32.0, 24.0), egui::Sense::click());
                        let max_bg = if max_resp.hovered() {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(max_rect, Rounding::same(4.0), max_bg);
                        let mc = max_rect.center();
                        let max_fg = if max_resp.hovered() { Color32::WHITE } else { c.text_secondary };
                        if is_max {
                            let b1 = Rect::from_center_size(mc + Vec2::new(2.0, -2.0), Vec2::new(8.0, 8.0));
                            ui.painter().rect_stroke(b1, Rounding::same(1.0), Stroke::new(1.2_f32, max_fg));
                            let b2 = Rect::from_center_size(mc + Vec2::new(-2.0, 2.0), Vec2::new(8.0, 8.0));
                            ui.painter().rect_filled(b2, Rounding::same(1.0), c.bg_header);
                            ui.painter().rect_stroke(b2, Rounding::same(1.0), Stroke::new(1.2_f32, max_fg));
                        } else {
                            let sq = Rect::from_center_size(mc, Vec2::new(10.0, 10.0));
                            ui.painter().rect_stroke(sq, Rounding::same(1.0), Stroke::new(1.2_f32, max_fg));
                        }
                        if max_resp.on_hover_text(if is_max { "Restore" } else { "Maximize" }).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                        }

                        // Minimize Button
                        let (min_rect, min_resp) = ui.allocate_exact_size(Vec2::new(32.0, 24.0), egui::Sense::click());
                        let min_bg = if min_resp.hovered() {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(min_rect, Rounding::same(4.0), min_bg);
                        let min_c = min_rect.center();
                        let min_fg = if min_resp.hovered() { Color32::WHITE } else { c.text_secondary };
                        ui.painter().line_segment([min_c + Vec2::new(-5.0, 0.0), min_c + Vec2::new(5.0, 0.0)], Stroke::new(1.3_f32, min_fg));
                        if min_resp.on_hover_text("Minimize").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }

                        ui.add_space(4.0);
                        let sep_x = ui.cursor().min.x;
                        ui.painter().vline(sep_x, ui.max_rect().y_range().shrink(8.0), Stroke::new(1.0_f32, c.border));
                        ui.add_space(4.0);

                        // Line Bar Mini Player Button
                        let (bar_btn_rect, bar_btn_resp) = ui.allocate_exact_size(Vec2::new(28.0, 24.0), egui::Sense::click());
                        let bar_hov = bar_btn_resp.hovered();
                        let bar_bg = if bar_hov { c.accent_subtle } else { Color32::TRANSPARENT };
                        ui.painter().rect_filled(bar_btn_rect, Rounding::same(4.0), bar_bg);
                        let bar_fg = if bar_hov { c.accent } else { c.text_secondary };
                        let bc = bar_btn_rect.center();
                        ui.painter().rect_filled(Rect::from_center_size(bc, Vec2::new(12.0, 3.0)), Rounding::same(1.5), bar_fg);
                        if bar_btn_resp.on_hover_text("Switch to Floating Line Bar (F12)").clicked() {
                            let ctx_clone = ui.ctx().clone();
                            self.mini_layout = MiniPlayerLayout::LineBar;
                            self.set_mini_mode(&ctx_clone, true);
                        }

                        // Widget Mini Player Button
                        let (wid_btn_rect, wid_btn_resp) = ui.allocate_exact_size(Vec2::new(28.0, 24.0), egui::Sense::click());
                        let wid_hov = wid_btn_resp.hovered();
                        let wid_bg = if wid_hov { c.accent_subtle } else { Color32::TRANSPARENT };
                        ui.painter().rect_filled(wid_btn_rect, Rounding::same(4.0), wid_bg);
                        let wid_fg = if wid_hov { c.accent } else { c.text_secondary };
                        let wc = wid_btn_rect.center();
                        let w_box = Rect::from_center_size(wc, Vec2::new(12.0, 10.0));
                        ui.painter().rect_stroke(w_box, Rounding::same(1.5), Stroke::new(1.2_f32, wid_fg));
                        ui.painter().vline(wc.x - 1.0, w_box.y_range(), Stroke::new(1.0_f32, wid_fg));
                        if wid_btn_resp.on_hover_text("Switch to Compact Widget (F12 + Tab)").clicked() {
                            let ctx_clone = ui.ctx().clone();
                            self.mini_layout = MiniPlayerLayout::Widget;
                            self.set_mini_mode(&ctx_clone, true);
                        }

                        ui.add_space(4.0);

                        // Theme Switcher Button (Crisp Swatch + Name)
                        let theme_name = self.theme.name();
                        let thm_w = if ui.available_width() < 240.0 { 28.0 } else { 126.0 };
                        let (thm_btn_rect, thm_btn_resp) = ui.allocate_exact_size(Vec2::new(thm_w, 24.0), egui::Sense::click());
                        let thm_hov = thm_btn_resp.hovered();
                        let thm_bg = if thm_hov { c.accent_subtle } else { c.bg_recessed };
                        ui.painter().rect_filled(thm_btn_rect, Rounding::same(5.0), thm_bg);
                        ui.painter().rect_stroke(thm_btn_rect, Rounding::same(5.0), Stroke::new(1.0_f32, if thm_hov { c.accent } else { c.border }));
                        let thm_fg = if thm_hov { c.text_primary } else { c.text_secondary };

                        if thm_w < 50.0 {
                            let center = thm_btn_rect.center();
                            ui.painter().circle_filled(center, 4.5, c.accent);
                            ui.painter().circle_stroke(center, 4.5, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 80)));
                        } else {
                            let dot_center = Pos2::new(thm_btn_rect.left() + 11.0, thm_btn_rect.center().y);
                            ui.painter().circle_filled(dot_center, 4.0, c.accent);
                            ui.painter().circle_stroke(dot_center, 4.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 80)));

                            let text_pos = Pos2::new(thm_btn_rect.left() + 21.0, thm_btn_rect.center().y);
                            ui.painter().text(
                                text_pos,
                                egui::Align2::LEFT_CENTER,
                                theme_name,
                                egui::FontId::proportional(11.0),
                                thm_fg,
                            );
                        }
                        if thm_btn_resp.on_hover_text(format!("Theme: {} (Click to cycle)\nRight-click player bar for all presets", theme_name)).clicked() {
                            self.theme = self.theme.next();
                            self.sync_egui_visuals(ctx);
                            self.save_window_state();
                            ctx.request_repaint();
                        }
                    });
                });
            });

        // 1. MUST BE FIRST: Full-width edge-to-edge Bottom Player Bar (spans 100% of window width)
        egui::TopBottomPanel::bottom("bottom_player_bar")
            .exact_height(84.0)
            .frame(
                egui::Frame::none()
                    .fill(c.bg_bottom_bar)
                    .inner_margin(egui::Margin::symmetric(14.0, 0.0)),
            )
            .show(ctx, |ui| {
                // Draw ONLY a 1px top hairline divider
                let rect = ui.max_rect();
                ui.painter().hline(
                    rect.x_range(),
                    rect.top(),
                    Stroke::new(1.0_f32, c.border),
                );
                self.render_bottom_player_bar(ui);
            });

        // 2. SECOND: Left Navigation Sidebar (collapses to 56px when toggled or window is narrow)
        let sidebar_width = if self.sidebar_collapsed || ctx.available_rect().width() < 780.0 { 56.0 } else { 230.0 };
        egui::SidePanel::left("left_sidebar")
            .resizable(false)
            .exact_width(sidebar_width)
            .frame(
                egui::Frame::none()
                    .fill(c.bg_sidebar)
                    .inner_margin(if sidebar_width < 100.0 { egui::Margin::symmetric(6.0, 10.0) } else { egui::Margin::same(14.0) }),
            )
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().vline(
                    rect.right(),
                    rect.y_range(),
                    Stroke::new(1.0_f32, c.border),
                );
                self.render_sidebar(ui);
            });

        // 3. THIRD: Central Workspace (clean split, no double-boxed cards)
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(c.bg_app)
                    .inner_margin(if ctx.available_rect().width() < 780.0 { egui::Margin::same(10.0) } else { egui::Margin::same(18.0) }),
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

        #[cfg(not(target_os = "windows"))]
        self.render_linux_context_menu(ctx);
    }
}

impl MpdApp {
    fn trigger_context_menu(&mut self, ctx: &egui::Context, mode: u8, pos: Pos2) {
        #[cfg(target_os = "windows")]
        {
            let _ = pos;
            let title = self.current_song.as_ref().map(|s| s.display_title()).unwrap_or("No track loaded").to_string();
            let artist = self.current_song.as_ref().map(|s| s.display_artist()).unwrap_or("MPD Idle").to_string();
            let album = self.current_song.as_ref().map(|s| s.display_album()).unwrap_or("").to_string();
            let is_random = self.status.random;
            let is_repeat = self.status.repeat;
            let is_muted = self.status.volume == 0;
            let is_aot = self.always_on_top;
            let hwnd = self.taskbar.as_ref().map(|tb| tb.hwnd());

            if let Some(cmd) = crate::taskbar::show_native_context_menu(
                hwnd,
                &title,
                &artist,
                &album,
                is_random,
                is_repeat,
                is_muted,
                is_aot,
                mode,
                self.theme_idx(),
                self.line_bar_dock.as_u8(),
            ) {
                self.handle_context_menu_action(ctx, cmd);
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            self.linux_ctx_menu_open = true;
            self.linux_ctx_menu_pos = pos;
            self.linux_ctx_menu_mode = mode;
            ctx.request_repaint();
        }
    }

    #[cfg(not(target_os = "windows"))]
    fn handle_linux_window_resize_edges(&self, ctx: &egui::Context) {
        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false));
        if is_max {
            return;
        }
        let sr = ctx.screen_rect();
        if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
            let edge = 5.0_f32;
            let corner = 10.0_f32;
            let left = (pos.x - sr.left()).abs() <= edge || pos.x < sr.left() + edge;
            let right = (sr.right() - pos.x).abs() <= edge || pos.x > sr.right() - edge;
            let top = (pos.y - sr.top()).abs() <= edge || pos.y < sr.top() + edge;
            let bottom = (sr.bottom() - pos.y).abs() <= edge || pos.y > sr.bottom() - edge;

            let near_left = pos.x < sr.left() + corner;
            let near_right = pos.x > sr.right() - corner;
            let near_top = pos.y < sr.top() + corner;
            let near_bottom = pos.y > sr.bottom() - corner;

            let dir = if (top && near_left) || (left && near_top) {
                Some((egui::ResizeDirection::NorthWest, egui::CursorIcon::ResizeNwSe))
            } else if (top && near_right) || (right && near_top) {
                Some((egui::ResizeDirection::NorthEast, egui::CursorIcon::ResizeNeSw))
            } else if (bottom && near_left) || (left && near_bottom) {
                Some((egui::ResizeDirection::SouthWest, egui::CursorIcon::ResizeNeSw))
            } else if (bottom && near_right) || (right && near_bottom) {
                Some((egui::ResizeDirection::SouthEast, egui::CursorIcon::ResizeNwSe))
            } else if left {
                Some((egui::ResizeDirection::West, egui::CursorIcon::ResizeHorizontal))
            } else if right {
                Some((egui::ResizeDirection::East, egui::CursorIcon::ResizeHorizontal))
            } else if top {
                Some((egui::ResizeDirection::North, egui::CursorIcon::ResizeVertical))
            } else if bottom {
                Some((egui::ResizeDirection::South, egui::CursorIcon::ResizeVertical))
            } else {
                None
            };

            if let Some((resize_dir, cursor)) = dir {
                ctx.set_cursor_icon(cursor);
                if ctx.input(|i| i.pointer.primary_pressed()) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(resize_dir));
                }
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    fn render_linux_context_menu(&mut self, ctx: &egui::Context) {
        if !self.linux_ctx_menu_open {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.linux_ctx_menu_open = false;
            return;
        }

        let c = self.colors();
        let menu_w = 246.0_f32;
        let menu_h = if self.linux_ctx_menu_mode == 1 { 404.0_f32 } else { 330.0_f32 };

        if self.linux_ctx_menu_mode == 0 {
            let sr = ctx.screen_rect().shrink(8.0);
            let target_x = self.linux_ctx_menu_pos.x.min(sr.right() - menu_w).max(sr.left());
            let target_y = (self.linux_ctx_menu_pos.y - menu_h).max(sr.top()).min(sr.bottom() - menu_h);
            let menu_rect = Rect::from_min_size(Pos2::new(target_x, target_y), Vec2::new(menu_w, menu_h));

            let area_resp = egui::Area::new(egui::Id::new("aether_linux_ctx_menu"))
                .order(egui::Order::Foreground)
                .fixed_pos(menu_rect.min)
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(c.bg_elevated)
                        .rounding(Rounding::same(8.0))
                        .stroke(Stroke::new(1.0_f32, c.card_stroke))
                        .inner_margin(egui::Margin::same(8.0))
                        .show(ui, |ui| {
                            ui.set_width(menu_w - 16.0);
                            self.render_linux_ctx_menu_contents(ctx, ui, &c);
                        });
                });

            if ctx.input(|i| i.pointer.primary_pressed()) {
                if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                    if !area_resp.response.rect.contains(p) {
                        self.linux_ctx_menu_open = false;
                    }
                }
            }
        } else {
            let vp_id = egui::ViewportId::from_hash_of("aether_linux_ctx_menu_vp");
            let mut builder = egui::ViewportBuilder::default()
                .with_title("Aether Menu")
                .with_decorations(false)
                .with_resizable(false)
                .with_always_on_top()
                .with_inner_size([menu_w, menu_h]);

            if let Some(outer) = ctx.input(|i| i.viewport().outer_rect) {
                let (screen_w, screen_h) = get_display_bounds();
                let gx = (outer.min.x + self.linux_ctx_menu_pos.x).clamp(8.0, (screen_w - menu_w - 8.0).max(8.0));
                let gy = if outer.min.y > menu_h + 16.0 {
                    outer.min.y - menu_h - 4.0
                } else {
                    (outer.max.y + 4.0).min((screen_h - menu_h - 8.0).max(8.0))
                };
                builder = builder.with_position(Pos2::new(gx, gy));
            }

            let root_ctx = ctx.clone();
            let mut selected_cmd: Option<u32> = None;
            let mut close_menu = false;

            ctx.show_viewport_immediate(vp_id, builder, |menu_ctx, _class| {
                if menu_ctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
                    close_menu = true;
                }
                if menu_ctx.input(|i| i.viewport().focused == Some(false)) {
                    close_menu = true;
                }

                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::none()
                            .fill(c.bg_elevated)
                            .rounding(Rounding::same(8.0))
                            .stroke(Stroke::new(1.0_f32, c.card_stroke))
                            .inner_margin(egui::Margin::same(8.0)),
                    )
                    .show(menu_ctx, |ui| {
                        selected_cmd = self.render_linux_ctx_menu_items(ui, &c);
                    });
            });

            if let Some(cmd) = selected_cmd {
                self.linux_ctx_menu_open = false;
                self.handle_context_menu_action(&root_ctx, cmd);
            } else if close_menu {
                self.linux_ctx_menu_open = false;
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    fn render_linux_ctx_menu_contents(&mut self, action_ctx: &egui::Context, ui: &mut egui::Ui, c: &crate::theme::ThemeColors) {
        if let Some(cmd) = self.render_linux_ctx_menu_items(ui, c) {
            self.linux_ctx_menu_open = false;
            self.handle_context_menu_action(action_ctx, cmd);
        }
    }

    #[cfg(not(target_os = "windows"))]
    fn render_linux_ctx_menu_items(&self, ui: &mut egui::Ui, c: &crate::theme::ThemeColors) -> Option<u32> {
        let mut clicked_cmd: Option<u32> = None;
        let title = self.current_song.as_ref().map(|s| s.display_title()).unwrap_or("No track loaded");
        let artist = self.current_song.as_ref().map(|s| s.display_artist()).unwrap_or("MPD Idle");

        let menu_row = |ui: &mut egui::Ui, label: &str, active: Option<bool>, cmd: u32, chosen: &mut Option<u32>| {
            let row_w = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 22.0), egui::Sense::click());
            let hov = resp.hovered();
            if hov {
                ui.painter().rect_filled(rect, Rounding::same(5.0), c.accent_subtle);
            }
            if let Some(is_on) = active {
                let dot_c = if is_on { c.accent } else { c.border };
                ui.painter().circle_filled(Pos2::new(rect.left() + 10.0, rect.center().y), 3.0, dot_c);
            }
            let text_x = rect.left() + if active.is_some() { 20.0 } else { 8.0 };
            ui.painter().text(
                Pos2::new(text_x, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(11.5),
                if hov || active == Some(true) { c.text_primary } else { c.text_secondary },
            );
            if resp.clicked() {
                *chosen = Some(cmd);
            }
        };

        ui.add(egui::Label::new(RichText::new(title).strong().size(11.5).color(c.text_primary)).truncate());
        ui.add(egui::Label::new(RichText::new(artist).size(10.5).color(c.text_muted)).truncate());
        ui.add_space(4.0);
        let sep = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover()).0;
        ui.painter().rect_filled(sep, Rounding::ZERO, c.border);
        ui.add_space(4.0);

        menu_row(ui, "Play / Pause", None, 4, &mut clicked_cmd);
        menu_row(ui, "Previous Track", None, 3, &mut clicked_cmd);
        menu_row(ui, "Next Track", None, 5, &mut clicked_cmd);
        menu_row(ui, "Shuffle", Some(self.status.random), 1, &mut clicked_cmd);
        menu_row(ui, "Repeat", Some(self.status.repeat), 2, &mut clicked_cmd);
        menu_row(ui, "Mute Audio", Some(self.status.volume == 0), 6, &mut clicked_cmd);
        menu_row(ui, "Always on Top", Some(self.always_on_top), 7, &mut clicked_cmd);

        ui.add_space(3.0);
        let sep2 = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover()).0;
        ui.painter().rect_filled(sep2, Rounding::ZERO, c.border);
        ui.add_space(3.0);

        if self.linux_ctx_menu_mode != 0 {
            menu_row(ui, "Restore Full Player", None, 9, &mut clicked_cmd);
        }
        if self.linux_ctx_menu_mode != 2 {
            menu_row(ui, "Switch to Compact Widget", None, 11, &mut clicked_cmd);
        }
        if self.linux_ctx_menu_mode != 1 {
            menu_row(ui, "Switch to Line Bar", None, 8, &mut clicked_cmd);
        }

        if self.linux_ctx_menu_mode == 1 {
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (lbl, cmd) in [("Bottom", 17), ("Top", 19), ("Center", 16)] {
                    if themed_pill_button(ui, lbl, Vec2::new(68.0, 20.0), "Position bar", c).clicked() {
                        clicked_cmd = Some(cmd);
                    }
                }
            });
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (lbl, cmd) in [("Full", 12), ("1200", 13), ("850", 14), ("580", 15)] {
                    if themed_pill_button(ui, lbl, Vec2::new(50.0, 20.0), "Bar width", c).clicked() {
                        clicked_cmd = Some(cmd);
                    }
                }
            });
        }

        ui.add_space(3.0);
        let next_theme_cmd = 20 + ((self.theme_idx() + 1) % 7) as u32;
        menu_row(ui, &format!("Theme: {}  (next)", self.theme.name()), None, next_theme_cmd, &mut clicked_cmd);

        ui.add_space(3.0);
        let sep3 = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover()).0;
        ui.painter().rect_filled(sep3, Rounding::ZERO, c.border);
        ui.add_space(3.0);

        menu_row(ui, "Close Application", None, 10, &mut clicked_cmd);

        clicked_cmd
    }
}

// Section Renders
impl MpdApp {
    fn render_sidebar(&mut self, ui: &mut egui::Ui) {
        let c = self.colors();
        let is_collapsed = ui.available_width() < 100.0;

        egui::ScrollArea::vertical()
            .id_salt("sidebar_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if is_collapsed {
                    ui.vertical_centered(|ui| {
                        ui.add_space(6.0);
                        // Mini Brand Mark
                        let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
                        ui.painter().rect_filled(logo_rect, Rounding::same(6.0), c.accent_subtle);
                        ui.painter().rect_stroke(logo_rect, Rounding::same(6.0), Stroke::new(1.0_f32, c.accent));
                        let tc = logo_rect.center() + Vec2::new(1.0, 0.0);
                        ui.painter().add(egui::Shape::convex_polygon(
                            vec![tc + Vec2::new(-3.5, -5.0), tc + Vec2::new(-3.5, 5.0), tc + Vec2::new(5.0, 0.0)],
                            c.accent,
                            Stroke::NONE,
                        ));

                        ui.add_space(8.0);
                        let sep_r = ui.available_rect_before_wrap();
                        ui.painter().hline((sep_r.left() + 6.0)..=(sep_r.right() - 6.0), sep_r.top(), Stroke::new(1.0_f32, c.border));
                        ui.add_space(8.0);

                        let q_badge = if !self.queue.is_empty() { Some(format!("{}", self.queue.len())) } else { None };
                        sidebar_icon_item(ui, &mut self.active_tab, ActiveTab::NowPlayingQueue, "Now Playing", q_badge, &c);
                        ui.add_space(4.0);

                        let art_badge = if self.stats.artists > 0 { Some(format!("{}", self.stats.artists)) } else { None };
                        sidebar_icon_item(ui, &mut self.active_tab, ActiveTab::Artists, "Artists", art_badge, &c);
                        ui.add_space(4.0);

                        let alb_badge = if self.stats.albums > 0 { Some(format!("{}", self.stats.albums)) } else { None };
                        sidebar_icon_item(ui, &mut self.active_tab, ActiveTab::Albums, "Albums", alb_badge, &c);
                        ui.add_space(4.0);

                        sidebar_icon_item(ui, &mut self.active_tab, ActiveTab::Folders, "File Explorer", None, &c);
                        ui.add_space(4.0);

                        let pl_badge = if !self.server_playlists.is_empty() { Some(format!("{}", self.server_playlists.len())) } else { None };
                        sidebar_icon_item(ui, &mut self.active_tab, ActiveTab::Playlists, "Playlists", pl_badge, &c);
                        ui.add_space(4.0);

                        sidebar_icon_item(ui, &mut self.active_tab, ActiveTab::Search, "Search Library", None, &c);
                        ui.add_space(4.0);

                        let out_badge = if !self.outputs.is_empty() { Some(format!("{}", self.outputs.len())) } else { None };
                        sidebar_icon_item(ui, &mut self.active_tab, ActiveTab::Outputs, "Audio Outputs", out_badge, &c);
                        ui.add_space(4.0);

                        sidebar_icon_item(ui, &mut self.active_tab, ActiveTab::StatsConsole, "Settings & Console", None, &c);

                        ui.add_space(10.0);
                        let sep2 = ui.available_rect_before_wrap();
                        ui.painter().hline((sep2.left() + 6.0)..=(sep2.right() - 6.0), sep2.top(), Stroke::new(1.0_f32, c.border));
                        ui.add_space(8.0);

                        // Mini status dot
                        let dot_color = match &self.connection_status {
                            ConnectionStatus::Connected { .. } => c.accent,
                            ConnectionStatus::Connecting(..) => Color32::from_rgb(250, 204, 21),
                            _ => Color32::from_rgb(239, 68, 68),
                        };
                        let (dot_rect, dot_resp) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::click());
                        ui.painter().circle_filled(dot_rect.center(), 4.5, dot_color);
                        let tip = match &self.connection_status {
                            ConnectionStatus::Connected { version, .. } => format!("Connected (MPD v{})", version),
                            ConnectionStatus::Connecting(..) => "Connecting...".to_string(),
                            _ => "Disconnected (click to connect)".to_string(),
                        };
                        if dot_resp.on_hover_text(tip).clicked() {
                            if !matches!(&self.connection_status, ConnectionStatus::Connected { .. }) {
                                self.save_window_state();
                                self.mpd.send(MpdCommand::Connect {
                                    address: format!("{}:{}", self.host.trim(), self.port.trim()),
                                    password: None,
                                });
                            }
                        }
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("expanded_sidebar_scroll")
                        .auto_shrink([false; 2])
                        .show(ui, |ui| {
                            ui.add_space(4.0);

                            // App Branding (clean vector mark + monospace sub-label)
                            ui.horizontal(|ui| {
                                ui.add_space(6.0);
                                let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
                                ui.painter().rect_filled(logo_rect, Rounding::same(6.0), c.accent_subtle);
                                ui.painter().rect_stroke(logo_rect, Rounding::same(6.0), Stroke::new(1.0_f32, c.accent));
                                let tc = logo_rect.center() + Vec2::new(1.0, 0.0);
                                ui.painter().add(egui::Shape::convex_polygon(
                                    vec![tc + Vec2::new(-3.2, -4.6), tc + Vec2::new(-3.2, 4.6), tc + Vec2::new(4.6, 0.0)],
                                    c.accent,
                                    Stroke::NONE,
                                ));

                                ui.add_space(8.0);
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("AETHER").strong().size(14.0).color(c.text_primary));
                                    ui.label(RichText::new("BIT-PERFECT MPD").size(8.5).monospace().color(c.text_muted));
                                });
                            });

                            ui.add_space(8.0);
                            let sep = ui.available_rect_before_wrap();
                            ui.painter().hline(sep.x_range(), sep.top(), Stroke::new(1.0_f32, c.border));
                            ui.add_space(8.0);

                            // Section 1: PLAYBACK
                            ui.horizontal(|ui| {
                                ui.add_space(8.0);
                                ui.label(RichText::new("PLAYBACK").size(9.5).monospace().strong().color(c.text_muted));
                            });
                            ui.add_space(3.0);

                            let q_badge = if !self.queue.is_empty() {
                                Some(format!("{}", self.queue.len()))
                            } else {
                                None
                            };
                            sidebar_item(ui, &mut self.active_tab, ActiveTab::NowPlayingQueue, "Now Playing", q_badge, &c);

                            ui.add_space(8.0);

                            // Section 2: LIBRARY
                            ui.horizontal(|ui| {
                                ui.add_space(8.0);
                                ui.label(RichText::new("LIBRARY").size(9.5).monospace().strong().color(c.text_muted));
                            });
                            ui.add_space(3.0);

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

                            sidebar_item(ui, &mut self.active_tab, ActiveTab::Artists, "Artists", art_badge, &c);
                            sidebar_item(ui, &mut self.active_tab, ActiveTab::Albums, "Albums", alb_badge, &c);
                            sidebar_item(ui, &mut self.active_tab, ActiveTab::Folders, "File Explorer", None, &c);

                            let pl_badge = if !self.server_playlists.is_empty() {
                                Some(format!("{}", self.server_playlists.len()))
                            } else {
                                None
                            };
                            sidebar_item(ui, &mut self.active_tab, ActiveTab::Playlists, "Playlists", pl_badge, &c);
                            sidebar_item(ui, &mut self.active_tab, ActiveTab::Search, "Search Library", None, &c);

                            ui.add_space(8.0);

                            // Section 3: SYSTEM
                            ui.horizontal(|ui| {
                                ui.add_space(8.0);
                                ui.label(RichText::new("SYSTEM").size(9.5).monospace().strong().color(c.text_muted));
                            });
                            ui.add_space(3.0);

                            let out_badge = if !self.outputs.is_empty() {
                                Some(format!("{}", self.outputs.len()))
                            } else {
                                None
                            };
                            sidebar_item(ui, &mut self.active_tab, ActiveTab::Outputs, "Audio & DSP", out_badge, &c);
                    sidebar_item(ui, &mut self.active_tab, ActiveTab::StatsConsole, "Settings & Console", None, &c);

                    ui.add_space(10.0);

                    // Server Connection & Configuration Card (recessed dev surface)
                    egui::Frame::none()
                        .fill(c.bg_card)
                        .rounding(Rounding::same(8.0))
                        .stroke(Stroke::new(1.0_f32, c.border))
                        .inner_margin(egui::Margin::same(10.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let dot_color = match &self.connection_status {
                                    ConnectionStatus::Connected { .. } => c.accent,
                                    ConnectionStatus::Connecting(..) => Color32::from_rgb(250, 204, 21),
                                    _ => Color32::from_rgb(239, 68, 68),
                                };
                                let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                                ui.painter().circle_filled(dot_rect.center(), 3.5, dot_color);
                                ui.add_space(3.0);
                                match &self.connection_status {
                                    ConnectionStatus::Connected { version, .. } => {
                                        ui.label(RichText::new(format!("CONNECTED • v{}", version)).monospace().size(10.0).color(c.accent));
                                    }
                                    ConnectionStatus::Connecting(..) => {
                                        ui.label(RichText::new("CONNECTING...").monospace().size(10.0).color(Color32::from_rgb(250, 204, 21)));
                                    }
                                    _ => {
                                        ui.label(RichText::new("DISCONNECTED").monospace().size(10.0).color(Color32::from_rgb(239, 68, 68)));
                                    }
                                }
                            });

                            ui.add_space(6.0);

                            // Editable IP and Port Inputs inside recessed box
                            egui::Frame::none()
                                .fill(c.bg_recessed)
                                .rounding(Rounding::same(6.0))
                                .stroke(Stroke::new(1.0_f32, c.border))
                                .inner_margin(egui::Margin::symmetric(8.0, 5.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        let h_edit = ui.add(
                                            egui::TextEdit::singleline(&mut self.host)
                                                .frame(false)
                                                .desired_width(100.0)
                                                .hint_text("192.168.x.x")
                                                .font(egui::FontId::monospace(11.0))
                                                .text_color(c.text_primary),
                                        );
                                        ui.label(RichText::new(":").monospace().color(c.text_muted));
                                        let p_edit = ui.add(
                                            egui::TextEdit::singleline(&mut self.port)
                                                .frame(false)
                                                .desired_width(38.0)
                                                .hint_text("6600")
                                                .font(egui::FontId::monospace(11.0))
                                                .text_color(c.text_primary),
                                        );
                                        if (h_edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                                            || (p_edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                                        {
                                            self.save_window_state();
                                            self.mpd.send(MpdCommand::Connect {
                                                address: format!("{}:{}", self.host.trim(), self.port.trim()),
                                                password: None,
                                            });
                                        }
                                    });
                                });

                            ui.add_space(6.0);

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                match &self.connection_status {
                                    ConnectionStatus::Connected { .. } => {
                                        if themed_pill_button(ui, "Disconnect", Vec2::new(78.0, 24.0), "Disconnect from MPD", &c).clicked() {
                                            self.mpd.send(MpdCommand::Disconnect);
                                        }
                                    }
                                    _ => {
                                        if accent_pill_button(ui, "Connect", Vec2::new(68.0, 24.0), "Connect to MPD", &c).clicked() {
                                            self.save_window_state();
                                            self.mpd.send(MpdCommand::Connect {
                                                address: format!("{}:{}", self.host.trim(), self.port.trim()),
                                                password: None,
                                            });
                                        }
                                    }
                                }
                                if themed_pill_button(ui, "Rescan", Vec2::new(60.0, 24.0), "Rescan MPD Library Database", &c).clicked() {
                                    self.mpd.send(MpdCommand::UpdateDb);
                                }
                            });
                        });
                        });
                }
            });
    }

    fn render_bottom_player_bar(&mut self, ui: &mut egui::Ui) {
        let bar_rect = ui.max_rect();
        let c = self.colors();

        // Right-click context menu on the bottom player bar
        let secondary_clicked = ui.input(|i| {
            i.pointer.button_clicked(egui::PointerButton::Secondary)
                || i.pointer.button_released(egui::PointerButton::Secondary)
        });
        if secondary_clicked {
            let pointer_pos = ui.input(|i| i.pointer.interact_pos().or(i.pointer.latest_pos()).or(i.pointer.hover_pos()));
            if let Some(pos) = pointer_pos {
                if bar_rect.contains(pos) {
                    let ctx_clone = ui.ctx().clone();
                    self.trigger_context_menu(&ctx_clone, 0, pos);
                }
            }
        }

        let total_w = bar_rect.width();

        // Responsive Symmetric Partitioning (balanced side zones keep transport controls dead-center on wide windows)
        let (left_w, right_w) = if total_w < 520.0 {
            ((total_w * 0.28).clamp(80.0, 140.0), 74.0_f32)
        } else if total_w < 750.0 {
            ((total_w * 0.30).clamp(140.0, 210.0), 138.0_f32)
        } else if total_w < 880.0 {
            let sw = 224.0_f32;
            (sw, sw)
        } else {
            let sw = ((total_w - 500.0) * 0.5).clamp(224.0, 310.0);
            (sw, sw)
        };
        let right_rect = Rect::from_min_max(Pos2::new(bar_rect.right() - right_w, bar_rect.top()), bar_rect.max);
        let left_rect = Rect::from_min_size(bar_rect.min, Vec2::new(left_w, bar_rect.height()));

        let center_left = left_rect.right() + 4.0;
        let center_right = (right_rect.left() - 4.0).max(center_left + 40.0);
        let center_rect = Rect::from_min_max(Pos2::new(center_left, bar_rect.top()), Pos2::new(center_right, bar_rect.bottom()));

        // 1. LEFT ZONE: Album Art and Track Title, Artist & Album
        #[allow(deprecated)]
        ui.allocate_ui_at_rect(left_rect, |ui| {
            ui.set_clip_rect(left_rect);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let song_file = self.current_song.as_ref().map(|s| s.file.clone());
                let tex_opt = if let Some(ref f) = song_file {
                    if self.current_art_texture.is_some() {
                        self.current_art_texture.clone()
                    } else {
                        self.get_or_fetch_art(f)
                    }
                } else {
                    None
                };

                let art_dim = if left_w < 130.0 { 36.0 } else { 48.0 };
                if let Some(ref texture) = tex_opt {
                    let (img_rect, _) = ui.allocate_exact_size(Vec2::splat(art_dim), egui::Sense::hover());
                    ui.painter().rect_filled(img_rect.translate(Vec2::new(0.0, 2.0)), Rounding::same(6.0), Color32::from_rgba_unmultiplied(0, 0, 0, 120));
                    ui.painter().image(
                        texture.id(),
                        img_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    ui.painter().rect_stroke(
                        img_rect,
                        Rounding::same(6.0),
                        Stroke::new(1.0_f32, c.card_stroke),
                    );
                } else {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(art_dim), egui::Sense::hover());
                    paint_vinyl_art_placeholder(ui, rect);
                }

                ui.add_space(8.0);

                if let Some(ref song) = self.current_song {
                    let title = song.display_title();
                    let artist = song.display_artist();
                    let album = song.display_album();

                    let subtitle = if !album.is_empty() && album != "Unknown Album" {
                        format!("{}  •  {}", artist, album)
                    } else {
                        artist.to_string()
                    };

                    let text_avail_w = (left_w - art_dim - 16.0).max(40.0);
                    let (text_rect, text_resp) = ui.allocate_exact_size(Vec2::new(text_avail_w, 48.0), egui::Sense::hover());
                    text_resp.on_hover_ui(|ui| {
                        ui.label(RichText::new(title).strong().size(13.0).color(c.text_primary));
                        ui.label(RichText::new(format!("Artist: {}", artist)).size(11.5).color(c.accent));
                        if !album.is_empty() && album != "Unknown Album" {
                            ui.label(RichText::new(format!("Album: {}", album)).size(11.5).color(c.text_secondary));
                        }
                        if !song.date.is_empty() {
                            ui.label(RichText::new(format!("Year: {}", song.date)).size(11.0).color(c.text_muted));
                        }
                    });

                    // Render Title (Line 1) with auto-marquee if overflowing
                    let title_est_w = title.len() as f32 * 7.5;
                    let title_rect = Rect::from_min_size(text_rect.min + Vec2::new(0.0, 4.0), Vec2::new(text_avail_w, 20.0));
                    let offset_title = if title_est_w > text_avail_w {
                        let overflow = title_est_w - text_avail_w;
                        let time = ui.ctx().input(|i| i.time) as f32;
                        let pause_start = 3.5_f32;
                        let scroll_speed = 22.0_f32;
                        let scroll_dur = overflow / scroll_speed;
                        let pause_end = 2.0_f32;
                        let cycle_len = pause_start + scroll_dur + pause_end + scroll_dur;
                        let t = time % cycle_len;
                        if t < pause_start {
                            0.0
                        } else if t < pause_start + scroll_dur {
                            (t - pause_start) * scroll_speed
                        } else if t < pause_start + scroll_dur + pause_end {
                            overflow
                        } else {
                            overflow - (t - (pause_start + scroll_dur + pause_end)) * scroll_speed
                        }
                    } else {
                        0.0
                    };
                    let title_pos = Pos2::new(title_rect.left() - offset_title, title_rect.center().y);
                    let painter = ui.painter().with_clip_rect(title_rect);
                    painter.text(title_pos, egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(13.0), c.text_primary);

                    // Render Artist • Album (Line 2) with auto-marquee if overflowing
                    let sub_est_w = subtitle.len() as f32 * 6.5;
                    let sub_rect = Rect::from_min_size(text_rect.min + Vec2::new(0.0, 26.0), Vec2::new(text_avail_w, 18.0));
                    let offset_sub = if sub_est_w > text_avail_w {
                        let overflow = sub_est_w - text_avail_w;
                        let time = ui.ctx().input(|i| i.time) as f32;
                        let pause_start = 3.5_f32;
                        let scroll_speed = 22.0_f32;
                        let scroll_dur = overflow / scroll_speed;
                        let pause_end = 2.0_f32;
                        let cycle_len = pause_start + scroll_dur + pause_end + scroll_dur;
                        let t = time % cycle_len;
                        if t < pause_start {
                            0.0
                        } else if t < pause_start + scroll_dur {
                            (t - pause_start) * scroll_speed
                        } else if t < pause_start + scroll_dur + pause_end {
                            overflow
                        } else {
                            overflow - (t - (pause_start + scroll_dur + pause_end)) * scroll_speed
                        }
                    } else {
                        0.0
                    };
                    let sub_pos = Pos2::new(sub_rect.left() - offset_sub, sub_rect.center().y);
                    let mut sub_job = egui::text::LayoutJob::default();
                    sub_job.append(
                        artist,
                        0.0,
                        egui::text::TextFormat {
                            font_id: egui::FontId::proportional(11.0),
                            color: c.accent,
                            ..Default::default()
                        },
                    );
                    if !album.is_empty() && album != "Unknown Album" {
                        sub_job.append(
                            "  •  ",
                            0.0,
                            egui::text::TextFormat {
                                font_id: egui::FontId::proportional(9.0),
                                color: c.text_muted,
                                ..Default::default()
                            },
                        );
                        sub_job.append(
                            album,
                            0.0,
                            egui::text::TextFormat {
                                font_id: egui::FontId::proportional(10.5),
                                color: c.text_secondary,
                                ..Default::default()
                            },
                        );
                    }
                    sub_job.wrap.max_width = f32::INFINITY;
                    sub_job.wrap.max_rows = 1;
                    let painter = ui.painter().with_clip_rect(sub_rect);
                    painter.galley(sub_pos - Vec2::new(0.0, 7.0), ui.fonts(|f| f.layout_job(sub_job)), Color32::WHITE);
                } else {
                    ui.label(RichText::new("No track loaded").weak().size(11.5).color(c.text_muted));
                }
            });
        });

        // 2. CENTER ZONE: Transport Button Cluster (Top) & Timeline Scrubber (Bottom)
        let avail_c_w = center_rect.width();
        #[allow(deprecated)]
        ui.allocate_ui_at_rect(center_rect, |ui| {
            ui.set_clip_rect(center_rect);
            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                ui.add_space(8.0);

                // Transport Cluster (Top Row) - centered mathematically inside center_rect
                let item_gap = if avail_c_w < 300.0 { 4.0 } else { 8.0 };
                let show_extended = avail_c_w >= 360.0;
                let show_shuffle_repeat = avail_c_w >= 240.0;
                let play_sz = if avail_c_w < 240.0 { 32.0 } else { 36.0 };
                let small_count = 2usize + if show_shuffle_repeat { 2 } else { 0 } + if show_extended { 2 } else { 0 };
                let cluster_w = (small_count as f32 * 26.0) + play_sz + (small_count as f32 * item_gap);
                let cluster_pad = ((avail_c_w - cluster_w) * 0.5).max(0.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(cluster_pad);
                    ui.spacing_mut().item_spacing.x = item_gap;

                    if show_shuffle_repeat {
                        if icon_button(ui, Vec2::new(26.0, 26.0), self.status.random, "Shuffle (R)", paint_icon_shuffle).clicked() {
                            self.mpd.send(MpdCommand::ToggleRandom(!self.status.random));
                        }
                    }

                    if icon_button(ui, Vec2::new(26.0, 26.0), false, "Previous (P)", paint_icon_prev).clicked() {
                        self.mpd.send(MpdCommand::Previous);
                    }

                    if show_extended {
                        if icon_button(ui, Vec2::new(26.0, 26.0), false, "Rewind 10s (←)", paint_icon_replay_10).clicked() {
                            let new_pos = (self.status.elapsed - 10.0).max(0.0);
                            self.mpd.send(MpdCommand::SeekCur(new_pos));
                        }
                    }

                    // Clean Play/Pause Button
                    let (play_rect, play_resp) = ui.allocate_exact_size(Vec2::splat(play_sz), egui::Sense::click());
                    let radius = (play_sz * 0.5) - if play_resp.hovered() { 0.0 } else { 1.0 };
                    let is_playing = self.status.state == PlayState::Play;
                    let play_bg = if play_resp.is_pointer_button_down_on() {
                        c.accent_hover
                    } else if play_resp.hovered() {
                        Color32::WHITE
                    } else if is_playing {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(220, 220, 225)
                    };
                    ui.painter().circle_filled(play_rect.center(), radius, play_bg);

                    let pc = play_rect.center();
                    let fg = Color32::from_rgb(9, 9, 11);
                    if is_playing {
                        let bw = 3.0;
                        let bh = 12.0;
                        let gap = 3.5;
                        let r1 = Rect::from_center_size(pc - Vec2::new((bw + gap) * 0.5, 0.0), Vec2::new(bw, bh));
                        let r2 = Rect::from_center_size(pc + Vec2::new((bw + gap) * 0.5, 0.0), Vec2::new(bw, bh));
                        ui.painter().rect_filled(r1, Rounding::same(1.0), fg);
                        ui.painter().rect_filled(r2, Rounding::same(1.0), fg);
                    } else {
                        let tc = pc + Vec2::new(1.5, 0.0);
                        let p1 = tc + Vec2::new(-5.0, -6.5);
                        let p2 = tc + Vec2::new(-5.0, 6.5);
                        let p3 = tc + Vec2::new(6.5, 0.0);
                        ui.painter().add(egui::Shape::convex_polygon(vec![p1, p2, p3], fg, Stroke::NONE));
                    }

                    if play_resp.clicked() {
                        self.mpd.send(MpdCommand::TogglePause);
                    }

                    if show_extended {
                        if icon_button(ui, Vec2::new(26.0, 26.0), false, "Forward 10s (→)", paint_icon_forward_10).clicked() {
                            let new_pos = self.status.elapsed + 10.0;
                            self.mpd.send(MpdCommand::SeekCur(new_pos));
                        }
                    }

                    if icon_button(ui, Vec2::new(26.0, 26.0), false, "Next (N)", paint_icon_next).clicked() {
                        self.mpd.send(MpdCommand::Next);
                    }

                    if show_shuffle_repeat {
                        if icon_button(ui, Vec2::new(26.0, 26.0), self.status.repeat, "Repeat (L)", paint_icon_repeat).clicked() {
                            self.mpd.send(MpdCommand::ToggleRepeat(!self.status.repeat));
                        }
                    }
                });

                ui.add_space(5.0);

                // Scrubber (Bottom Row)
                let elapsed = self.current_elapsed();
                let duration = self.current_duration();

                if avail_c_w < 180.0 {
                    let compact_time = format!("{} / {}", format_time(elapsed), if duration > 0.0 { format_time(duration) } else { "--:--".to_string() });
                    ui.label(RichText::new(compact_time).size(10.5).monospace().color(c.text_muted));
                } else {
                    let scrub_bar_w = (avail_c_w - 92.0).clamp(50.0, 420.0);
                    let row_est_w = scrub_bar_w + 88.0;
                    let scrub_pad = ((avail_c_w - row_est_w) * 0.5).max(0.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(scrub_pad);
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(RichText::new(format_time(elapsed)).size(10.5).monospace().color(c.text_muted));
                        let (scrub_resp, new_seek) = paint_pill_slider(
                            ui,
                            elapsed,
                            if duration > 0.0 { duration } else { 1.0 },
                            Vec2::new(scrub_bar_w, 10.0),
                            c.accent,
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
                        ui.label(RichText::new(dur_text).size(10.5).monospace().color(c.text_muted));
                    });
                }
            });
        });

        // 3. RIGHT ZONE: Volume percentage, slider, mute, and visualizer toggles
        #[allow(deprecated)]
        ui.allocate_ui_at_rect(right_rect, |ui| {
            ui.set_clip_rect(right_rect);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add_space(2.0);

                let current_vol = self.status.volume.max(0) as u8;
                let is_muted = self.status.volume == 0;

                // Visualizer Mode Toggle Button (Frameless)
                let vis_tooltip = match self.visualizer_mode {
                    VisualizerMode::Spectrum => "Visualizer: Spectrum",
                    VisualizerMode::Waveform => "Visualizer: Waveform",
                    VisualizerMode::Off => "Visualizer: Off",
                };
                if total_w >= 520.0 {
                    if icon_button(
                        ui,
                        Vec2::new(26.0, 26.0),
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
                }

                // Volume label
                let vol_lbl_resp = if total_w >= 680.0 || total_w < 520.0 {
                    Some(ui.label(
                        RichText::new(format!("{:3}%", current_vol))
                            .size(11.0)
                            .monospace()
                            .color(c.text_secondary),
                    ))
                } else {
                    None
                };

                // Volume slider
                let mut v_resp_opt = None;
                if total_w >= 520.0 {
                    let v_slider_w = if total_w < 700.0 { 54.0 } else { 80.0 };
                    let (v_resp, new_v) = paint_pill_slider(
                        ui,
                        current_vol as f64,
                        100.0,
                        Vec2::new(v_slider_w, 10.0),
                        c.accent,
                    );
                    if v_resp.dragged() || v_resp.clicked() {
                        if let Some(v) = new_v {
                            self.mpd.send(MpdCommand::SetVolume(v as u8));
                        }
                    }
                    v_resp_opt = Some(v_resp);
                }

                // Mute / Speaker Icon Button (Frameless)
                let spk_resp = icon_button(
                    ui,
                    Vec2::new(26.0, 26.0),
                    is_muted,
                    if is_muted { "Unmute (M) • Scroll to adjust" } else { "Mute (M) • Scroll to adjust" },
                    move |p, c, s, color| paint_icon_speaker(p, c, s, color, is_muted),
                );
                if spk_resp.clicked() {
                    if self.status.volume > 0 {
                        self.last_volume_before_mute = self.status.volume as u8;
                        self.mpd.send(MpdCommand::SetVolume(0));
                    } else {
                        let restore = if self.last_volume_before_mute == 0 { 30 } else { self.last_volume_before_mute };
                        self.mpd.send(MpdCommand::SetVolume(restore));
                    }
                }

                // Mouse wheel volume scroll
                let vol_hovered = v_resp_opt.map(|r| r.hovered()).unwrap_or(false)
                    || vol_lbl_resp.map(|r| r.hovered()).unwrap_or(false)
                    || spk_resp.hovered();
                if let Some(scrolled_vol) = handle_volume_scroll(ui, vol_hovered, current_vol) {
                    self.mpd.send(MpdCommand::SetVolume(scrolled_vol));
                }
            });
        });
    }

    fn render_now_playing_and_queue(&mut self, ui: &mut egui::Ui) {
        let c = self.colors();
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();
        let gap = 14.0;
        let margin = if avail_w < 640.0 { 12.0 } else { 18.0 };
        let left_w = if avail_w < 640.0 {
            (avail_w * 0.44).clamp(160.0, 280.0).min(avail_w - 140.0)
        } else {
            (avail_w * 0.43).clamp(260.0, 460.0).min(avail_w - 240.0)
        };
        let right_w = (avail_w - left_w - gap).max(120.0);

        ui.horizontal(|ui| {
            // LEFT COLUMN: Now Playing Surface (unified card border)
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, avail_h),
                Layout::top_down(Align::Min),
                |ui| {
                    egui::Frame::none()
                        .fill(c.bg_card)
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, c.border))
                        .inner_margin(egui::Margin::same(margin))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_height((avail_h - margin * 2.0).max(100.0));

                            // Header Row
                            ui.horizontal(|ui| {
                                ui.heading(
                                    RichText::new("Now Playing")
                                        .color(c.text_primary)
                                        .size(16.0)
                                        .strong(),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let (state_lbl, is_active) = match self.status.state {
                                        PlayState::Play => ("● PLAYING", true),
                                        PlayState::Pause => ("⏸ PAUSED", false),
                                        PlayState::Stop => ("■ STOPPED", false),
                                    };
                                    themed_badge(ui, state_lbl, is_active, &c);
                                });
                            });

                            ui.add_space(12.0);

                            let current_song_opt = self.current_song.clone();
                            if let Some(ref song) = current_song_opt {
                                // Responsive Cover Artwork constrained by both width and height
                                let max_art_by_h = (avail_h - 235.0).clamp(84.0, 285.0);
                                let max_art_by_w = (ui.available_width() - 24.0).max(84.0);
                                let side = max_art_by_h.min(max_art_by_w);
                                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), side), egui::Sense::hover());
                                let art_rect = Rect::from_center_size(rect.center(), Vec2::new(side, side));

                                let tex_opt = if self.current_art_texture.is_some() {
                                    self.current_art_texture.clone()
                                } else {
                                    self.get_or_fetch_art(&song.file)
                                };

                                if let Some(ref texture) = tex_opt {
                                    let s1 = art_rect.translate(Vec2::new(0.0, 6.0));
                                    ui.painter().rect_filled(s1, Rounding::same(12.0), Color32::from_rgba_unmultiplied(0, 0, 0, 110));

                                    ui.painter().image(texture.id(), art_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                    ui.painter().rect_stroke(art_rect, Rounding::same(10.0), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 24)));
                                } else {
                                    paint_vinyl_art_placeholder(ui, art_rect);
                                }

                                ui.add_space(14.0);

                                // Symmetric Center Alignment for Track Info & Telemetry Badges
                                ui.vertical_centered(|ui| {
                                    let clean_title = truncate_str(song.display_title(), 40);
                                    ui.label(
                                        RichText::new(clean_title)
                                            .strong()
                                            .size(19.0)
                                            .color(c.text_primary),
                                    );

                                    ui.add_space(3.0);

                                    let clean_artist = truncate_str(song.display_artist(), 45);
                                    ui.label(
                                        RichText::new(clean_artist)
                                            .size(13.5)
                                            .color(c.accent_hover),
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
                                            .color(c.text_muted),
                                    );

                                    ui.add_space(10.0);

                                    // Centered audio specs telemetry badges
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
                                            badges.push(format!("XF {}s", self.status.crossfade));
                                        }

                                        let total_badge_w = badges.iter().map(|b| b.len() as f32 * 6.5 + 18.0).sum::<f32>() + (badges.len().saturating_sub(1) as f32 * 6.0);
                                        ui.add_space(((ui.available_width() - total_badge_w) * 0.5).max(0.0));
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        for b in badges {
                                            themed_badge(ui, &b, false, &c);
                                        }
                                    });

                                    if self.visualizer_mode != VisualizerMode::Off && ui.available_height() >= 54.0 {
                                        ui.add_space(10.0);
                                        self.render_visualizer(ui);
                                    }
                                });
                            } else {
                                let art_h = (avail_h - 180.0).clamp(100.0, 220.0).min((ui.available_width() - 24.0).max(100.0));
                                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), art_h), egui::Sense::hover());
                                let art_rect = Rect::from_center_size(rect.center(), Vec2::splat(art_h));
                                paint_vinyl_art_placeholder(ui, art_rect);
                                ui.add_space(14.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(RichText::new("Aether Hi-Fi Engine").strong().color(c.text_primary).size(17.0));
                                    ui.add_space(4.0);
                                    ui.label(RichText::new("No track loaded. Browse Artists, Albums, or Files to queue audio.").size(12.0).color(c.text_muted));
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
                        .fill(c.bg_card)
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, c.border))
                        .inner_margin(egui::Margin::same(margin))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_height((avail_h - margin * 2.0).max(100.0));

                            // Header Row
                            ui.horizontal(|ui| {
                                let total_secs: f64 = self.queue.iter().map(|s| s.duration).sum();
                                ui.vertical(|ui| {
                                    ui.heading(
                                        RichText::new("Up Next")
                                            .color(c.text_primary)
                                            .size(16.0)
                                            .strong(),
                                    );
                                    let sub = format!("{} tracks • {}", self.queue.len(), format_time(total_secs));
                                    ui.label(RichText::new(sub).monospace().size(11.0).color(c.text_muted));
                                });

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if themed_pill_button(ui, "Clear", Vec2::new(48.0, 24.0), "Clear entire queue", &c).clicked() {
                                        self.mpd.send(MpdCommand::ClearQueue);
                                    }
                                    if themed_pill_button(ui, "Shuffle", Vec2::new(56.0, 24.0), "Shuffle queue", &c).clicked() {
                                        self.mpd.send(MpdCommand::ShuffleQueue);
                                    }
                                    if themed_pill_button(ui, "Locate", Vec2::new(52.0, 24.0), "Jump to currently playing song", &c).clicked() {
                                        self.scroll_to_playing = true;
                                    }
                                    if themed_pill_button(ui, "Refresh", Vec2::new(56.0, 24.0), "Refresh queue", &c).clicked() {
                                        self.mpd.send(MpdCommand::FetchQueue);
                                    }
                                });
                            });

                            ui.add_space(10.0);

                            // Precompute filtered indices for live match count & list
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

                            // Queue filter search box: recessed surface with 1px border & vector search icon
                            egui::Frame::none()
                                .fill(c.bg_recessed)
                                .rounding(Rounding::same(7.0))
                                .stroke(Stroke::new(1.0_f32, c.border))
                                .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                                        paint_icon_search(ui.painter(), ic_r.center(), c.text_muted);
                                        ui.add_space(2.0);
                                        let count_str = if !filter.is_empty() {
                                            Some(format!("{}/{}", filtered_indices.len(), self.queue.len()))
                                        } else {
                                            None
                                        };
                                        let extra_w = if !self.queue_filter.is_empty() { 26.0 } else { 0.0 }
                                            + count_str.as_ref().map(|s| s.len() as f32 * 6.5 + 14.0).unwrap_or(0.0);
                                        let text_w = (ui.available_width() - extra_w).max(60.0);
                                        let edit = egui::TextEdit::singleline(&mut self.queue_filter)
                                            .frame(false)
                                            .desired_width(text_w)
                                            .text_color(c.text_primary)
                                            .hint_text("Filter queue by title or artist...");
                                        ui.add(edit);
                                        if let Some(cnt) = count_str {
                                            ui.label(RichText::new(cnt).monospace().size(10.0).color(c.text_muted));
                                        }
                                        if !self.queue_filter.is_empty() && themed_pill_button(ui, "×", Vec2::new(20.0, 20.0), "Clear filter", &c).clicked() {
                                            self.queue_filter.clear();
                                        }
                                    });
                                });

                            ui.add_space(8.0);

                            // Queue List Table (Virtualized with ScrollArea::show_rows)
                            let total_rows = filtered_indices.len();
                            let scroll_area = egui::ScrollArea::vertical().auto_shrink([false; 2]);

                            if total_rows == 0 {
                                scroll_area.show(ui, |ui| {
                                    ui.vertical_centered(|ui| {
                                        ui.add_space(60.0);
                                        let empty_msg = if self.queue.is_empty() { "Queue is empty" } else { "No matching tracks" };
                                        ui.label(RichText::new(empty_msg).size(13.5).color(c.text_secondary));
                                        ui.add_space(4.0);
                                        ui.label(RichText::new("Browse Artists, Albums, or Files to queue audio.").size(11.5).color(c.text_muted));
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

                                        let row_w = (ui.available_width() - 8.0).max(100.0);
                                        let (rect, response) = ui.allocate_exact_size(
                                            Vec2::new(row_w, 44.0),
                                            egui::Sense::click(),
                                        );

                                        let is_hovered = response.hovered();
                                        let bg_color = if is_current {
                                            c.accent_subtle
                                        } else if is_hovered {
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 8)
                                        } else {
                                            Color32::TRANSPARENT
                                        };

                                        ui.painter().rect_filled(rect, Rounding::same(6.0), bg_color);

                                        if is_current {
                                            let accent_rect = Rect::from_min_max(
                                                Pos2::new(rect.left() + 1.0, rect.top() + 7.0),
                                                Pos2::new(rect.left() + 3.5, rect.bottom() - 7.0),
                                            );
                                            ui.painter().rect_filled(accent_rect, Rounding::same(1.5), c.accent);
                                        }

                                        // 1. Left Glyph / Index (wide column handles 4+ digit indices cleanly)
                                        if is_current {
                                            ui.painter().text(
                                                Pos2::new(rect.left() + 21.0, rect.center().y),
                                                egui::Align2::CENTER_CENTER,
                                                "▶",
                                                egui::FontId::proportional(11.5),
                                                c.accent,
                                            );
                                        } else if is_hovered {
                                            ui.painter().text(
                                                Pos2::new(rect.left() + 21.0, rect.center().y),
                                                egui::Align2::CENTER_CENTER,
                                                "▶",
                                                egui::FontId::proportional(10.5),
                                                c.text_secondary,
                                            );
                                        } else {
                                            ui.painter().text(
                                                Pos2::new(rect.left() + 21.0, rect.center().y),
                                                egui::Align2::CENTER_CENTER,
                                                format!("{:02}", idx + 1),
                                                egui::FontId::monospace(10.5),
                                                c.text_muted,
                                            );
                                        }

                                        // 2. Right Area: Delete Button & Duration
                                        let del_rect = Rect::from_center_size(
                                            Pos2::new(rect.right() - 14.0, rect.center().y),
                                            Vec2::new(20.0, 20.0),
                                        );
                                        let is_del_hov = is_hovered && ui.rect_contains_pointer(del_rect);

                                        if is_hovered {
                                            let del_bg = if is_del_hov {
                                                Color32::from_rgb(220, 38, 38)
                                            } else {
                                                Color32::from_rgba_unmultiplied(255, 255, 255, 12)
                                            };
                                            ui.painter().rect_filled(del_rect, Rounding::same(4.0), del_bg);
                                            ui.painter().text(
                                                del_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                "×",
                                                egui::FontId::proportional(13.0),
                                                if is_del_hov { Color32::WHITE } else { c.text_secondary },
                                            );
                                            if is_del_hov {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                            }
                                        }

                                        // Duration: stably anchored right next to delete button
                                        ui.painter().text(
                                            Pos2::new(rect.right() - 32.0, rect.center().y),
                                            egui::Align2::RIGHT_CENTER,
                                            song.format_duration(),
                                            egui::FontId::monospace(10.5),
                                            c.text_muted,
                                        );

                                        // 3. Middle Area: Title & Artist with clipping
                                        let text_left = rect.left() + 42.0;
                                        let text_right = rect.right() - 86.0;
                                        let text_w = (text_right - text_left).max(20.0);
                                        let title_max_chars = ((text_w / 7.2) as usize).max(6);
                                        let artist_max_chars = ((text_w / 6.2) as usize).max(6);

                                        let text_clip = Rect::from_min_max(
                                            Pos2::new(text_left, rect.top()),
                                            Pos2::new(text_right, rect.bottom()),
                                        );
                                        let painter = ui.painter().with_clip_rect(text_clip);

                                        let title_color = if is_current { c.accent_hover } else { c.text_primary };
                                        painter.text(
                                            Pos2::new(text_left, rect.top() + 7.0),
                                            egui::Align2::LEFT_TOP,
                                            truncate_str(song.display_title(), title_max_chars),
                                            egui::FontId::proportional(13.0),
                                            title_color,
                                        );

                                        painter.text(
                                            Pos2::new(text_left, rect.top() + 24.0),
                                            egui::Align2::LEFT_TOP,
                                            truncate_str(song.display_artist(), artist_max_chars),
                                            egui::FontId::proportional(11.0),
                                            c.text_muted,
                                        );

                                        if response.clicked() {
                                            if is_del_hov {
                                                song_to_delete = Some(song.id);
                                            } else {
                                                song_to_play = Some(song.id);
                                            }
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

    fn render_visualizer(&mut self, ui: &mut egui::Ui) {
        let c = self.colors();
        let avail_h = ui.available_height();
        let card_h = avail_h.clamp(84.0, 176.0);
        let is_compact = card_h < 104.0;

        egui::Frame::none()
            .fill(c.bg_recessed)
            .rounding(Rounding::same(8.0))
            .stroke(Stroke::new(1.0_f32, c.border))
            .inner_margin(egui::Margin::symmetric(10.0, 8.0))
            .show(ui, |ui| {
                let inner_w = ui.available_width();
                ui.set_width(inner_w);

                // Top Telemetry Row (live source, peak Hz, quick Spectrum/Wave switch)
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), egui::Sense::hover());
                    let dot_col = if self.vis_snap.is_live { c.accent } else { c.text_muted };
                    ui.painter().circle_filled(dot_rect.center(), 3.0, dot_col);

                    let src_label = if self.vis_snap.is_live {
                        format!("{} • {:.1} kHz", self.vis_snap.active_backend, self.vis_snap.sample_rate as f32 / 1000.0)
                    } else if matches!(self.vis_source, crate::visualizer::VisualizerSource::Auto | crate::visualizer::VisualizerSource::Procedural) {
                        "SYNTH FALLBACK".to_string()
                    } else {
                        self.vis_snap.status_msg.clone()
                    };
                    ui.label(
                        RichText::new(src_label)
                            .monospace()
                            .size(9.5)
                            .color(if self.vis_snap.is_live { c.accent_hover } else { c.text_muted }),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let mode_str = match self.visualizer_mode {
                            VisualizerMode::Spectrum => "Spectrum",
                            VisualizerMode::Waveform => "Wave",
                            VisualizerMode::Off => "Off",
                        };
                        if themed_pill_button(ui, mode_str, Vec2::new(58.0, 18.0), "Switch visualizer mode (Spectrum / Wave)", &c).clicked() {
                            self.visualizer_mode = match self.visualizer_mode {
                                VisualizerMode::Spectrum => VisualizerMode::Waveform,
                                VisualizerMode::Waveform => VisualizerMode::Spectrum,
                                VisualizerMode::Off => VisualizerMode::Spectrum,
                            };
                        }

                        if self.vis_snap.is_live && self.vis_snap.peak_freq_hz > 0.0 {
                            let peak_str = if self.vis_snap.peak_freq_hz >= 1000.0 {
                                format!("{:.2} kHz", self.vis_snap.peak_freq_hz / 1000.0)
                            } else {
                                format!("{:.0} Hz", self.vis_snap.peak_freq_hz)
                            };
                            ui.label(RichText::new(peak_str).monospace().size(9.5).strong().color(c.text_secondary));
                            if self.vis_snap.active_backend.contains("HTTP") || self.vis_snap.active_backend.contains("TCP") || self.vis_snap.active_backend.contains("FIFO") {
                                if themed_pill_button(ui, "+", Vec2::new(18.0, 18.0), "Delay visualizer +25ms to match speakers", &c).clicked() {
                                    self.vis_sync_ms = (self.vis_sync_ms + 25).min(2000);
                                    self.vis_engine.set_sync_delay_ms(self.vis_sync_ms);
                                    self.save_window_state();
                                }
                                ui.label(RichText::new(format!("{}ms", self.vis_sync_ms)).monospace().size(9.0).color(c.text_muted));
                                if themed_pill_button(ui, "-", Vec2::new(18.0, 18.0), "Advance visualizer -25ms to match speakers", &c).clicked() {
                                    self.vis_sync_ms = (self.vis_sync_ms - 25).max(80);
                                    self.vis_engine.set_sync_delay_ms(self.vis_sync_ms);
                                    self.save_window_state();
                                }
                            }
                        } else if !self.vis_snap.is_live {
                            if themed_pill_button(ui, "FFT Setup", Vec2::new(62.0, 18.0), "Configure Audio Loopback or MPD Stream", &c).clicked() {
                                self.active_tab = ActiveTab::Outputs;
                            }
                        }
                    });
                });

                ui.add_space(4.0);

                let axis_h = if self.visualizer_mode == VisualizerMode::Spectrum && !is_compact { 14.0 } else { 0.0 };
                let plot_h = (card_h - 42.0 - axis_h).max(40.0);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(inner_w, plot_h), egui::Sense::hover());

                let hover_info = if self.vis_snap.is_live {
                    let peak_str = if self.vis_snap.peak_freq_hz >= 1000.0 {
                        format!("{:.2} kHz", self.vis_snap.peak_freq_hz / 1000.0)
                    } else {
                        format!("{:.0} Hz", self.vis_snap.peak_freq_hz)
                    };
                    format!(
                        "Real-time FFT (32 Hz - 16 kHz)\nSource: {} • {}\nPeak Frequency: {}",
                        self.vis_snap.active_backend, self.vis_snap.status_msg, peak_str
                    )
                } else {
                    format!(
                        "Visualizer: {} ({})\nClick 'FFT Setup' or open Audio & DSP to connect a live stream",
                        self.vis_source.short_label(),
                        self.vis_snap.status_msg
                    )
                };
                resp.on_hover_text(hover_info);

                if self.visualizer_mode == VisualizerMode::Spectrum {
                    // Subtle dB reference gridlines
                    for frac in [0.25_f32, 0.5, 0.75] {
                        let gy = rect.bottom() - rect.height() * frac;
                        ui.painter().hline(
                            rect.x_range(),
                            gy,
                            Stroke::new(0.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 14)),
                        );
                    }
                    ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0_f32, c.border));

                    let bar_count = self.vis_bars.len().max(1);
                    let gap = 3.0;
                    let bar_w = ((rect.width() - (gap * (bar_count as f32 - 1.0))) / bar_count as f32).max(2.0);
                    let bar_color = Color32::from_rgba_unmultiplied(c.accent.r(), c.accent.g(), c.accent.b(), 210);
                    let cap_color = c.accent_hover;

                    for i in 0..bar_count {
                        let x = rect.left() + i as f32 * (bar_w + gap);
                        let amp = (self.vis_bars[i] * (rect.height() - 4.0)).clamp(2.0, rect.height());

                        let bar_rect = Rect::from_min_max(
                            Pos2::new(x, rect.bottom() - amp),
                            Pos2::new(x + bar_w, rect.bottom()),
                        );

                        ui.painter().rect_filled(
                            bar_rect,
                            Rounding { nw: 2.0, ne: 2.0, sw: 0.0, se: 0.0 },
                            bar_color,
                        );

                        // Bright peak-hold needle above bar
                        if self.vis_peaks[i] > 0.03 {
                            let peak_h = (self.vis_peaks[i] * (rect.height() - 4.0)).clamp(2.0, rect.height());
                            let peak_y = (rect.bottom() - peak_h - 2.0).max(rect.top());
                            ui.painter().rect_filled(
                                Rect::from_min_size(Pos2::new(x, peak_y), Vec2::new(bar_w, 1.8)),
                                Rounding::same(0.5),
                                cap_color,
                            );
                        }
                    }

                    // Frequency Axis Scale (32 Hz .. 16 kHz logarithmic)
                    if axis_h > 0.0 {
                        let (axis_rect, _) = ui.allocate_exact_size(Vec2::new(inner_w, axis_h), egui::Sense::hover());
                        let labels = [
                            (0.0_f32, "32Hz", egui::Align2::LEFT_CENTER),
                            (0.22, "125Hz", egui::Align2::CENTER_CENTER),
                            (0.44, "500Hz", egui::Align2::CENTER_CENTER),
                            (0.56, "1kHz", egui::Align2::CENTER_CENTER),
                            (0.78, "4kHz", egui::Align2::CENTER_CENTER),
                            (1.0, "16kHz", egui::Align2::RIGHT_CENTER),
                        ];
                        for (pct, txt, align) in labels {
                            let lx = axis_rect.left() + pct * axis_rect.width();
                            ui.painter().text(
                                Pos2::new(lx, axis_rect.center().y + 1.0),
                                align,
                                txt,
                                egui::FontId::monospace(9.0),
                                c.text_muted,
                            );
                        }
                    }
                } else if self.visualizer_mode == VisualizerMode::Waveform {
                    let center_y = rect.center().y;
                    ui.painter().hline(
                        rect.x_range(),
                        center_y,
                        Stroke::new(0.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 16)),
                    );

                    let points_count = crate::visualizer::WAVEFORM_POINTS;
                    let mut points: Vec<Pos2> = Vec::with_capacity(points_count);
                    let mut points_mirror: Vec<Pos2> = Vec::with_capacity(points_count);
                    let time = ui.input(|i| i.time) as f32;
                    let is_playing = self.status.state == PlayState::Play;
                    let max_idx = self.vis_bars.len().saturating_sub(1);

                    let glow_color = Color32::from_rgba_unmultiplied(c.accent.r(), c.accent.g(), c.accent.b(), 45);
                    let sharp_color = c.accent_hover;
                    let sharp_mirror = Color32::from_rgba_unmultiplied(c.accent_hover.r(), c.accent_hover.g(), c.accent_hover.b(), 160);

                    if self.vis_snap.is_live {
                        for i in 0..points_count {
                            let pct = i as f32 / (points_count - 1) as f32;
                            let x = rect.left() + pct * rect.width();
                            let sample = (self.vis_wave_smooth[i] * 1.45).clamp(-1.0, 1.0);
                            let y = (center_y + sample * (rect.height() * 0.44)).clamp(rect.top() + 2.0, rect.bottom() - 2.0);
                            points.push(Pos2::new(x, y));
                        }
                        for window in points.windows(2) {
                            ui.painter().line_segment([window[0], window[1]], Stroke::new(4.0_f32, glow_color));
                        }
                        for window in points.windows(2) {
                            ui.painter().line_segment([window[0], window[1]], Stroke::new(2.0_f32, sharp_color));
                        }
                    } else {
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

                        for window in points.windows(2) {
                            ui.painter().line_segment([window[0], window[1]], Stroke::new(4.0_f32, glow_color));
                        }
                        for window in points_mirror.windows(2) {
                            ui.painter().line_segment([window[0], window[1]], Stroke::new(4.0_f32, glow_color));
                        }
                        for window in points.windows(2) {
                            ui.painter().line_segment([window[0], window[1]], Stroke::new(2.0_f32, sharp_color));
                        }
                        for window in points_mirror.windows(2) {
                            ui.painter().line_segment([window[0], window[1]], Stroke::new(1.5_f32, sharp_mirror));
                        }
                    }
                }
            });
    }

    fn render_artists(&mut self, ui: &mut egui::Ui) {
        let c = self.colors();
        let avail_h = ui.available_height();
        let margin = if ui.available_width() < 600.0 { 12.0 } else { 18.0 };
        let mut artist_to_open: Option<ArtistCardData> = None;
        let mut album_to_open: Option<String> = None;
        let mut track_to_add: Option<String> = None;
        #[allow(unused_mut)]
        let mut play_artist_tracks: Option<Vec<String>> = None;
        #[allow(unused_mut)]
        let mut add_all_artist_tracks: Option<Vec<String>> = None;

        egui::Frame::none()
            .fill(c.bg_card)
            .rounding(Rounding::same(10.0))
            .stroke(Stroke::new(1.0_f32, c.border))
            .inner_margin(egui::Margin::same(margin))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height((avail_h - margin * 2.0).max(120.0));
                if let Some(ref current_artist) = self.selected_artist_view.clone() {
                    // DEDICATED ARTIST DETAILS VIEW
                    ui.horizontal(|ui| {
                        if themed_pill_button(ui, "← All Artists", Vec2::new(100.0, 26.0), "Back to artists grid", &c).clicked() {
                            self.selected_artist_view = None;
                        }
                    });

                    ui.add_space(14.0);

                    // Upper Section: Large Artist Avatar & Meta
                    ui.horizontal(|ui| {
                        let avatar_size = 104.0_f32;
                        let (avatar_rect, _) = ui.allocate_exact_size(Vec2::splat(avatar_size), egui::Sense::hover());

                        let tex_opt = self.get_or_fetch_art(&current_artist.sample_file);
                        if let Some(ref tex) = tex_opt {
                            let s1 = avatar_rect.translate(Vec2::new(0.0, 4.0));
                            ui.painter().rect_filled(s1, Rounding::same(12.0), Color32::from_rgba_unmultiplied(0, 0, 0, 100));
                            ui.painter().image(
                                tex.id(),
                                avatar_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            ui.painter().rect_stroke(avatar_rect, Rounding::same(12.0), Stroke::new(1.5_f32, c.accent));
                        } else {
                            paint_artist_avatar(ui, avatar_rect, &current_artist.name);
                        }

                        ui.add_space(18.0);

                        ui.vertical(|ui| {
                            ui.add_space(4.0);
                            ui.label(RichText::new(&current_artist.name).size(24.0).strong().color(c.text_primary));
                            ui.add_space(4.0);
                            let sub = format!("{} albums • {} tracks in library", current_artist.album_count, current_artist.track_count);
                            ui.label(RichText::new(sub).monospace().size(12.0).color(c.text_secondary));
                            ui.add_space(12.0);

                            ui.horizontal(|ui| {
                                if accent_pill_button(ui, "▶ Play All", Vec2::new(104.0, 28.0), "Clear queue and play artist", &c).clicked() {
                                    self.mpd.send(MpdCommand::PlayArtist(current_artist.name.clone()));
                                }
                                ui.add_space(8.0);
                                if themed_pill_button(ui, "+ Add to Queue", Vec2::new(118.0, 28.0), "Queue all tracks by this artist", &c).clicked() {
                                    self.mpd.send(MpdCommand::AddArtist(current_artist.name.clone()));
                                }
                            });
                        });
                    });

                    ui.add_space(14.0);
                    let sep = ui.available_rect_before_wrap();
                    ui.painter().hline(sep.x_range(), sep.top(), Stroke::new(1.0_f32, c.border));
                    ui.add_space(10.0);

                    let cols_h = ui.available_height().max(80.0);
                    ui.columns(2, |cols_ui| {
                        // Left Column: Discography Albums
                        cols_ui[0].allocate_ui_with_layout(
                            Vec2::new(cols_ui[0].available_width(), cols_h),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.label(RichText::new(format!("Discography ({})", self.artist_albums.len())).size(14.5).strong().color(c.text_primary));
                                ui.add_space(8.0);

                                egui::ScrollArea::vertical().id_salt("artist_discog_scroll").auto_shrink([false, false]).show(ui, |ui| {
                                    if self.artist_albums.is_empty() {
                                        ui.label(RichText::new("No albums listed").color(c.text_muted).size(12.0));
                                    } else {
                                        for album_name in &self.artist_albums {
                                            let is_selected = self.selected_album.as_deref() == Some(album_name.as_str());
                                            let (row_rect, resp) = ui.allocate_exact_size(
                                                Vec2::new(ui.available_width(), 34.0),
                                                egui::Sense::click(),
                                            );

                                            let bg = if is_selected {
                                                c.accent_subtle
                                            } else if resp.hovered() {
                                                Color32::from_rgba_unmultiplied(255, 255, 255, 8)
                                            } else {
                                                c.bg_recessed
                                            };
                                            ui.painter().rect_filled(row_rect, Rounding::same(6.0), bg);

                                            if is_selected {
                                                let bar = Rect::from_min_max(
                                                    Pos2::new(row_rect.left() + 3.0, row_rect.top() + 7.0),
                                                    Pos2::new(row_rect.left() + 5.5, row_rect.bottom() - 7.0),
                                                );
                                                ui.painter().rect_filled(bar, Rounding::same(1.0), c.accent);
                                            }

                                            let fg = if is_selected { c.accent_hover } else { c.text_primary };
                                            ui.painter().text(
                                                Pos2::new(row_rect.left() + 12.0, row_rect.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                truncate_str(album_name, 34),
                                                egui::FontId::proportional(12.5),
                                                fg,
                                            );

                                            if resp.clicked() {
                                                album_to_open = Some(album_name.clone());
                                            }
                                            ui.add_space(2.0);
                                        }
                                    }
                                });
                            },
                        );

                        // Right Column: Album Tracks
                        cols_ui[1].allocate_ui_with_layout(
                            Vec2::new(cols_ui[1].available_width(), cols_h),
                            Layout::top_down(Align::Min),
                            |ui| {
                                let title = self.selected_album.as_deref().unwrap_or("Select an Album");
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(format!("Tracks ({})", self.album_tracks.len())).size(14.5).strong().color(c.text_primary));
                                    ui.label(RichText::new(format!("• {}", truncate_str(title, 24))).size(11.5).color(c.text_muted));
                                });
                                ui.add_space(8.0);

                                egui::ScrollArea::vertical().id_salt("artist_tracks_scroll").auto_shrink([false, false]).show(ui, |ui| {
                                    if self.album_tracks.is_empty() {
                                        ui.label(RichText::new("Select an album to view tracks").color(c.text_muted).size(12.0));
                                    } else {
                                        for track in &self.album_tracks {
                                            let (row_rect, resp) = ui.allocate_exact_size(
                                                Vec2::new(ui.available_width(), 32.0),
                                                egui::Sense::click(),
                                            );
                                            let add_btn_rect = Rect::from_center_size(
                                                Pos2::new(row_rect.right() - 18.0, row_rect.center().y),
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
                                                egui::FontId::monospace(10.5),
                                                c.text_muted,
                                            );

                                            let title_clip = Rect::from_min_max(
                                                Pos2::new(row_rect.left() + 30.0, row_rect.top()),
                                                Pos2::new(row_rect.right() - 82.0, row_rect.bottom()),
                                            );
                                            ui.painter().with_clip_rect(title_clip).text(
                                                Pos2::new(row_rect.left() + 30.0, row_rect.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                track.display_title(),
                                                egui::FontId::proportional(12.5),
                                                c.text_primary,
                                            );

                                            ui.painter().text(
                                                Pos2::new(row_rect.right() - 38.0, row_rect.center().y),
                                                egui::Align2::RIGHT_CENTER,
                                                track.format_duration(),
                                                egui::FontId::monospace(10.5),
                                                c.text_muted,
                                            );

                                            let btn_bg = if add_hovered { c.accent } else { c.bg_elevated };
                                            let btn_fg = if add_hovered { Color32::BLACK } else { c.text_secondary };
                                            ui.painter().rect_filled(add_btn_rect, Rounding::same(4.0), btn_bg);
                                            ui.painter().text(add_btn_rect.center(), egui::Align2::CENTER_CENTER, "+", egui::FontId::proportional(12.0), btn_fg);

                                            if resp.clicked() {
                                                track_to_add = Some(track.file.clone());
                                            }
                                            ui.add_space(2.0);
                                        }
                                    }
                                });
                            },
                        );
                    });
                } else {
                    // ARTWORK & AVATAR VISUAL ARTIST GRID
                    // Responsive Header Bar
                    let avail_header_w = ui.available_width();
                    if avail_header_w < 540.0 {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.heading(
                                    RichText::new("Artists")
                                        .color(Color32::from_rgb(244, 244, 245))
                                        .size(17.0)
                                        .strong(),
                                );
                                let count_str = format!("{} artists in library", self.artists.len());
                                ui.label(RichText::new(count_str).size(11.0).color(c.text_muted));
                            });

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if pill_text_button(ui, "Refresh", Vec2::new(62.0, 24.0), "Fetch all artists").clicked() {
                                    self.mpd.send(MpdCommand::ListArtists);
                                }
                                ui.add_space(6.0);
                                let (play_all_rect, play_all_resp) = ui.allocate_exact_size(Vec2::new(90.0, 24.0), egui::Sense::click());
                                let p_bg = if play_all_resp.hovered() { c.accent } else { c.accent_subtle };
                                ui.painter().rect_filled(play_all_rect, Rounding::same(6.0), p_bg);
                                let p_fg = if play_all_resp.hovered() { Color32::WHITE } else { c.accent };
                                ui.painter().text(play_all_rect.center(), egui::Align2::CENTER_CENTER, "▶ Play All", egui::FontId::proportional(11.5), p_fg);
                                if play_all_resp.clicked() {
                                    self.mpd.send(MpdCommand::PlayAll);
                                }
                            });
                        });

                        ui.add_space(8.0);

                        egui::Frame::none()
                            .fill(c.bg_recessed)
                            .rounding(Rounding::same(6.0))
                            .stroke(Stroke::new(1.0_f32, c.border))
                            .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                                    paint_icon_search(ui.painter(), ic_r.center(), c.text_muted);
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.artist_filter)
                                            .desired_width((ui.available_width() - 32.0).max(60.0))
                                            .hint_text("Search artists...")
                                            .text_color(c.text_primary)
                                            .frame(false),
                                    );
                                    if !self.artist_filter.is_empty() && themed_pill_button(ui, "×", Vec2::new(18.0, 18.0), "Clear", &c).clicked() {
                                        self.artist_filter.clear();
                                    }
                                });
                            });
                    } else {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.heading(
                                    RichText::new("Artists")
                                        .color(c.text_primary)
                                        .size(16.0)
                                        .strong(),
                                );
                                let count_str = format!("{} artists in library", self.artists.len());
                                ui.label(RichText::new(count_str).monospace().size(11.0).color(c.text_muted));
                            });

                            ui.add_space(16.0);

                            egui::Frame::none()
                                .fill(c.bg_recessed)
                                .rounding(Rounding::same(6.0))
                                .stroke(Stroke::new(1.0_f32, c.border))
                                .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                                        paint_icon_search(ui.painter(), ic_r.center(), c.text_muted);
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.artist_filter)
                                                .desired_width((avail_header_w - 340.0).clamp(140.0, 240.0))
                                                .hint_text("Search artists...")
                                                .text_color(c.text_primary)
                                                .frame(false),
                                        );
                                        if !self.artist_filter.is_empty() && themed_pill_button(ui, "×", Vec2::new(18.0, 18.0), "Clear", &c).clicked() {
                                            self.artist_filter.clear();
                                        }
                                    });
                                });

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if themed_pill_button(ui, "Refresh", Vec2::new(66.0, 26.0), "Fetch all artists", &c).clicked() {
                                    self.mpd.send(MpdCommand::ListArtists);
                                }
                                ui.add_space(8.0);
                                if accent_pill_button(ui, "▶ Play All", Vec2::new(92.0, 26.0), "Play all music in library", &c).clicked() {
                                    self.mpd.send(MpdCommand::PlayAll);
                                }
                            });
                        });
                    }

                    ui.add_space(14.0);

                    // Responsive Grid of Artist Cards
                    let filter = self.artist_filter.trim().to_lowercase();
                    let matching_artists: Vec<ArtistCardData> = self.artists
                        .iter()
                        .filter(|a| filter.is_empty() || a.name.to_lowercase().contains(&filter))
                        .cloned()
                        .collect();

                    egui::ScrollArea::vertical().id_salt("artists_grid_scroll").auto_shrink([false, false]).show(ui, |ui| {
                        let avail_w = (ui.available_width() - 8.0).max(120.0);
                        let min_card_w = 150.0_f32;
                        let gap = 12.0_f32;
                        let cols = (((avail_w + gap) / (min_card_w + gap)).floor() as usize).max(1);
                        let card_w = ((avail_w - (gap * (cols - 1) as f32)) / cols as f32).floor().max(80.0);
                        if matching_artists.is_empty() {
                            ui.add_space(40.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new("No artists found").size(14.0).weak());
                            });
                        } else {
                            let rows = (matching_artists.len() + cols - 1) / cols;
                            for r in 0..rows {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    for col in 0..cols {
                                        let idx = r * cols + col;
                                        if idx < matching_artists.len() {
                                            let artist = &matching_artists[idx];
                                            let (card_rect, card_resp) = ui.allocate_exact_size(
                                                Vec2::new(card_w, card_w + 48.0),
                                                egui::Sense::click(),
                                            );

                                            let is_hovered = card_resp.hovered();

                                            if is_hovered {
                                                ui.painter().rect_filled(
                                                    card_rect.expand(4.0),
                                                    Rounding::same(8.0),
                                                    Color32::from_rgba_unmultiplied(255, 255, 255, 8),
                                                );
                                            }

                                            // Avatar in upper part
                                            let avatar_size = (card_w - 16.0).min(130.0);
                                            let avatar_rect = Rect::from_center_size(
                                                Pos2::new(card_rect.center().x, card_rect.top() + avatar_size * 0.5 + 8.0),
                                                Vec2::splat(avatar_size),
                                            );

                                            // Drop shadow
                                            let shadow_rect = avatar_rect.translate(Vec2::new(0.0, 4.0));
                                            let shadow_a1 = if is_hovered { 65 } else { 35 };
                                            let shadow_a2 = if is_hovered { 100 } else { 60 };
                                            ui.painter().rect_filled(shadow_rect.expand(3.0), Rounding::same(14.0), Color32::from_rgba_unmultiplied(0, 0, 0, shadow_a1));
                                            ui.painter().rect_filled(shadow_rect, Rounding::same(12.0), Color32::from_rgba_unmultiplied(0, 0, 0, shadow_a2));

                                            let tex_opt = self.get_or_fetch_art(&artist.sample_file);
                                            if let Some(ref tex) = tex_opt {
                                                egui::Image::from_texture((tex.id(), tex.size_vec2()))
                                                    .rounding(Rounding::same(12.0))
                                                    .paint_at(ui, avatar_rect);
                                                let stroke_color = if is_hovered {
                                                    c.accent
                                                } else {
                                                    Color32::from_rgba_unmultiplied(255, 255, 255, 20)
                                                };
                                                ui.painter().rect_stroke(
                                                    avatar_rect,
                                                    Rounding::same(12.0),
                                                    Stroke::new(if is_hovered { 1.5_f32 } else { 1.0_f32 }, stroke_color),
                                                );
                                            } else {
                                                paint_artist_avatar(ui, avatar_rect, &artist.name);
                                            }

                                            let play_btn_center = Pos2::new(avatar_rect.right() - 16.0, avatar_rect.bottom() - 16.0);
                                            let play_btn_rect = Rect::from_center_size(play_btn_center, Vec2::splat(30.0));
                                            let play_hovered = ui.rect_contains_pointer(play_btn_rect);

                                            if is_hovered {
                                                ui.painter().rect_stroke(
                                                    avatar_rect,
                                                    Rounding::same(12.0),
                                                    Stroke::new(1.5_f32, c.accent),
                                                );

                                                let pb_bg = if play_hovered { c.accent_hover } else { c.accent };
                                                ui.painter().circle_filled(play_btn_center, 14.0, pb_bg);
                                                let tc = play_btn_center + Vec2::new(1.0, 0.0);
                                                let p1 = tc + Vec2::new(-3.5, -4.5);
                                                let p2 = tc + Vec2::new(-3.5, 4.5);
                                                let p3 = tc + Vec2::new(5.0, 0.0);
                                                ui.painter().add(egui::Shape::convex_polygon(vec![p1, p2, p3], Color32::BLACK, Stroke::NONE));
                                            }

                                            // Text below avatar
                                            let name_pos = Pos2::new(card_rect.center().x, avatar_rect.bottom() + 10.0);
                                            ui.painter().text(
                                                name_pos,
                                                egui::Align2::CENTER_TOP,
                                                truncate_str(&artist.name, 20),
                                                egui::FontId::proportional(13.5),
                                                if is_hovered { c.accent_hover } else { Color32::from_rgb(244, 244, 245) },
                                            );

                                            let meta_str = format!("{} albums • {} tracks", artist.album_count, artist.track_count);
                                            let meta_pos = Pos2::new(card_rect.center().x, name_pos.y + 18.0);
                                            ui.painter().text(
                                                meta_pos,
                                                egui::Align2::CENTER_TOP,
                                                truncate_str(&meta_str, 24),
                                                egui::FontId::proportional(11.0),
                                                Color32::from_rgb(113, 113, 122),
                                            );

                                            if card_resp.clicked() {
                                                if is_hovered && play_hovered {
                                                    self.mpd.send(MpdCommand::PlayArtist(artist.name.clone()));
                                                } else {
                                                    artist_to_open = Some(artist.clone());
                                                }
                                            }
                                        }
                                    }
                                });
                                ui.add_space(gap);
                            }
                        }
                    });
                }
            });

        if let Some(artist) = artist_to_open {
            self.selected_artist_view = Some(artist.clone());
            self.selected_artist = Some(artist.name.clone());
            self.artist_albums.clear();
            self.album_tracks.clear();
            self.mpd.send(MpdCommand::ListAlbums(artist.name));
        }

        if let Some(album) = album_to_open {
            self.selected_album = Some(album.clone());
            self.album_tracks.clear();
            self.mpd.send(MpdCommand::ListAlbumTracks(album));
        }

        if let Some(file) = track_to_add {
            self.mpd.send(MpdCommand::Add(file));
        }

        if let Some(files) = add_all_artist_tracks {
            for f in files {
                self.mpd.send(MpdCommand::Add(f));
            }
        }

        if let Some(files) = play_artist_tracks {
            self.mpd.send(MpdCommand::ClearQueue);
            for f in files {
                self.mpd.send(MpdCommand::Add(f));
            }
            self.mpd.send(MpdCommand::Play);
        }
    }

    fn render_albums(&mut self, ui: &mut egui::Ui) {
        let c = self.colors();
        let avail_h = ui.available_height();
        let margin = if ui.available_width() < 600.0 { 12.0 } else { 18.0 };
        let mut album_to_open: Option<AlbumCardData> = None;
        let mut track_to_add: Option<String> = None;
        #[allow(unused_mut)]
        let mut play_album_tracks: Option<Vec<String>> = None;
        #[allow(unused_mut)]
        let mut add_all_album_tracks: Option<Vec<String>> = None;

        egui::Frame::none()
            .fill(c.bg_card)
            .rounding(Rounding::same(10.0))
            .stroke(Stroke::new(1.0_f32, c.border))
            .inner_margin(egui::Margin::same(margin))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height((avail_h - margin * 2.0).max(120.0));
                if let Some(ref current_album) = self.selected_album_view.clone() {
                    // DEDICATED ALBUM DETAILS VIEW
                    ui.horizontal(|ui| {
                        if themed_pill_button(ui, "← All Albums", Vec2::new(100.0, 26.0), "Back to album grid", &c).clicked() {
                            self.selected_album_view = None;
                        }
                    });

                    ui.add_space(12.0);

                    // Upper Section: Large Album Art + Rich Metadata
                    let total_secs: f64 = self.standalone_album_tracks.iter().map(|s| s.duration).sum();
                    let effective_secs = if total_secs > 0.0 { total_secs } else { current_album.total_duration };

                    let art_size = (ui.available_width() * 0.25).clamp(110.0, 190.0);
                    ui.horizontal(|ui| {
                        let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(art_size), egui::Sense::hover());

                        let tex_opt = self.get_or_fetch_art(&current_album.sample_file);
                        if let Some(ref tex) = tex_opt {
                            let s1 = art_rect.translate(Vec2::new(0.0, 6.0));
                            ui.painter().rect_filled(s1, Rounding::same(12.0), Color32::from_rgba_unmultiplied(0, 0, 0, 120));
                            ui.painter().image(
                                tex.id(),
                                art_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            ui.painter().rect_stroke(art_rect, Rounding::same(10.0), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 25)));
                        } else {
                            paint_vinyl_art_placeholder(ui, art_rect);
                        }

                        ui.add_space(18.0);

                        ui.vertical(|ui| {
                            ui.add_space(4.0);
                            ui.label(RichText::new(&current_album.name).size(22.0).strong().color(c.text_primary));
                            ui.add_space(4.0);
                            ui.label(RichText::new(&current_album.artist).size(15.0).strong().color(c.accent_hover));
                            ui.add_space(8.0);

                            // Metadata Badges Row
                            ui.horizontal(|ui| {
                                if !current_album.year.is_empty() {
                                    themed_badge(ui, &current_album.year, false, &c);
                                }
                                if !current_album.genre.is_empty() {
                                    themed_badge(ui, &current_album.genre, false, &c);
                                }
                                let track_count_val = if !self.standalone_album_tracks.is_empty() {
                                    self.standalone_album_tracks.len() as u32
                                } else {
                                    current_album.track_count
                                };
                                themed_badge(ui, &format!("{} tracks", track_count_val), false, &c);
                                themed_badge(ui, &format_time(effective_secs), false, &c);
                            });

                            ui.add_space(16.0);

                            // Action Buttons
                            ui.horizontal(|ui| {
                                if accent_pill_button(ui, "▶ Play Album", Vec2::new(108.0, 30.0), "Clear queue and play album", &c).clicked() {
                                    self.mpd.send(MpdCommand::PlayAlbum(current_album.name.clone()));
                                }
                                ui.add_space(8.0);
                                if themed_pill_button(ui, "+ Add to Queue", Vec2::new(118.0, 30.0), "Append all album tracks to queue", &c).clicked() {
                                    self.mpd.send(MpdCommand::AddAlbum(current_album.name.clone()));
                                }
                            });
                        });
                    });

                    ui.add_space(14.0);
                    let sep = ui.available_rect_before_wrap();
                    ui.painter().hline(sep.x_range(), sep.top(), Stroke::new(1.0_f32, c.border));
                    ui.add_space(10.0);

                    // Lower Section: Full Track Listing
                    egui::ScrollArea::vertical().id_salt("album_detail_tracks_scroll").auto_shrink([false, false]).show(ui, |ui| {
                        if self.standalone_album_tracks.is_empty() {
                            ui.add_space(20.0);
                            ui.label(RichText::new("Loading album tracks...").color(c.text_muted).size(12.5));
                        } else {
                            for track in &self.standalone_album_tracks {
                                let (row_rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 34.0),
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
                                    egui::FontId::monospace(11.0),
                                    c.text_muted,
                                );

                                let title_clip = Rect::from_min_max(
                                    Pos2::new(row_rect.left() + 42.0, row_rect.top()),
                                    Pos2::new(row_rect.right() - 88.0, row_rect.bottom()),
                                );
                                ui.painter().with_clip_rect(title_clip).text(
                                    Pos2::new(row_rect.left() + 42.0, row_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    track.display_title(),
                                    egui::FontId::proportional(13.0),
                                    c.text_primary,
                                );

                                ui.painter().text(
                                    Pos2::new(row_rect.right() - 48.0, row_rect.center().y),
                                    egui::Align2::RIGHT_CENTER,
                                    track.format_duration(),
                                    egui::FontId::monospace(11.0),
                                    c.text_muted,
                                );

                                let btn_bg = if add_hovered { c.accent } else { c.bg_elevated };
                                let btn_fg = if add_hovered { Color32::BLACK } else { c.text_secondary };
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
                    // ARTWORK-RICH RESPONSIVE ALBUM GRID
                    // Responsive Header Bar
                    let avail_header_w = ui.available_width();
                    if avail_header_w < 540.0 {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.heading(
                                    RichText::new("Albums")
                                        .color(Color32::from_rgb(244, 244, 245))
                                        .size(17.0)
                                        .strong(),
                                );
                                let count_str = format!("{} albums in library", self.all_albums.len());
                                ui.label(RichText::new(count_str).size(11.0).color(c.text_muted));
                            });

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if pill_text_button(ui, "Refresh", Vec2::new(62.0, 24.0), "Fetch all albums").clicked() {
                                    self.mpd.send(MpdCommand::ListAllAlbums);
                                }
                                ui.add_space(6.0);
                                let (play_all_rect, play_all_resp) = ui.allocate_exact_size(Vec2::new(90.0, 24.0), egui::Sense::click());
                                let p_bg = if play_all_resp.hovered() { c.accent } else { c.accent_subtle };
                                ui.painter().rect_filled(play_all_rect, Rounding::same(6.0), p_bg);
                                let p_fg = if play_all_resp.hovered() { Color32::WHITE } else { c.accent };
                                ui.painter().text(play_all_rect.center(), egui::Align2::CENTER_CENTER, "▶ Play All", egui::FontId::proportional(11.5), p_fg);
                                if play_all_resp.clicked() {
                                    self.mpd.send(MpdCommand::PlayAll);
                                }
                            });
                        });

                        ui.add_space(8.0);

                        egui::Frame::none()
                            .fill(c.bg_recessed)
                            .rounding(Rounding::same(6.0))
                            .stroke(Stroke::new(1.0_f32, c.border))
                            .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                                    paint_icon_search(ui.painter(), ic_r.center(), c.text_muted);
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.all_albums_filter)
                                            .desired_width((ui.available_width() - 32.0).max(60.0))
                                            .hint_text("Filter albums or artists...")
                                            .text_color(c.text_primary)
                                            .frame(false),
                                    );
                                    if !self.all_albums_filter.is_empty() && themed_pill_button(ui, "×", Vec2::new(18.0, 18.0), "Clear", &c).clicked() {
                                        self.all_albums_filter.clear();
                                    }
                                });
                            });
                    } else {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.heading(
                                    RichText::new("Albums")
                                        .color(c.text_primary)
                                        .size(16.0)
                                        .strong(),
                                );
                                let count_str = format!("{} albums in library", self.all_albums.len());
                                ui.label(RichText::new(count_str).monospace().size(11.0).color(c.text_muted));
                            });

                            ui.add_space(16.0);

                            egui::Frame::none()
                                .fill(c.bg_recessed)
                                .rounding(Rounding::same(6.0))
                                .stroke(Stroke::new(1.0_f32, c.border))
                                .inner_margin(egui::Margin::symmetric(10.0, 5.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                                        paint_icon_search(ui.painter(), ic_r.center(), c.text_muted);
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.all_albums_filter)
                                                .desired_width((avail_header_w - 340.0).clamp(140.0, 240.0))
                                                .hint_text("Filter albums or artists...")
                                                .text_color(c.text_primary)
                                                .frame(false),
                                        );
                                        if !self.all_albums_filter.is_empty() && themed_pill_button(ui, "×", Vec2::new(18.0, 18.0), "Clear", &c).clicked() {
                                            self.all_albums_filter.clear();
                                        }
                                    });
                                });

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if themed_pill_button(ui, "Refresh", Vec2::new(66.0, 26.0), "Fetch all albums", &c).clicked() {
                                    self.mpd.send(MpdCommand::ListAllAlbums);
                                }
                                ui.add_space(8.0);
                                if accent_pill_button(ui, "▶ Play All", Vec2::new(92.0, 26.0), "Play all albums in library", &c).clicked() {
                                    self.mpd.send(MpdCommand::PlayAll);
                                }
                            });
                        });
                    }

                    ui.add_space(14.0);

                    // Responsive Grid of Album Cards
                    let filter = self.all_albums_filter.trim().to_lowercase();
                    let matching_albums: Vec<AlbumCardData> = self.all_albums
                        .iter()
                        .filter(|a| {
                            filter.is_empty()
                                || a.name.to_lowercase().contains(&filter)
                                || a.artist.to_lowercase().contains(&filter)
                        })
                        .cloned()
                        .collect();

                    egui::ScrollArea::vertical().id_salt("albums_grid_scroll").auto_shrink([false, false]).show(ui, |ui| {
                        let avail_w = (ui.available_width() - 8.0).max(120.0);
                        let min_card_w = 150.0_f32;
                        let gap = 12.0_f32;
                        let cols = (((avail_w + gap) / (min_card_w + gap)).floor() as usize).max(1);
                        let card_w = ((avail_w - (gap * (cols - 1) as f32)) / cols as f32).floor().max(80.0);
                        if matching_albums.is_empty() {
                            ui.add_space(40.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new("No albums found").size(14.0).weak());
                            });
                        } else {
                            let rows = (matching_albums.len() + cols - 1) / cols;
                            for r in 0..rows {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = gap;
                                    for col in 0..cols {
                                        let idx = r * cols + col;
                                        if idx < matching_albums.len() {
                                            let album = &matching_albums[idx];
                                            let (card_rect, card_resp) = ui.allocate_exact_size(
                                                Vec2::new(card_w, card_w + 58.0),
                                                egui::Sense::click(),
                                            );

                                            let is_hovered = card_resp.hovered();

                                            // Draw subtle card background on hover
                                            if is_hovered {
                                                ui.painter().rect_filled(
                                                    card_rect.expand(4.0),
                                                    Rounding::same(8.0),
                                                    Color32::from_rgba_unmultiplied(255, 255, 255, 8),
                                                );
                                            }

                                            // 1:1 Square Artwork
                                            let art_rect = Rect::from_min_size(card_rect.min, Vec2::splat(card_w));

                                            // Soft Drop Shadow
                                            let shadow_rect = art_rect.translate(Vec2::new(0.0, 4.0));
                                            let shadow_a1 = if is_hovered { 65 } else { 35 };
                                            let shadow_a2 = if is_hovered { 100 } else { 60 };
                                            ui.painter().rect_filled(shadow_rect.expand(3.0), Rounding::same(12.0), Color32::from_rgba_unmultiplied(0, 0, 0, shadow_a1));
                                            ui.painter().rect_filled(shadow_rect, Rounding::same(10.0), Color32::from_rgba_unmultiplied(0, 0, 0, shadow_a2));

                                            let tex_opt = self.get_or_fetch_art(&album.sample_file);
                                            if let Some(ref tex) = tex_opt {
                                                egui::Image::from_texture((tex.id(), tex.size_vec2()))
                                                    .rounding(Rounding::same(10.0))
                                                    .paint_at(ui, art_rect);
                                                let stroke_color = if is_hovered {
                                                    c.accent
                                                } else {
                                                    Color32::from_rgba_unmultiplied(255, 255, 255, 20)
                                                };
                                                ui.painter().rect_stroke(
                                                    art_rect,
                                                    Rounding::same(10.0),
                                                    Stroke::new(1.0_f32, stroke_color),
                                                );
                                            } else {
                                                paint_vinyl_art_placeholder(ui, art_rect);
                                            }

                                            let play_c = art_rect.center();
                                            let play_circle_rect = Rect::from_center_size(play_c, Vec2::splat(44.0));
                                            let play_circle_hovered = ui.rect_contains_pointer(play_circle_rect);

                                            // Hover overlay with theme accent play circle
                                            if is_hovered {
                                                ui.painter().rect_filled(
                                                    art_rect,
                                                    Rounding::same(8.0),
                                                    Color32::from_rgba_unmultiplied(0, 0, 0, 70),
                                                );
                                                let circle_bg = if play_circle_hovered { c.accent_hover } else { c.accent };
                                                ui.painter().circle_filled(play_c, 20.0, circle_bg);
                                                // White play triangle
                                                let tc = play_c + Vec2::new(1.5, 0.0);
                                                let p1 = tc + Vec2::new(-5.0, -6.5);
                                                let p2 = tc + Vec2::new(-5.0, 6.5);
                                                let p3 = tc + Vec2::new(6.5, 0.0);
                                                ui.painter().add(egui::Shape::convex_polygon(vec![p1, p2, p3], Color32::WHITE, Stroke::NONE));
                                            }

                                            // Text beneath artwork
                                            let title_pos = Pos2::new(card_rect.left() + 2.0, art_rect.bottom() + 8.0);
                                            ui.painter().text(
                                                title_pos,
                                                egui::Align2::LEFT_TOP,
                                                truncate_str(&album.name, 22),
                                                egui::FontId::proportional(13.0),
                                                Color32::from_rgb(244, 244, 245),
                                            );

                                            let artist_pos = Pos2::new(card_rect.left() + 2.0, title_pos.y + 17.0);
                                            ui.painter().text(
                                                artist_pos,
                                                egui::Align2::LEFT_TOP,
                                                truncate_str(&album.artist, 24),
                                                egui::FontId::proportional(11.5),
                                                Color32::from_rgb(161, 161, 170),
                                            );

                                            let year_str = if !album.year.is_empty() {
                                                format!("{} • {} tracks", album.year, album.track_count)
                                            } else {
                                                format!("{} tracks", album.track_count)
                                            };
                                            let meta_pos = Pos2::new(card_rect.left() + 2.0, artist_pos.y + 15.0);
                                            ui.painter().text(
                                                meta_pos,
                                                egui::Align2::LEFT_TOP,
                                                truncate_str(&year_str, 24),
                                                egui::FontId::proportional(10.5),
                                                Color32::from_rgb(113, 113, 122),
                                            );

                                            if card_resp.clicked() {
                                                if is_hovered && play_circle_hovered {
                                                    self.mpd.send(MpdCommand::PlayAlbum(album.name.clone()));
                                                } else {
                                                    album_to_open = Some(album.clone());
                                                }
                                            }
                                        }
                                    }
                                });
                                ui.add_space(gap);
                            }
                        }
                    });
                }
            });

        if let Some(album) = album_to_open {
            self.selected_album_view = Some(album.clone());
            self.selected_standalone_album = Some(album.name.clone());
            self.standalone_album_tracks.clear();
            self.mpd.send(MpdCommand::ListAlbumTracks(album.name));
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
        let c = self.colors();
        let total_h = ui.available_height();
        let margin = if ui.available_width() < 600.0 { 12.0 } else { 18.0 };
        egui::Frame::none()
            .fill(c.bg_card)
            .rounding(Rounding::same(10.0))
            .stroke(Stroke::new(1.0_f32, c.border))
            .inner_margin(egui::Margin::same(margin))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height((total_h - margin * 2.0).max(120.0));

                // Header
                ui.horizontal(|ui| {
                    header_icon_badge(ui, ActiveTab::Playlists, &c);

                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Stored Playlists").strong().size(16.0).color(c.text_primary));
                        let subtitle = format!("{} saved playlist{}", self.server_playlists.len(), if self.server_playlists.len() == 1 { "" } else { "s" });
                        ui.label(RichText::new(subtitle).monospace().size(11.0).color(c.text_muted));
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if themed_pill_button(ui, "Refresh", Vec2::new(66.0, 26.0), "Refresh playlists from server", &c).clicked() {
                            self.mpd.send(MpdCommand::ListPlaylists);
                        }
                    });
                });

                ui.add_space(14.0);

                // Save Queue Section: Recessed surface with 1px border
                let mut save_playlist = false;
                egui::Frame::none()
                    .fill(c.bg_recessed)
                    .rounding(Rounding::same(8.0))
                    .stroke(Stroke::new(1.0_f32, c.border))
                    .inner_margin(egui::Margin::symmetric(12.0, 4.0))
                    .show(ui, |ui| {
                        ui.set_height(36.0);
                        ui.horizontal_centered(|ui| {
                            ui.label(RichText::new("Save Queue:").monospace().size(11.5).color(c.text_secondary));
                            let avail = (ui.available_width() - 80.0).max(120.0);
                            let text_edit = egui::TextEdit::singleline(&mut self.new_playlist_name)
                                .desired_width(avail)
                                .hint_text("Enter new playlist name...")
                                .text_color(c.text_primary)
                                .frame(false);
                            let resp = ui.add(text_edit);
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                save_playlist = true;
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if accent_pill_button(ui, "Save", Vec2::new(60.0, 24.0), "Save current queue", &c).clicked() {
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
                                ui.label(RichText::new("No stored playlists found on server").size(13.0).color(c.text_secondary));
                                ui.add_space(4.0);
                                ui.label(RichText::new("Save your current queue using the input above to create one.").size(11.0).color(c.text_muted));
                            });
                        } else {
                            let mut pl_to_delete: Option<String> = None;
                            let mut pl_to_play: Option<String> = None;
                            let mut pl_to_append: Option<String> = None;

                            for pl in &self.server_playlists {
                                let row_h = 36.0;
                                let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), egui::Sense::hover());
                                let is_hovered = row_resp.hovered();

                                let bg = if is_hovered { c.bg_elevated } else { c.bg_recessed };
                                ui.painter().rect_filled(row_rect, Rounding::same(6.0), bg);
                                ui.painter().rect_stroke(row_rect, Rounding::same(6.0), Stroke::new(1.0_f32, c.border));

                                let content_rect = row_rect.shrink(6.0);
                                #[allow(deprecated)]
                                ui.allocate_ui_at_rect(content_rect, |row_ui| {
                                    row_ui.horizontal(|row_ui| {
                                        let (icon_rect, _) = row_ui.allocate_exact_size(Vec2::new(18.0, 18.0), egui::Sense::hover());
                                        paint_sidebar_icon(row_ui.painter(), icon_rect.center(), ActiveTab::Playlists, c.accent);

                                        row_ui.add_space(6.0);
                                        row_ui.label(RichText::new(pl).size(13.0).strong().color(c.text_primary));

                                        row_ui.with_layout(Layout::right_to_left(Align::Center), |row_ui| {
                                            if themed_pill_button(row_ui, "Delete", Vec2::new(54.0, 24.0), "Delete playlist", &c).clicked() {
                                                pl_to_delete = Some(pl.clone());
                                            }
                                            if themed_pill_button(row_ui, "+ Append", Vec2::new(66.0, 24.0), "Append tracks to queue", &c).clicked() {
                                                pl_to_append = Some(pl.clone());
                                            }
                                            if accent_pill_button(row_ui, "▶ Play", Vec2::new(72.0, 24.0), "Replace queue & play playlist", &c).clicked() {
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
        let c = self.colors();
        let total_h = ui.available_height();
        let margin = if ui.available_width() < 600.0 { 12.0 } else { 18.0 };
        egui::Frame::none()
            .fill(c.bg_card)
            .rounding(Rounding::same(10.0))
            .stroke(Stroke::new(1.0_f32, c.border))
            .inner_margin(egui::Margin::same(margin))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height((total_h - margin * 2.0).max(120.0));

                ui.horizontal(|ui| {
                    header_icon_badge(ui, ActiveTab::Folders, &c);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("File System Browser").strong().size(16.0).color(c.text_primary));
                        let path_sub = if self.current_path.is_empty() { "/ (root)".to_string() } else { format!("/{}", self.current_path) };
                        ui.label(RichText::new(path_sub).monospace().size(11.0).color(c.text_muted));
                    });
                    ui.add_space(10.0);

                    if self.dir_loading {
                        ui.spinner();
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if themed_pill_button(ui, "Refresh", Vec2::new(64.0, 26.0), "Refresh folder", &c).clicked() {
                            self.mpd.send(MpdCommand::ListDirectory(self.current_path.clone()));
                            self.dir_loading = true;
                        }
                        ui.add_space(8.0);
                        if accent_pill_button(ui, "▶ Play Folder", Vec2::new(98.0, 26.0), "Clear queue and play this folder", &c).clicked() {
                            self.mpd.send(MpdCommand::ClearQueue);
                            self.mpd.send(MpdCommand::Add(self.current_path.clone()));
                            self.mpd.send(MpdCommand::Play);
                        }
                        ui.add_space(8.0);
                        if !self.current_path.is_empty() && themed_pill_button(ui, "+ Add Folder", Vec2::new(92.0, 26.0), "Add entire directory to playback queue", &c).clicked() {
                            self.mpd.send(MpdCommand::Add(self.current_path.clone()));
                        }
                    });
                });

                ui.add_space(10.0);

                // Breadcrumbs Navigation Bar
                egui::Frame::none()
                    .fill(c.bg_recessed)
                    .rounding(Rounding::same(6.0))
                    .stroke(Stroke::new(1.0_f32, c.border))
                    .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if themed_pill_button(ui, "root", Vec2::new(40.0, 22.0), "Return to root", &c).clicked() {
                                self.navigate_to_path(String::new());
                            }

                            let mut accumulated = String::new();
                            let breadcrumbs = self.path_breadcrumbs.clone();
                            for crumb in breadcrumbs {
                                ui.label(RichText::new("/").monospace().color(c.text_muted));
                                if !accumulated.is_empty() {
                                    accumulated.push('/');
                                }
                                accumulated.push_str(&crumb);
                                let target_path = accumulated.clone();

                                let crumb_w = (crumb.len() as f32 * 7.2 + 16.0).max(36.0);
                                if themed_pill_button(ui, &crumb, Vec2::new(crumb_w, 22.0), "Navigate to folder", &c).clicked() {
                                    self.navigate_to_path(target_path);
                                }
                            }
                        });
                    });

                ui.add_space(10.0);

                egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;

                    if self.dir_entries.is_empty() && !self.dir_loading {
                        ui.vertical_centered(|ui| {
                            ui.add_space(40.0);
                            ui.label(RichText::new("Folder is empty").color(c.text_muted));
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
                            Vec2::new(ui.available_width(), 34.0),
                            egui::Sense::click(),
                        );
                        if row_resp.hovered() {
                            ui.painter().rect_filled(row_rect, Rounding::same(6.0), c.bg_elevated);
                        }
                        paint_sidebar_icon(ui.painter(), Pos2::new(row_rect.left() + 18.0, row_rect.center().y), ActiveTab::Folders, c.text_muted);
                        ui.painter().text(
                            Pos2::new(row_rect.left() + 38.0, row_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            ".. (Parent Directory)",
                            egui::FontId::monospace(12.0),
                            c.text_secondary,
                        );
                        if row_resp.clicked() {
                            navigate_to = Some(parent_path);
                        }
                    }

                    // Shared folder artwork fallback: check dir cache, sibling files, or currently playing song
                    let mut dir_fallback_art = self.dir_art_cache.get(&self.current_path).cloned();
                    if dir_fallback_art.is_none() {
                        for entry in &self.dir_entries {
                            if let MpdDirectoryEntry::File(s) = entry {
                                if let Some(tex) = self.art_textures.get(&s.file) {
                                    dir_fallback_art = Some(tex.clone());
                                    if !self.current_path.is_empty() {
                                        self.dir_art_cache.insert(self.current_path.clone(), tex.clone());
                                    }
                                    break;
                                }
                            }
                        }
                    }
                    if dir_fallback_art.is_none() {
                        if let Some(ref cur) = self.current_song {
                            if !self.current_path.is_empty() && cur.file.starts_with(&self.current_path) {
                                if let Some(ref tex) = self.current_art_texture {
                                    dir_fallback_art = Some(tex.clone());
                                    self.dir_art_cache.insert(self.current_path.clone(), tex.clone());
                                }
                            }
                        }
                    }

                    // If still no artwork known for this folder, fetch once using the first file
                    if dir_fallback_art.is_none() {
                        if let Some(first_file) = self.dir_entries.iter().find_map(|e| {
                            if let MpdDirectoryEntry::File(s) = e { Some(&s.file) } else { None }
                        }) {
                            if !self.failed_art.contains(first_file) && !self.in_flight_art.contains(first_file) {
                                self.in_flight_art.insert(first_file.clone());
                                self.mpd.send(MpdCommand::FetchAlbumArt(first_file.clone()));
                            }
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
                                    Pos2::new(row_rect.right() - 36.0, row_rect.center().y),
                                    Vec2::new(52.0, 24.0),
                                );
                                let add_hovered = ui.rect_contains_pointer(add_rect);

                                let row_bg = if row_resp.hovered() && !add_hovered {
                                    c.bg_elevated
                                } else {
                                    c.bg_recessed
                                };
                                ui.painter().rect_filled(row_rect, Rounding::same(6.0), row_bg);
                                ui.painter().rect_stroke(row_rect, Rounding::same(6.0), Stroke::new(1.0_f32, c.border));

                                paint_sidebar_icon(ui.painter(), Pos2::new(row_rect.left() + 18.0, row_rect.center().y), ActiveTab::Folders, c.accent);
                                ui.painter().text(
                                    Pos2::new(row_rect.left() + 38.0, row_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    folder_name,
                                    egui::FontId::proportional(13.0),
                                    c.text_primary,
                                );

                                let add_bg = if add_hovered { c.accent } else { c.bg_card };
                                let add_fg = if add_hovered { Color32::BLACK } else { c.text_secondary };
                                ui.painter().rect_filled(add_rect, Rounding::same(5.0), add_bg);
                                ui.painter().rect_stroke(add_rect, Rounding::same(5.0), Stroke::new(1.0_f32, if add_hovered { c.accent } else { c.border }));
                                ui.painter().text(
                                    add_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "+ Add",
                                    egui::FontId::proportional(11.0),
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
                                    Pos2::new(row_rect.right() - 36.0, row_rect.center().y),
                                    Vec2::new(52.0, 24.0),
                                );
                                let add_hovered = ui.rect_contains_pointer(add_rect);

                                let row_bg = if row_resp.hovered() && !add_hovered {
                                    c.bg_elevated
                                } else {
                                    c.bg_recessed
                                };
                                ui.painter().rect_filled(row_rect, Rounding::same(6.0), row_bg);
                                ui.painter().rect_stroke(row_rect, Rounding::same(6.0), Stroke::new(1.0_f32, c.border));

                                let art_tex = self.art_textures.get(&song.file).cloned()
                                    .or_else(|| dir_fallback_art.clone());

                                let thumb_rect = Rect::from_center_size(
                                    Pos2::new(row_rect.left() + 20.0, row_rect.center().y),
                                    Vec2::splat(24.0),
                                );

                                if let Some(ref tex) = art_tex {
                                    ui.painter().image(
                                        tex.id(),
                                        thumb_rect,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                    ui.painter().rect_stroke(
                                        thumb_rect,
                                        Rounding::same(4.0),
                                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 25)),
                                    );
                                } else {
                                    paint_vinyl_art_placeholder(ui, thumb_rect);
                                }

                                let text_label = if !song.artist.is_empty() {
                                    format!("{} — {}", song.display_title(), song.display_artist())
                                } else {
                                    song.display_title().to_string()
                                };
                                let label_clip = Rect::from_min_max(
                                    Pos2::new(row_rect.left() + 38.0, row_rect.top()),
                                    Pos2::new(row_rect.right() - 122.0, row_rect.bottom()),
                                );
                                ui.painter().with_clip_rect(label_clip).text(
                                    Pos2::new(row_rect.left() + 38.0, row_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    text_label,
                                    egui::FontId::proportional(12.5),
                                    c.text_primary,
                                );

                                if song.duration > 0.0 {
                                    ui.painter().text(
                                        Pos2::new(row_rect.right() - 72.0, row_rect.center().y),
                                        egui::Align2::RIGHT_CENTER,
                                        song.format_duration(),
                                        egui::FontId::monospace(10.5),
                                        c.text_muted,
                                    );
                                }

                                let add_bg = if add_hovered { c.accent } else { c.bg_card };
                                let add_fg = if add_hovered { Color32::BLACK } else { c.text_secondary };
                                ui.painter().rect_filled(add_rect, Rounding::same(5.0), add_bg);
                                ui.painter().rect_stroke(add_rect, Rounding::same(5.0), Stroke::new(1.0_f32, if add_hovered { c.accent } else { c.border }));
                                ui.painter().text(
                                    add_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "+ Add",
                                    egui::FontId::proportional(11.0),
                                    add_fg,
                                );

                                if row_resp.clicked() {
                                    path_to_add = Some(song.file.clone());
                                }
                            }
                            MpdDirectoryEntry::Playlist(pl) => {
                                let (row_rect, row_resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 36.0),
                                    egui::Sense::click(),
                                );

                                let load_rect = Rect::from_center_size(
                                    Pos2::new(row_rect.right() - 36.0, row_rect.center().y),
                                    Vec2::new(52.0, 24.0),
                                );
                                let load_hovered = ui.rect_contains_pointer(load_rect);

                                let row_bg = if row_resp.hovered() && !load_hovered {
                                    c.bg_elevated
                                } else {
                                    c.bg_recessed
                                };
                                ui.painter().rect_filled(row_rect, Rounding::same(6.0), row_bg);
                                ui.painter().rect_stroke(row_rect, Rounding::same(6.0), Stroke::new(1.0_f32, c.border));

                                paint_sidebar_icon(ui.painter(), Pos2::new(row_rect.left() + 18.0, row_rect.center().y), ActiveTab::Playlists, c.accent);
                                ui.painter().text(
                                    Pos2::new(row_rect.left() + 38.0, row_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    pl,
                                    egui::FontId::proportional(12.5),
                                    c.text_primary,
                                );

                                let load_bg = if load_hovered { c.accent } else { c.bg_card };
                                let load_fg = if load_hovered { Color32::BLACK } else { c.text_secondary };
                                ui.painter().rect_filled(load_rect, Rounding::same(5.0), load_bg);
                                ui.painter().rect_stroke(load_rect, Rounding::same(5.0), Stroke::new(1.0_f32, if load_hovered { c.accent } else { c.border }));
                                ui.painter().text(
                                    load_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "Load",
                                    egui::FontId::proportional(11.0),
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
        let c = self.colors();
        let total_h = ui.available_height();
        let margin = if ui.available_width() < 600.0 { 12.0 } else { 18.0 };
        egui::Frame::none()
            .fill(c.bg_card)
            .rounding(Rounding::same(10.0))
            .stroke(Stroke::new(1.0_f32, c.border))
            .inner_margin(egui::Margin::same(margin))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height((total_h - margin * 2.0).max(120.0));

                // Header
                ui.horizontal(|ui| {
                    header_icon_badge(ui, ActiveTab::Search, &c);

                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Search Music Database").strong().size(16.0).color(c.text_primary));
                        let subtitle = if self.search_results.is_empty() {
                            "Query tracks, artists, albums, and tags".to_string()
                        } else {
                            format!("Found {} result{}", self.search_results.len(), if self.search_results.len() == 1 { "" } else { "s" })
                        };
                        ui.label(RichText::new(subtitle).monospace().size(11.0).color(c.text_muted));
                    });
                });

                ui.add_space(14.0);

                // Recessed Search Input Bar
                let mut do_search = false;
                egui::Frame::none()
                    .fill(c.bg_recessed)
                    .rounding(Rounding::same(8.0))
                    .stroke(Stroke::new(1.0_f32, c.border))
                    .inner_margin(egui::Margin::symmetric(12.0, 7.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                            paint_icon_search(ui.painter(), ic_r.center(), c.text_muted);
                            ui.add_space(2.0);
                            let avail = (ui.available_width() - 80.0).max(120.0);
                            let text_edit = egui::TextEdit::singleline(&mut self.search_query)
                                .desired_width(avail)
                                .hint_text("Search title, artist, album, genre...")
                                .text_color(c.text_primary)
                                .frame(false);
                            let resp = ui.add(text_edit);
                            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                do_search = true;
                            }

                            if self.search_loading {
                                ui.spinner();
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if accent_pill_button(ui, "Search", Vec2::new(66.0, 24.0), "Execute database search", &c).clicked() {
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
                                ui.label(RichText::new("Enter a search term above and press Enter").size(13.0).color(c.text_secondary));
                                ui.add_space(4.0);
                                ui.label(RichText::new("Query MPD tags for artists, track names, albums, and release years.").size(11.0).color(c.text_muted));
                            });
                            return;
                        }

                        let mut song_to_add: Option<String> = None;
                        let search_results = self.search_results.clone();

                        for song in &search_results {
                            let row_h = 44.0;
                            let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), egui::Sense::hover());
                            let is_hovered = row_resp.hovered();

                            let bg = if is_hovered { c.bg_elevated } else { c.bg_recessed };
                            ui.painter().rect_filled(row_rect, Rounding::same(6.0), bg);
                            ui.painter().rect_stroke(row_rect, Rounding::same(6.0), Stroke::new(1.0_f32, c.border));

                            let content_rect = row_rect.shrink(6.0);
                            #[allow(deprecated)]
                            ui.allocate_ui_at_rect(content_rect, |row_ui| {
                                row_ui.horizontal(|row_ui| {
                                    let (art_rect, _) = row_ui.allocate_exact_size(Vec2::new(30.0, 30.0), egui::Sense::hover());
                                    let tex_opt = self.get_or_fetch_art(&song.file);
                                    if let Some(ref tex) = tex_opt {
                                        egui::Image::from_texture((tex.id(), tex.size_vec2()))
                                            .rounding(Rounding::same(5.0))
                                            .paint_at(row_ui, art_rect);
                                        row_ui.painter().rect_stroke(
                                            art_rect,
                                            Rounding::same(5.0),
                                            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 25)),
                                        );
                                    } else {
                                        paint_vinyl_art_placeholder(row_ui, art_rect);
                                    }

                                    row_ui.add_space(8.0);
                                    row_ui.vertical(|row_ui| {
                                        row_ui.label(RichText::new(song.display_title()).size(13.0).strong().color(c.text_primary));
                                        let meta = format!("{} • {} ({})", song.display_artist(), song.display_album(), song.date);
                                        row_ui.label(RichText::new(meta).size(11.0).color(c.text_muted));
                                    });

                                    row_ui.with_layout(Layout::right_to_left(Align::Center), |row_ui| {
                                        if themed_pill_button(row_ui, "+ Add", Vec2::new(54.0, 24.0), "Add track to queue", &c).clicked() {
                                            song_to_add = Some(song.file.clone());
                                        }

                                        if song.duration > 0.0 {
                                            row_ui.add_space(8.0);
                                            row_ui.label(RichText::new(song.format_duration()).size(11.0).monospace().color(c.text_muted));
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
        let c = self.colors();
        let total_h = ui.available_height();
        let margin = if ui.available_width() < 600.0 { 12.0 } else { 18.0 };
        egui::Frame::none()
            .fill(c.bg_card)
            .rounding(Rounding::same(10.0))
            .stroke(Stroke::new(1.0_f32, c.border))
            .inner_margin(egui::Margin::same(margin))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height((total_h - margin * 2.0).max(120.0));

                // Header
                ui.horizontal(|ui| {
                    header_icon_badge(ui, ActiveTab::Outputs, &c);

                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Audio Sinks & DSP").strong().size(16.0).color(c.text_primary));
                        ui.label(RichText::new("Hardware outputs, transitions & ReplayGain").size(11.0).color(c.text_muted));
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if themed_pill_button(ui, "Refresh Outputs", Vec2::new(112.0, 26.0), "Query MPD audio output devices", &c).clicked() {
                            self.mpd.send(MpdCommand::FetchOutputs);
                        }
                    });
                });

                ui.add_space(16.0);

                // DSP & Transitions Recessed Card
                ui.label(RichText::new("DSP & TRANSITIONS").monospace().size(10.5).strong().color(c.text_muted));
                ui.add_space(6.0);

                egui::Frame::none()
                    .fill(c.bg_recessed)
                    .rounding(Rounding::same(8.0))
                    .stroke(Stroke::new(1.0_f32, c.border))
                    .inner_margin(egui::Margin::symmetric(14.0, 12.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Crossfade:").size(12.0).color(c.text_secondary));
                            let mut xfade = self.status.crossfade;
                            let xf_slider = egui::Slider::new(&mut xfade, 0..=15).suffix("s");
                            if ui.add(xf_slider).changed() {
                                self.mpd.send(MpdCommand::SetCrossfade(xfade));
                            }

                            ui.add_space(24.0);

                            ui.label(RichText::new("ReplayGain:").size(12.0).color(c.text_secondary));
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

                ui.add_space(14.0);

                // Real-Time FFT Visualizer Card (Option 1: Loopback, Option 2: MPD Stream)
                ui.horizontal(|ui| {
                    ui.label(RichText::new("FREQUENCY-ACCURATE FFT VISUALIZER").monospace().size(10.5).strong().color(c.text_muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let status_badge = if self.vis_snap.is_live {
                            if self.vis_snap.peak_freq_hz > 0.0 {
                                format!("LIVE • {} • Peak {:.0} Hz", self.vis_snap.active_backend, self.vis_snap.peak_freq_hz)
                            } else {
                                format!("LIVE • {}", self.vis_snap.active_backend)
                            }
                        } else {
                            self.vis_snap.status_msg.clone()
                        };
                        themed_badge(ui, &status_badge, self.vis_snap.is_live, &c);
                    });
                });
                ui.add_space(6.0);

                egui::Frame::none()
                    .fill(c.bg_recessed)
                    .rounding(Rounding::same(8.0))
                    .stroke(Stroke::new(1.0_f32, c.border))
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                            ui.label(RichText::new("Source:").size(12.0).color(c.text_secondary));
                            for src in [
                                crate::visualizer::VisualizerSource::Auto,
                                crate::visualizer::VisualizerSource::MpdStream,
                                crate::visualizer::VisualizerSource::SystemLoopback,
                                crate::visualizer::VisualizerSource::Procedural,
                            ] {
                                let active = self.vis_source == src;
                                let btn_w = match src {
                                    crate::visualizer::VisualizerSource::Auto => 54.0,
                                    crate::visualizer::VisualizerSource::MpdStream => 92.0,
                                    crate::visualizer::VisualizerSource::SystemLoopback => 78.0,
                                    crate::visualizer::VisualizerSource::Procedural => 82.0,
                                };
                                let clicked = if active {
                                    accent_pill_button(ui, src.short_label(), Vec2::new(btn_w, 24.0), src.label(), &c).clicked()
                                } else {
                                    themed_pill_button(ui, src.short_label(), Vec2::new(btn_w, 24.0), src.label(), &c).clicked()
                                };
                                if clicked && !active {
                                    self.vis_source = src;
                                    self.vis_engine.configure(src, &self.vis_stream_url);
                                    self.save_window_state();
                                }
                            }
                        });

                        ui.add_space(8.0);

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(RichText::new("MPD Stream:").size(12.0).color(c.text_secondary));

                            let default_http = format!("http://{}:8000", self.host.trim());
                            let hint_txt = format!("e.g. {} or tcp://{}:8001", default_http, self.host.trim());
                            let btn_reserve = 178.0;
                            let input_w = (ui.available_width() - btn_reserve).max(120.0);

                            let mut apply_stream = false;
                            egui::Frame::none()
                                .fill(c.bg_card)
                                .rounding(Rounding::same(6.0))
                                .stroke(Stroke::new(1.0_f32, c.border))
                                .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                                .show(ui, |ui| {
                                    let edit = ui.add(
                                        egui::TextEdit::singleline(&mut self.vis_stream_draft)
                                            .desired_width(input_w)
                                            .hint_text(hint_txt)
                                            .font(egui::FontId::monospace(11.0))
                                            .text_color(c.text_primary)
                                            .frame(false),
                                    );
                                    if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                        apply_stream = true;
                                    }
                                });

                            if accent_pill_button(ui, "Apply", Vec2::new(56.0, 24.0), "Connect FFT analyzer to MPD audio stream", &c).clicked() {
                                apply_stream = true;
                            }
                            if themed_pill_button(ui, "Use :8000", Vec2::new(72.0, 24.0), "Fill MPD httpd stream URL from connected host", &c).clicked() {
                                self.vis_stream_draft = default_http;
                                apply_stream = true;
                            }

                            if apply_stream {
                                self.vis_stream_url = self.vis_stream_draft.trim().to_string();
                                if !self.vis_stream_url.is_empty()
                                    && self.vis_source == crate::visualizer::VisualizerSource::Procedural
                                {
                                    self.vis_source = crate::visualizer::VisualizerSource::MpdStream;
                                }
                                self.vis_engine.configure(self.vis_source, &self.vis_stream_url);
                                self.save_window_state();
                            }
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(RichText::new("Stream Sync Buffer:").size(12.0).color(c.text_secondary));
                            let slider = egui::Slider::new(&mut self.vis_sync_ms, 80..=2000).suffix(" ms");
                            if ui.add(slider).changed() {
                                self.vis_engine.set_sync_delay_ms(self.vis_sync_ms);
                                self.save_window_state();
                            }
                            if themed_pill_button(ui, "Reset 550ms", Vec2::new(82.0, 22.0), "Reset MPD httpd sync buffer to default 550ms", &c).clicked() {
                                self.vis_sync_ms = 550;
                                self.vis_engine.set_sync_delay_ms(self.vis_sync_ms);
                                self.vis_engine.flush_stream();
                                self.save_window_state();
                            }
                        });

                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Server mpd.conf hint (Option 2): add audio_output { type \"httpd\"; name \"FFT Stream\"; encoder \"wave\"; port \"8000\"; format \"44100:16:2\"; always_on \"yes\"; } or FIFO/socat TCP.")
                                .monospace()
                                .size(10.0)
                                .color(c.text_muted),
                        );
                    });

                ui.add_space(14.0);

                // Audio Output Sinks
                ui.label(RichText::new("OUTPUT DEVICES").monospace().size(10.5).strong().color(c.text_muted));
                ui.add_space(6.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        if self.outputs.is_empty() {
                            ui.add_space(20.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new("No audio output devices detected").size(13.0).color(c.text_muted));
                            });
                        } else {
                            for output in &self.outputs {
                                let row_h = 38.0;
                                let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), egui::Sense::hover());
                                let is_hovered = row_resp.hovered();

                                let bg = if is_hovered { c.bg_elevated } else { c.bg_recessed };
                                ui.painter().rect_filled(row_rect, Rounding::same(6.0), bg);
                                ui.painter().rect_stroke(row_rect, Rounding::same(6.0), Stroke::new(1.0_f32, c.border));

                                let content_rect = row_rect.shrink(6.0);
                                #[allow(deprecated)]
                                ui.allocate_ui_at_rect(content_rect, |row_ui| {
                                    row_ui.horizontal(|row_ui| {
                                        let (dot_rect, _) = row_ui.allocate_exact_size(Vec2::new(10.0, 10.0), egui::Sense::hover());
                                        let dot_col = if output.enabled { c.accent } else { c.text_muted };
                                        row_ui.painter().circle_filled(dot_rect.center(), 4.0, dot_col);

                                        row_ui.add_space(8.0);
                                        row_ui.label(
                                            RichText::new(&output.name)
                                                .strong()
                                                .size(13.0)
                                                .color(if output.enabled { c.text_primary } else { c.text_secondary }),
                                        );
                                        let plugin_str = format!("({})", output.plugin);
                                        row_ui.label(RichText::new(plugin_str).monospace().size(11.0).color(c.text_muted));

                                        row_ui.with_layout(Layout::right_to_left(Align::Center), |row_ui| {
                                            let btn_text = if output.enabled { "Active" } else { "Disabled" };
                                            let (btn_rect, btn_resp) = row_ui.allocate_exact_size(Vec2::new(74.0, 24.0), egui::Sense::click());
                                            let btn_bg = if output.enabled {
                                                if btn_resp.hovered() { c.accent } else { c.accent_subtle }
                                            } else {
                                                if btn_resp.hovered() { c.bg_card } else { Color32::from_rgba_unmultiplied(255, 255, 255, 6) }
                                            };
                                            row_ui.painter().rect_filled(btn_rect, Rounding::same(6.0), btn_bg);
                                            row_ui.painter().rect_stroke(btn_rect, Rounding::same(6.0), Stroke::new(1.0_f32, if output.enabled { c.accent } else { c.border }));
                                            let btn_fg = if output.enabled {
                                                if btn_resp.hovered() { Color32::BLACK } else { c.accent_hover }
                                            } else {
                                                c.text_muted
                                            };
                                            row_ui.painter().text(btn_rect.center(), egui::Align2::CENTER_CENTER, btn_text, egui::FontId::monospace(10.5), btn_fg);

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

fn setting_toggle_row(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    value: &mut bool,
    c: &crate::theme::ThemeColors,
) -> bool {
    let mut changed = false;
    let row_height = 42.0;
    let avail_w = ui.available_width();
    let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(avail_w, row_height), egui::Sense::click());

    let is_hovered = row_resp.hovered();
    if is_hovered {
        ui.painter().rect_filled(
            row_rect,
            Rounding::same(6.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, 7),
        );
    }

    // Left: Title and Subtitle text
    let text_x = row_rect.min.x + 8.0;
    let title_y = row_rect.min.y + 4.0;
    let sub_y = row_rect.min.y + 22.0;

    ui.painter().text(
        Pos2::new(text_x, title_y),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(13.0),
        c.text_primary,
    );
    ui.painter().text(
        Pos2::new(text_x, sub_y),
        egui::Align2::LEFT_TOP,
        subtitle,
        egui::FontId::proportional(10.5),
        c.text_secondary,
    );

    // Right: Sleek iOS / macOS style pill toggle switch
    let switch_w = 42.0;
    let switch_h = 22.0;
    let switch_x = row_rect.max.x - switch_w - 8.0;
    let switch_y = row_rect.min.y + (row_height - switch_h) * 0.5;
    let switch_rect = Rect::from_min_size(Pos2::new(switch_x, switch_y), Vec2::new(switch_w, switch_h));

    let track_color = if *value {
        c.accent
    } else {
        Color32::from_rgb(38, 38, 48)
    };
    let border_color = if *value {
        c.accent
    } else {
        Color32::from_rgb(58, 58, 70)
    };

    ui.painter().rect_filled(switch_rect, Rounding::same(11.0), track_color);
    ui.painter().rect_stroke(
        switch_rect,
        Rounding::same(11.0),
        Stroke::new(1.0_f32, border_color),
    );

    // Thumb circle
    let thumb_radius = 8.5;
    let thumb_center_x = if *value {
        switch_rect.max.x - 11.0
    } else {
        switch_rect.min.x + 11.0
    };
    let thumb_center_y = switch_rect.center().y;
    let thumb_color = if *value {
        Color32::WHITE
    } else {
        Color32::from_rgb(180, 180, 195)
    };

    // Thumb drop shadow
    ui.painter().circle_filled(
        Pos2::new(thumb_center_x, thumb_center_y + 1.0),
        thumb_radius,
        Color32::from_rgba_unmultiplied(0, 0, 0, 70),
    );
    ui.painter().circle_filled(
        Pos2::new(thumb_center_x, thumb_center_y),
        thumb_radius,
        thumb_color,
    );

    if row_resp.clicked() {
        *value = !*value;
        changed = true;
    }

    changed
}

    fn render_stats_console(&mut self, ui: &mut egui::Ui) {
        let avail_w = ui.available_width();
        let avail_h = ui.available_height();
        let gap = 16.0;
        let col_w = ((avail_w - gap) / 2.0).max(280.0);
        let c = self.colors();

        ui.spacing_mut().item_spacing.x = gap;

        ui.horizontal(|ui| {
            // LEFT COLUMN: Application & Docking Settings + Server Statistics
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, avail_h),
                Layout::top_down(Align::Min),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("settings_left_col_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let inner_w = col_w - 16.0;
                            ui.set_width(inner_w);

                            // 1. Application & Docking Settings Card
                            egui::Frame::none()
                                .fill(c.bg_card)
                                .rounding(Rounding::same(10.0))
                                .stroke(Stroke::new(1.0_f32, c.border))
                                .inner_margin(egui::Margin::same(16.0))
                                .show(ui, |ui| {
                                    let card_w = inner_w - 32.0;
                                    ui.set_width(card_w);

                                    // Header
                                    ui.horizontal(|ui| {
                                        header_icon_badge(ui, ActiveTab::StatsConsole, &c);

                                        ui.add_space(8.0);
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new("Application & Appearance").strong().size(15.0).color(c.text_primary));
                                            ui.label(RichText::new("Themes, docking behavior & shortcuts").size(11.0).color(c.text_muted));
                                        });
                                    });

                                    ui.add_space(12.0);

                                    // Theme Swatches Grid
                                    ui.label(RichText::new("THEME PRESET").monospace().size(10.0).strong().color(c.text_muted));
                                    ui.add_space(6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                        for theme in crate::theme::AppTheme::all() {
                                            let tc = theme.colors();
                                            let is_cur = self.theme == *theme;
                                            let w = (theme.name().len() as f32 * 6.4 + 26.0).max(70.0);
                                            let (t_rect, t_resp) = ui.allocate_exact_size(Vec2::new(w, 24.0), egui::Sense::click());
                                            let bg = if is_cur { c.accent_subtle } else if t_resp.hovered() { c.bg_elevated } else { c.bg_recessed };
                                            let border = if is_cur { c.accent } else if t_resp.hovered() { c.card_stroke } else { c.border };
                                            ui.painter().rect_filled(t_rect, Rounding::same(5.0), bg);
                                            ui.painter().rect_stroke(t_rect, Rounding::same(5.0), Stroke::new(1.0_f32, border));
                                            ui.painter().circle_filled(Pos2::new(t_rect.left() + 10.0, t_rect.center().y), 3.8, tc.accent);
                                            ui.painter().text(
                                                Pos2::new(t_rect.left() + 19.0, t_rect.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                theme.name(),
                                                egui::FontId::proportional(11.0),
                                                if is_cur { c.text_primary } else { c.text_secondary },
                                            );
                                            if t_resp.clicked() {
                                                self.theme = *theme;
                                                self.sync_egui_visuals(ui.ctx());
                                                self.save_window_state();
                                                ui.ctx().request_repaint();
                                            }
                                        }
                                    });

                                    ui.add_space(12.0);
                                    let sep1 = ui.available_rect_before_wrap();
                                    ui.painter().hline(sep1.x_range(), sep1.top(), Stroke::new(1.0_f32, c.border));
                                    ui.add_space(8.0);

                                    // Toggle: Dock Line Bar on Top of Taskbar (Above Taskbar)
                                    let mut above_taskbar = self.line_bar_dock != LineBarDock::Top;
                                    if Self::setting_toggle_row(
                                        ui,
                                        "Dock on Top of Taskbar",
                                        "Rest floating bar directly above Windows taskbar",
                                        &mut above_taskbar,
                                        &c,
                                    ) {
                                        self.line_bar_dock = if above_taskbar {
                                            LineBarDock::AboveTaskbar
                                        } else {
                                            LineBarDock::Top
                                        };
                                        self.apply_line_bar_dock(ui.ctx());
                                        self.save_window_state();
                                    }

                                    ui.add_space(6.0);
                                    let sep2 = ui.available_rect_before_wrap();
                                    ui.painter().hline(sep2.x_range(), sep2.top(), Stroke::new(1.0_f32, c.border));
                                    ui.add_space(6.0);

                                    // Line Bar Placement Selector (clean non-overlapping labels)
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new("Line Bar Placement").size(12.5).color(c.text_primary));
                                            ui.label(RichText::new("Dock position for floating bar").size(10.5).color(c.text_muted));
                                        });

                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            let is_top = self.line_bar_dock == LineBarDock::Top;
                                            let is_above = !is_top;

                                            let above_clicked = if is_above {
                                                accent_pill_button(ui, "Above Taskbar", Vec2::new(98.0, 24.0), "Dock above Windows taskbar", &c).clicked()
                                            } else {
                                                themed_pill_button(ui, "Above Taskbar", Vec2::new(98.0, 24.0), "Dock above Windows taskbar", &c).clicked()
                                            };
                                            let top_clicked = if is_top {
                                                accent_pill_button(ui, "Top", Vec2::new(46.0, 24.0), "Dock at screen top", &c).clicked()
                                            } else {
                                                themed_pill_button(ui, "Top", Vec2::new(46.0, 24.0), "Dock at screen top", &c).clicked()
                                            };

                                            if above_clicked && !is_above {
                                                self.line_bar_dock = LineBarDock::AboveTaskbar;
                                                self.apply_line_bar_dock(ui.ctx());
                                                self.save_window_state();
                                            }
                                            if top_clicked && !is_top {
                                                self.line_bar_dock = LineBarDock::Top;
                                                self.apply_line_bar_dock(ui.ctx());
                                                self.save_window_state();
                                            }
                                        });
                                    });

                                    ui.add_space(6.0);
                                    let sep3 = ui.available_rect_before_wrap();
                                    ui.painter().hline(sep3.x_range(), sep3.top(), Stroke::new(1.0_f32, c.border));
                                    ui.add_space(6.0);

                                    // Toggle: Always on Top
                                    let mut aot_val = self.always_on_top;
                                    if Self::setting_toggle_row(
                                        ui,
                                        "Always on Top",
                                        "Pin player above other desktop windows",
                                        &mut aot_val,
                                        &c,
                                    ) {
                                        self.always_on_top = aot_val;
                                        let level = if self.always_on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
                                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                                        if let Some(ref tb) = self.taskbar {
                                            crate::taskbar::set_window_topmost(tb.hwnd(), self.always_on_top);
                                        }
                                        self.save_window_state();
                                    }

                                    ui.add_space(6.0);
                                    let sep4 = ui.available_rect_before_wrap();
                                    ui.painter().hline(sep4.x_range(), sep4.top(), Stroke::new(1.0_f32, c.border));
                                    ui.add_space(6.0);

                                    // Mini Player Mode Selector
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new("Mini Player Layout").size(12.5).color(c.text_primary));
                                            ui.label(RichText::new("Default mode for [F12]").size(10.5).color(c.text_muted));
                                        });

                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            let is_line = self.mini_layout == MiniPlayerLayout::LineBar;
                                            let widget_clicked = if !is_line {
                                                accent_pill_button(ui, "Widget", Vec2::new(62.0, 24.0), "Compact 520x136 widget", &c).clicked()
                                            } else {
                                                themed_pill_button(ui, "Widget", Vec2::new(62.0, 24.0), "Compact 520x136 widget", &c).clicked()
                                            };
                                            let line_clicked = if is_line {
                                                accent_pill_button(ui, "Line Bar", Vec2::new(68.0, 24.0), "Ultra-thin resizable bar", &c).clicked()
                                            } else {
                                                themed_pill_button(ui, "Line Bar", Vec2::new(68.0, 24.0), "Ultra-thin resizable bar", &c).clicked()
                                            };
                                            if line_clicked && !is_line {
                                                self.mini_layout = MiniPlayerLayout::LineBar;
                                                if self.mini_mode {
                                                    self.apply_viewport_for_current_mode(ui.ctx());
                                                }
                                                self.save_window_state();
                                            }
                                            if widget_clicked && is_line {
                                                self.mini_layout = MiniPlayerLayout::Widget;
                                                if self.mini_mode {
                                                    self.apply_viewport_for_current_mode(ui.ctx());
                                                }
                                                self.save_window_state();
                                            }
                                        });
                                    });
                                });

                            ui.add_space(14.0);

                            // 2. Server Statistics Card
                            egui::Frame::none()
                                .fill(c.bg_card)
                                .rounding(Rounding::same(10.0))
                                .stroke(Stroke::new(1.0_f32, c.border))
                                .inner_margin(egui::Margin::same(16.0))
                                .show(ui, |ui| {
                                    let inner_w = inner_w - 32.0;
                                    ui.set_width(inner_w);
                                    ui.set_max_width(inner_w);

                                    // Header
                                    ui.horizontal(|ui| {
                                        let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
                                        ui.painter().rect_filled(badge_rect, Rounding::same(6.0), c.accent_subtle);
                                        ui.painter().rect_stroke(badge_rect, Rounding::same(6.0), Stroke::new(1.0_f32, c.accent));
                                        let bc = badge_rect.center();
                                        let st = Stroke::new(1.5_f32, c.accent);
                                        ui.painter().vline(bc.x - 4.0, (bc.y)..=(bc.y + 5.0), st);
                                        ui.painter().vline(bc.x, (bc.y - 5.0)..=(bc.y + 5.0), st);
                                        ui.painter().vline(bc.x + 4.0, (bc.y - 2.0)..=(bc.y + 5.0), st);

                                        ui.add_space(8.0);
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new("Server Telemetry").strong().size(15.0).color(c.text_primary));
                                            ui.label(RichText::new("Live metrics & daemon diagnostics").size(11.0).color(c.text_muted));
                                        });

                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if themed_pill_button(ui, "Refresh", Vec2::new(62.0, 24.0), "Fetch updated statistics", &c).clicked() {
                                                self.mpd.send(MpdCommand::FetchStats);
                                            }
                                        });
                                    });

                            ui.add_space(14.0);

                            // Server Instance Status Pill
                            egui::Frame::none()
                                .fill(c.bg_recessed)
                                .rounding(Rounding::same(8.0))
                                .stroke(Stroke::new(1.0_f32, c.border))
                                .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                                        let (dot_col, status_text) = match &self.connection_status {
                                            ConnectionStatus::Connected { version, .. } => (c.accent, format!("MPD v{}", version)),
                                            ConnectionStatus::Connecting(..) => (Color32::from_rgb(250, 204, 21), "Connecting...".to_string()),
                                            _ => (Color32::from_rgb(239, 68, 68), "Offline".to_string()),
                                        };
                                        ui.painter().circle_filled(dot_rect.center(), 3.5, dot_col);
                                        ui.add_space(4.0);
                                        ui.label(RichText::new("Endpoint:").monospace().size(11.5).color(c.text_muted));
                                        ui.label(RichText::new(format!("{}:{}", self.host, self.port)).monospace().size(11.5).strong().color(c.text_primary));

                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.label(RichText::new(status_text).monospace().size(11.0).color(dot_col));
                                        });
                                    });
                                });

                            ui.add_space(12.0);

                            // Responsive Metric Cards: 4-across when wide, 2x2 when compact (prevents overflow!)
                            let card_gap = 8.0;
                            if inner_w >= 400.0 {
                                let metric_w = ((inner_w - (card_gap * 3.0)) / 4.0).max(70.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = card_gap;
                                    render_metric_card(ui, metric_w, "ARTISTS", &self.stats.artists.to_string(), c.accent, &c);
                                    render_metric_card(ui, metric_w, "ALBUMS", &self.stats.albums.to_string(), Color32::from_rgb(56, 189, 248), &c);
                                    render_metric_card(ui, metric_w, "TRACKS", &self.stats.songs.to_string(), Color32::from_rgb(168, 85, 247), &c);
                                    render_metric_card(ui, metric_w, "AUDIO", &format_duration_human(self.stats.db_playtime), Color32::from_rgb(245, 158, 11), &c);
                                });
                            } else {
                                let metric_w = ((inner_w - card_gap) / 2.0).max(90.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = card_gap;
                                    render_metric_card(ui, metric_w, "ARTISTS", &self.stats.artists.to_string(), c.accent, &c);
                                    render_metric_card(ui, metric_w, "ALBUMS", &self.stats.albums.to_string(), Color32::from_rgb(56, 189, 248), &c);
                                });
                                ui.add_space(card_gap);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = card_gap;
                                    render_metric_card(ui, metric_w, "TRACKS", &self.stats.songs.to_string(), Color32::from_rgb(168, 85, 247), &c);
                                    render_metric_card(ui, metric_w, "AUDIO", &format_duration_human(self.stats.db_playtime), Color32::from_rgb(245, 158, 11), &c);
                                });
                            }

                            ui.add_space(14.0);

                            // Section label
                            ui.label(RichText::new("RUNTIME & DATABASE").monospace().size(10.0).strong().color(c.text_muted));
                            ui.add_space(6.0);

                            // Runtime info rows
                            egui::Frame::none()
                                .fill(c.bg_recessed)
                                .rounding(Rounding::same(8.0))
                                .stroke(Stroke::new(1.0_f32, c.border))
                                .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                                .show(ui, |ui| {
                                    render_styled_stat_row(ui, "Server Uptime", &format_duration_human(self.stats.uptime), &c);
                                    ui.add_space(6.0);
                                    ui.separator();
                                    ui.add_space(6.0);
                                    render_styled_stat_row(ui, "Total Playtime", &format_duration_human(self.stats.playtime), &c);
                                    ui.add_space(6.0);
                                    ui.separator();
                                    ui.add_space(6.0);
                                    render_styled_stat_row(ui, "Database Playtime", &format_duration_human(self.stats.db_playtime), &c);
                                    if self.stats.db_update > 0 {
                                        ui.add_space(6.0);
                                        ui.separator();
                                        ui.add_space(6.0);
                                        render_styled_stat_row(ui, "Last DB Update", &format_epoch_timestamp(self.stats.db_update), &c);
                                    }
                                });

                            ui.add_space(12.0);

                            ui.horizontal(|ui| {
                                if themed_pill_button(ui, "Update Database", Vec2::new(118.0, 26.0), "Scan for new files in music library", &c).clicked() {
                                    self.mpd.send(MpdCommand::UpdateDb);
                                }
                            });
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
                        .fill(c.bg_card)
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, c.border))
                        .inner_margin(egui::Margin::same(16.0))
                        .show(ui, |ui| {
                            let inner_w = col_w - 32.0;
                            ui.set_width(inner_w);
                            ui.set_max_width(inner_w);
                            ui.set_height((avail_h - 32.0).max(120.0));

                            // Header
                            ui.horizontal(|ui| {
                                let (badge_rect, _) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), egui::Sense::hover());
                                ui.painter().rect_filled(badge_rect, Rounding::same(6.0), c.accent_subtle);
                                ui.painter().rect_stroke(badge_rect, Rounding::same(6.0), Stroke::new(1.0_f32, c.accent.linear_multiply(0.35)));
                                ui.painter().text(
                                    badge_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    ">_",
                                    egui::FontId::monospace(12.0),
                                    c.accent,
                                );

                                ui.add_space(8.0);
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Raw MPD Console").strong().size(15.0).color(c.text_primary));
                                    ui.label(RichText::new("Direct line-protocol command execution").size(11.0).color(c.text_muted));
                                });

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if themed_pill_button(ui, "Clear", Vec2::new(54.0, 26.0), "Clear console history", &c).clicked() {
                                        self.raw_console_log.clear();
                                    }
                                });
                            });

                            ui.add_space(10.0);

                            // Quick Command Chips
                            let mut quick_cmd_to_run: Option<&str> = None;
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("CMD").monospace().size(10.0).color(c.text_muted));
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for (chip_label, cmd_str) in [
                                    ("status", "status"),
                                    ("currentsong", "currentsong"),
                                    ("stats", "stats"),
                                    ("outputs", "outputs"),
                                    ("clear", "clear"),
                                ] {
                                    let (chip_rect, chip_resp) = ui.allocate_exact_size(
                                        Vec2::new(chip_label.len() as f32 * 6.8 + 14.0, 22.0),
                                        egui::Sense::click(),
                                    );
                                    let chip_bg = if chip_resp.hovered() { c.bg_elevated } else { c.bg_recessed };
                                    let chip_fg = if chip_resp.hovered() { c.accent } else { c.text_secondary };
                                    let chip_stroke = if chip_resp.hovered() { c.accent.linear_multiply(0.45) } else { c.card_stroke };
                                    ui.painter().rect_filled(chip_rect, Rounding::same(5.0), chip_bg);
                                    ui.painter().rect_stroke(chip_rect, Rounding::same(5.0), Stroke::new(1.0_f32, chip_stroke));
                                    ui.painter().text(
                                        chip_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        chip_label,
                                        egui::FontId::monospace(11.0),
                                        chip_fg,
                                    );
                                    if chip_resp.clicked() {
                                        quick_cmd_to_run = Some(cmd_str);
                                    }
                                }
                            });

                            if let Some(cmd) = quick_cmd_to_run {
                                self.mpd.send(MpdCommand::SendRaw(cmd.to_string()));
                            }

                            ui.add_space(8.0);

                            // Recessed Command Input Box
                            let mut execute_cmd = false;
                            let mut refocus_input = false;
                            egui::Frame::none()
                                .fill(c.bg_recessed)
                                .rounding(Rounding::same(8.0))
                                .stroke(Stroke::new(1.0_f32, c.card_stroke))
                                .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new("mpd>").monospace().size(12.0).strong().color(c.accent));
                                        let input_w = (ui.available_width() - 68.0).max(60.0);
                                        let text_edit = egui::TextEdit::singleline(&mut self.raw_command_input)
                                            .desired_width(input_w)
                                            .font(egui::FontId::monospace(12.0))
                                            .hint_text("status, currentsong, stats, lsinfo...")
                                            .text_color(c.text_primary)
                                            .frame(false);
                                        let resp = ui.add(text_edit);
                                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                            execute_cmd = true;
                                            refocus_input = true;
                                        }

                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if accent_pill_button(ui, "Run", Vec2::new(52.0, 24.0), "Send MPD command", &c).clicked() {
                                                execute_cmd = true;
                                            }
                                        });
                                        if refocus_input {
                                            resp.request_focus();
                                        }
                                    });
                                });

                            if execute_cmd && !self.raw_command_input.trim().is_empty() {
                                let cmd = self.raw_command_input.trim().to_string();
                                self.mpd.send(MpdCommand::SendRaw(cmd));
                                self.raw_command_input.clear();
                            }

                            ui.add_space(10.0);

                            // Terminal Box
                            egui::Frame::none()
                                .fill(c.bg_recessed)
                                .rounding(Rounding::same(8.0))
                                .stroke(Stroke::new(1.0_f32, c.card_stroke))
                                .inner_margin(egui::Margin::same(12.0))
                                .show(ui, |ui| {
                                    let term_w = (inner_w - 24.0).max(100.0);
                                    let term_h = ui.available_height().max(80.0);
                                    ui.set_width(term_w);
                                    ui.set_max_width(term_w);
                                    ui.set_height(term_h);

                                    egui::ScrollArea::vertical()
                                        .auto_shrink([false; 2])
                                        .stick_to_bottom(true)
                                        .show(ui, |ui| {
                                            if self.raw_console_log.is_empty() {
                                                ui.add_space(12.0);
                                                ui.label(RichText::new("// terminal ready — enter an MPD command or click a chip above").monospace().size(11.0).color(c.text_muted));
                                                ui.add_space(14.0);
                                                ui.label(RichText::new("KEYBOARD SHORTCUTS").size(10.0).strong().color(c.text_muted));
                                                ui.add_space(6.0);
                                                for (keys, desc) in [
                                                    ("Space", "Play / Pause"),
                                                    ("R / S / L", "Repeat / Single / Consume"),
                                                    ("Left / Right", "Prev / Next track"),
                                                    ("Up / Down", "Volume +5% / -5%"),
                                                    ("F12 / Ctrl+M", "Toggle Line Bar mini mode"),
                                                    ("Esc", "Return to Full Player"),
                                                ] {
                                                    ui.horizontal(|ui| {
                                                        let (kr, _) = ui.allocate_exact_size(Vec2::new(88.0, 20.0), egui::Sense::hover());
                                                        ui.painter().rect_filled(kr, Rounding::same(4.0), c.bg_elevated);
                                                        ui.painter().rect_stroke(kr, Rounding::same(4.0), Stroke::new(1.0_f32, c.card_stroke));
                                                        ui.painter().text(kr.center(), egui::Align2::CENTER_CENTER, keys, egui::FontId::monospace(10.5), c.text_secondary);
                                                        ui.add_space(8.0);
                                                        ui.label(RichText::new(desc).size(11.5).color(c.text_muted));
                                                    });
                                                    ui.add_space(3.0);
                                                }
                                            } else {
                                                for (cmd, resp) in &self.raw_console_log {
                                                    ui.horizontal(|ui| {
                                                        ui.label(RichText::new("$").monospace().strong().color(c.accent));
                                                        ui.label(RichText::new(cmd).monospace().strong().color(c.text_primary));
                                                    });
                                                    ui.add_space(2.0);
                                                    match resp {
                                                        Ok(text) => {
                                                            let clean_text = text.trim();
                                                            if clean_text.is_empty() {
                                                                ui.label(RichText::new("OK").monospace().size(11.0).color(c.accent));
                                                            } else {
                                                                for line in clean_text.lines() {
                                                                    let trimmed_line = line.trim();
                                                                    if trimmed_line == "OK" {
                                                                        ui.label(RichText::new(trimmed_line).monospace().size(11.0).color(c.accent));
                                                                    } else if trimmed_line.starts_with("ACK") || trimmed_line.starts_with("error") {
                                                                        ui.label(RichText::new(trimmed_line).monospace().size(11.0).color(Color32::from_rgb(248, 113, 113)));
                                                                    } else if let Some((k, v)) = trimmed_line.split_once(':') {
                                                                        ui.horizontal(|ui| {
                                                                            ui.spacing_mut().item_spacing.x = 4.0;
                                                                            ui.label(RichText::new(format!("{}:", k)).monospace().size(11.0).color(c.text_muted));
                                                                            ui.label(RichText::new(v.trim()).monospace().size(11.0).strong().color(c.text_primary));
                                                                        });
                                                                    } else {
                                                                        ui.label(RichText::new(trimmed_line).monospace().size(11.0).color(c.text_secondary));
                                                                    }
                                                                }
                                                            }
                                                        }
                                                        Err(err) => {
                                                            ui.label(RichText::new(format!("Error: {}", err)).monospace().size(11.0).color(Color32::from_rgb(248, 113, 113)));
                                                        }
                                                    }
                                                    ui.add_space(6.0);
                                                    let sep = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover()).0;
                                                    ui.painter().rect_filled(sep, Rounding::ZERO, c.border);
                                                    ui.add_space(6.0);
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
        match self.mini_layout {
            MiniPlayerLayout::Widget => self.render_mini_widget(ctx),
            MiniPlayerLayout::LineBar => self.render_mini_line_bar(ctx),
        }
    }

    /// Mode A: Sleek Floating Desktop Widget (~520x136) with album art, title, artist, timeline scrubber, transport and volume controls
    fn render_mini_widget(&mut self, ctx: &egui::Context) {
        let c = self.colors();
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(c.bg_card)
                    .inner_margin(egui::Margin::same(0.0)),
            )
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();

                if full_rect.height() > 146.0 || full_rect.height() < 126.0 {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(520.0, 136.0)));
                    ctx.send_viewport_cmd(egui::ViewportCommand::MaxInnerSize(egui::vec2(520.0, 136.0)));
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(520.0, 136.0)));
                }

                // Dragging from top area or background
                if ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
                    if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                        if full_rect.contains(pos) && (pos.y < full_rect.top() + 32.0 || pos.x < full_rect.left() + 85.0) && pos.x < full_rect.right() - 110.0 {
                            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }
                    }
                }

                // Native right-click context menu for Compact Widget
                let secondary_clicked = ui.input(|i| {
                    i.pointer.button_clicked(egui::PointerButton::Secondary)
                        || i.pointer.button_released(egui::PointerButton::Secondary)
                });
                if secondary_clicked {
                    let pointer_pos = ui.input(|i| i.pointer.interact_pos().or(i.pointer.latest_pos()).or(i.pointer.hover_pos()));
                    if let Some(pos) = pointer_pos {
                        if full_rect.contains(pos) {
                            self.trigger_context_menu(ctx, 2, pos);
                        }
                    }
                }

                // Surface fill, crisp 1px border, and subtle top specular edge (avoid clipped inner shadows)
                ui.painter().rect_filled(full_rect, Rounding::same(12.0), c.bg_card);
                ui.painter().rect_stroke(
                    full_rect,
                    Rounding::same(12.0),
                    Stroke::new(1.0_f32, c.card_stroke),
                );
                ui.painter().hline(
                    (full_rect.left() + 12.0)..=(full_rect.right() - 12.0),
                    full_rect.top() + 1.0,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 14)),
                );

                let content_rect = full_rect.shrink2(Vec2::new(12.0, 10.0));
                #[allow(deprecated)]
                ui.allocate_ui_at_rect(content_rect, |ui| {
                    ui.horizontal(|ui| {
                        // 1. Album Artwork (74x74)
                        let (art_rect, art_resp) = ui.allocate_exact_size(Vec2::new(74.0, 74.0), egui::Sense::click_and_drag());
                        if art_resp.drag_started() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }
                        if art_resp.drag_stopped() {
                            self.save_window_state();
                        }
                        art_resp.on_hover_text("Drag to move floating widget");

                        let song_file = self.current_song.as_ref().map(|s| s.file.clone());
                        let tex_opt = if let Some(ref f) = song_file {
                            if self.current_art_texture.is_some() {
                                self.current_art_texture.clone()
                            } else {
                                self.get_or_fetch_art(f)
                            }
                        } else {
                            None
                        };

                        if let Some(ref texture) = tex_opt {
                            ui.painter().rect_filled(art_rect, Rounding::same(6.0), c.bg_recessed);
                            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                            ui.painter().image(texture.id(), art_rect, uv, Color32::WHITE);
                            ui.painter().rect_stroke(
                                art_rect,
                                Rounding::same(6.0),
                                Stroke::new(1.0_f32, c.card_stroke),
                            );
                        } else {
                            paint_vinyl_art_placeholder(ui, art_rect);
                        }

                        ui.add_space(8.0);

                        // 2. Right details area
                        ui.vertical(|ui| {
                            // Row 1: Title and Action Buttons
                            ui.horizontal(|ui| {
                                let action_w = 96.0_f32;
                                let text_w = (ui.available_width() - action_w).max(40.0);

                                let title = self.current_song.as_ref().map(|s| s.display_title()).unwrap_or("No track loaded");

                                #[allow(deprecated)]
                                ui.allocate_ui_with_layout(Vec2::new(text_w, 20.0), Layout::left_to_right(Align::Center), |ui| {
                                    let t_resp = ui.add(
                                        egui::Label::new(
                                            RichText::new(title)
                                                .strong()
                                                .size(13.5)
                                                .color(c.text_primary),
                                        ).truncate(),
                                    );
                                    let _ = t_resp.on_hover_text(title);
                                });

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;

                                    // Close button (vector X)
                                    let (close_rect, close_resp) = ui.allocate_exact_size(Vec2::new(20.0, 20.0), egui::Sense::click());
                                    let is_hov = close_resp.hovered();
                                    let close_bg = if is_hov { Color32::from_rgb(220, 38, 38) } else { c.bg_elevated };
                                    ui.painter().rect_filled(close_rect, Rounding::same(5.0), close_bg);
                                    if !is_hov {
                                        ui.painter().rect_stroke(close_rect, Rounding::same(5.0), Stroke::new(1.0_f32, c.card_stroke));
                                    }
                                    let close_c = close_rect.center();
                                    let x_color = if is_hov { Color32::WHITE } else { c.text_secondary };
                                    let stroke = Stroke::new(1.3_f32, x_color);
                                    ui.painter().line_segment([close_c + Vec2::new(-3.5, -3.5), close_c + Vec2::new(3.5, 3.5)], stroke);
                                    ui.painter().line_segment([close_c + Vec2::new(-3.5, 3.5), close_c + Vec2::new(3.5, -3.5)], stroke);
                                    if close_resp.on_hover_text("Close application").clicked() {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }

                                    // Full button
                                    if themed_pill_button(ui, "Full", Vec2::new(36.0, 20.0), "Restore Full Player (Esc / F12)", &c).clicked() {
                                        let ctx_clone = ui.ctx().clone();
                                        self.set_mini_mode(&ctx_clone, false);
                                    }

                                    // Switch to Line Bar button (clean vector bar icon)
                                    let (line_btn_rect, line_btn_resp) = ui.allocate_exact_size(Vec2::new(22.0, 20.0), egui::Sense::click());
                                    let line_hov = line_btn_resp.hovered();
                                    let line_bg = if line_hov { c.bg_elevated } else { c.bg_recessed };
                                    ui.painter().rect_filled(line_btn_rect, Rounding::same(5.0), line_bg);
                                    ui.painter().rect_stroke(line_btn_rect, Rounding::same(5.0), Stroke::new(1.0_f32, c.card_stroke));
                                    let icon_c = line_btn_rect.center();
                                    let icon_color = if line_hov { c.text_primary } else { c.text_secondary };
                                    ui.painter().rect_filled(
                                        Rect::from_center_size(icon_c, Vec2::new(10.0, 2.5)),
                                        Rounding::same(1.0),
                                        icon_color,
                                    );
                                    if line_btn_resp.on_hover_text("Switch to Ultra-Thin Line Bar (Tab)").clicked() {
                                        let ctx_clone = ui.ctx().clone();
                                        self.toggle_mini_layout(&ctx_clone);
                                    }

                                    // Always on Top (AOT) Pin Button
                                    let (aot_rect, aot_resp) = ui.allocate_exact_size(Vec2::new(20.0, 20.0), egui::Sense::click());
                                    let aot_hov = aot_resp.hovered();
                                    let aot_bg = if self.always_on_top {
                                        c.accent_subtle
                                    } else if aot_hov {
                                        c.bg_elevated
                                    } else {
                                        c.bg_recessed
                                    };
                                    ui.painter().rect_filled(aot_rect, Rounding::same(5.0), aot_bg);
                                    ui.painter().rect_stroke(
                                        aot_rect,
                                        Rounding::same(5.0),
                                        Stroke::new(1.0_f32, if self.always_on_top { c.accent.linear_multiply(0.5) } else { c.card_stroke }),
                                    );
                                    let aot_color = if self.always_on_top {
                                        c.accent
                                    } else if aot_hov {
                                        c.text_primary
                                    } else {
                                        c.text_secondary
                                    };
                                    let aot_c = aot_rect.center();
                                    ui.painter().circle_filled(aot_c + Vec2::new(0.0, -3.0), 3.0, aot_color);
                                    ui.painter().line_segment(
                                        [aot_c + Vec2::new(0.0, -1.0), aot_c + Vec2::new(0.0, 5.0)],
                                        Stroke::new(1.6_f32, aot_color),
                                    );
                                    if aot_resp.on_hover_text(if self.always_on_top { "Always on Top: ON (Click to unpin)" } else { "Always on Top: OFF (Click to pin)" }).clicked() {
                                        self.always_on_top = !self.always_on_top;
                                        let level = if self.always_on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
                                        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                                        self.save_window_state();
                                    }
                                });
                            });

                            // Row 2: Artist name (full width)
                            let artist = self.current_song.as_ref().map(|s| s.display_artist()).unwrap_or("MPD Idle");
                            let a_resp = ui.add(
                                egui::Label::new(
                                    RichText::new(artist)
                                        .size(11.5)
                                        .color(c.accent_hover),
                                ).truncate(),
                            );
                            let _ = a_resp.on_hover_text(artist);

                            ui.add_space(2.0);

                            // Row 3: Timeline Scrubber
                            let elapsed = self.current_elapsed();
                            let duration = self.current_duration();
                            let dur_str = if duration > 0.0 { format_time(duration) } else { "--:--".to_string() };

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;

                                ui.label(
                                    RichText::new(format_time(elapsed))
                                        .size(10.0)
                                        .monospace()
                                        .color(c.text_muted),
                                );

                                let slider_w = (ui.available_width() - 48.0).max(80.0);
                                let (scrub_resp, new_seek) = paint_pill_slider(
                                    ui,
                                    elapsed,
                                    if duration > 0.0 { duration } else { 1.0 },
                                    Vec2::new(slider_w, 14.0),
                                    c.accent,
                                );
                                if scrub_resp.dragged() || scrub_resp.clicked() {
                                    if let Some(target) = new_seek {
                                        self.seeking_val = Some(target);
                                    }
                                }
                                if scrub_resp.drag_stopped() || scrub_resp.clicked() {
                                    let target = new_seek.or_else(|| self.seeking_val.take());
                                    if let Some(target) = target {
                                        self.mpd.send(MpdCommand::SeekCur(target));
                                    }
                                    self.seeking_val = None;
                                }

                                ui.label(
                                    RichText::new(dur_str)
                                        .size(10.0)
                                        .monospace()
                                        .color(c.text_muted),
                                );
                            });

                            ui.add_space(2.0);

                            // Row 4: Transport Controls & Volume Slider
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;

                                // Shuffle
                                if icon_button(ui, Vec2::new(22.0, 22.0), self.status.random, "Shuffle (R)", paint_icon_shuffle).clicked() {
                                    self.mpd.send(MpdCommand::ToggleRandom(!self.status.random));
                                }

                                // Previous
                                if icon_button(ui, Vec2::new(22.0, 22.0), false, "Previous (P)", paint_icon_prev).clicked() {
                                    self.mpd.send(MpdCommand::Previous);
                                }

                                // Play / Pause Circle (26x26)
                                let (play_rect, play_resp) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), egui::Sense::click());
                                let play_bg = if play_resp.is_pointer_button_down_on() {
                                    c.text_secondary
                                } else if play_resp.hovered() {
                                    Color32::WHITE
                                } else {
                                    c.text_primary
                                };
                                ui.painter().circle_filled(play_rect.center(), 13.0, play_bg);

                                let play_c = play_rect.center();
                                let fg = c.bg_app;
                                let is_playing = self.status.state == PlayState::Play;
                                if is_playing {
                                    let bw = 2.4;
                                    let bh = 10.0;
                                    let gap = 3.0;
                                    let r1 = Rect::from_center_size(play_c - Vec2::new((bw + gap) * 0.5, 0.0), Vec2::new(bw, bh));
                                    let r2 = Rect::from_center_size(play_c + Vec2::new((bw + gap) * 0.5, 0.0), Vec2::new(bw, bh));
                                    ui.painter().rect_filled(r1, Rounding::same(1.0), fg);
                                    ui.painter().rect_filled(r2, Rounding::same(1.0), fg);
                                } else {
                                    let tc = play_c + Vec2::new(1.0, 0.0);
                                    let p1 = tc + Vec2::new(-4.0, -5.5);
                                    let p2 = tc + Vec2::new(-4.0, 5.5);
                                    let p3 = tc + Vec2::new(5.5, 0.0);
                                    ui.painter().add(egui::Shape::convex_polygon(vec![p1, p2, p3], fg, Stroke::NONE));
                                }
                                if play_resp.on_hover_text("Play / Pause (Space)").clicked() {
                                    self.mpd.send(MpdCommand::TogglePause);
                                }

                                // Next
                                if icon_button(ui, Vec2::new(22.0, 22.0), false, "Next (N)", paint_icon_next).clicked() {
                                    self.mpd.send(MpdCommand::Next);
                                }

                                // Repeat
                                if icon_button(ui, Vec2::new(22.0, 22.0), self.status.repeat, "Repeat (L)", paint_icon_repeat).clicked() {
                                    self.mpd.send(MpdCommand::ToggleRepeat(!self.status.repeat));
                                }

                                // Right-aligned Volume Cluster
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;

                                    let vol = self.status.volume.max(0) as u8;
                                    let vol_lbl_resp = ui.label(
                                        RichText::new(format!("{}%", vol))
                                            .size(10.0)
                                            .monospace()
                                            .color(c.text_secondary),
                                    );

                                    let (vol_resp, new_vol) = paint_pill_slider(
                                        ui,
                                        vol as f64,
                                        100.0,
                                        Vec2::new(75.0, 12.0),
                                        c.accent,
                                    );
                                    if vol_resp.dragged() || vol_resp.clicked() {
                                        if let Some(nv) = new_vol {
                                            let nv_u8 = nv.round().clamp(0.0, 100.0) as u8;
                                            self.mpd.send(MpdCommand::SetVolume(nv_u8));
                                        }
                                    }

                                    let vol_txt_resp = ui.label(
                                        RichText::new("VOL")
                                            .size(9.0)
                                            .monospace()
                                            .color(c.text_muted),
                                    );

                                    // Mouse wheel scroll to adjust volume
                                    let vol_hovered = vol_resp.hovered() || vol_lbl_resp.hovered() || vol_txt_resp.hovered();
                                    if let Some(scrolled_vol) = handle_volume_scroll(ui, vol_hovered, vol) {
                                        self.mpd.send(MpdCommand::SetVolume(scrolled_vol));
                                    }
                                });
                            });
                        });
                    });
                });
            });
    }

    /// Mode B: Sleek Vertically & Horizontally Resizable Floating Bar with dynamic expanding progress bar, marquee text, native context menu, and mouse scroll volume
    fn render_mini_line_bar(&mut self, ctx: &egui::Context) {
        let c = self.colors();
        let glass_fill = Color32::from_rgba_unmultiplied(
            c.bg_bottom_bar.r(),
            c.bg_bottom_bar.g(),
            c.bg_bottom_bar.b(),
            215, // Windows 11 Acrylic frosted glass opacity
        );
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(egui::Margin::same(0.0)),
            )
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();
                let bar_w = full_rect.width();
                let bar_h = full_rect.height().clamp(36.0, 120.0);
                let bar_rect = Rect::from_min_size(full_rect.min, Vec2::new(bar_w, bar_h));

                // Save preferred bar dimensions if resized
                let mut size_changed = false;
                if (self.line_width.unwrap_or(bar_w) - bar_w).abs() > 2.0 {
                    self.line_width = Some(bar_w);
                    size_changed = true;
                }
                if (self.line_height.unwrap_or(bar_h) - bar_h).abs() > 1.5 {
                    self.line_height = Some(bar_h);
                    size_changed = true;
                }
                if size_changed {
                    self.save_window_state();
                }

                // Bar background with frosted translucency, crisp 1px themed border, and top specular highlight
                ui.painter().rect_filled(bar_rect, Rounding::same(8.0), glass_fill);
                ui.painter().rect_stroke(
                    bar_rect,
                    Rounding::same(8.0),
                    Stroke::new(1.0_f32, c.card_stroke),
                );
                ui.painter().hline(
                    (bar_rect.left() + 8.0)..=(bar_rect.right() - 8.0),
                    bar_rect.top() + 1.0,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 16)),
                );

                // --- HORIZONTAL & VERTICAL RESIZE HANDLES ---
                let handle_w = 14.0_f32;
                let screen_w = get_display_width();

                // 1. LEFT RESIZE HANDLE (Width & Left edge resizing)
                let left_handle_rect = Rect::from_min_size(bar_rect.min, Vec2::new(handle_w, bar_rect.height()));
                let left_handle_resp = ui.allocate_rect(left_handle_rect, egui::Sense::click_and_drag())
                    .on_hover_text("Drag to resize horizontally • Double-click to toggle width • Right-click for options");
                if left_handle_resp.hovered() || left_handle_resp.dragged() {
                    ui.output_mut(|o| o.cursor_icon = egui::CursorIcon::ResizeHorizontal);
                }
                let lh_c = left_handle_rect.center();
                let lh_color = if left_handle_resp.is_pointer_button_down_on() {
                    c.accent
                } else if left_handle_resp.hovered() {
                    c.accent_hover
                } else {
                    c.text_muted.linear_multiply(0.45)
                };
                ui.painter().vline(lh_c.x - 1.5, (lh_c.y - 6.0)..=(lh_c.y + 6.0), Stroke::new(1.2_f32, lh_color));
                ui.painter().vline(lh_c.x + 1.5, (lh_c.y - 6.0)..=(lh_c.y + 6.0), Stroke::new(1.2_f32, lh_color));

                if left_handle_resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(egui::ResizeDirection::West));
                }
                if left_handle_resp.drag_stopped() {
                    self.save_window_state();
                }
                if left_handle_resp.double_clicked() {
                    let cur_w = self.line_width.unwrap_or(bar_w);
                    let new_w = if (cur_w - screen_w).abs() < 10.0 { 850.0 } else { screen_w };
                    self.line_width = Some(new_w);
                    let cur_y = self.line_pos.map(|p| p.y).unwrap_or(0.0);
                    let new_x = ((screen_w - new_w) * 0.5).max(0.0);
                    self.line_pos = Some(Pos2::new(new_x, cur_y));
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(new_w, bar_h)));
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(new_x, cur_y)));
                    self.save_window_state();
                }

                // 2. RIGHT RESIZE HANDLE (Width resizing)
                let right_handle_rect = Rect::from_min_size(
                    Pos2::new(bar_rect.right() - handle_w, bar_rect.top()),
                    Vec2::new(handle_w, bar_rect.height()),
                );
                let right_handle_resp = ui.allocate_rect(right_handle_rect, egui::Sense::click_and_drag())
                    .on_hover_text("Drag to resize horizontally • Double-click to toggle width • Right-click for options");
                if right_handle_resp.hovered() || right_handle_resp.dragged() {
                    ui.output_mut(|o| o.cursor_icon = egui::CursorIcon::ResizeHorizontal);
                }
                let rh_c = right_handle_rect.center();
                let rh_color = if right_handle_resp.is_pointer_button_down_on() {
                    c.accent
                } else if right_handle_resp.hovered() {
                    c.accent_hover
                } else {
                    c.text_muted.linear_multiply(0.45)
                };
                ui.painter().vline(rh_c.x - 1.5, (rh_c.y - 6.0)..=(rh_c.y + 6.0), Stroke::new(1.2_f32, rh_color));
                ui.painter().vline(rh_c.x + 1.5, (rh_c.y - 6.0)..=(rh_c.y + 6.0), Stroke::new(1.2_f32, rh_color));

                if right_handle_resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(egui::ResizeDirection::East));
                }
                if right_handle_resp.drag_stopped() {
                    self.save_window_state();
                }
                if right_handle_resp.double_clicked() {
                    let cur_w = self.line_width.unwrap_or(bar_w);
                    let new_w = if (cur_w - screen_w).abs() < 10.0 { 850.0 } else { screen_w };
                    self.line_width = Some(new_w);
                    let cur_y = self.line_pos.map(|p| p.y).unwrap_or(0.0);
                    let new_x = ((screen_w - new_w) * 0.5).max(0.0);
                    self.line_pos = Some(Pos2::new(new_x, cur_y));
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(new_w, bar_h)));
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(new_x, cur_y)));
                    self.save_window_state();
                }

                // 3. TOP RESIZE HANDLE (Vertical height resizing)
                let top_handle_rect = Rect::from_min_size(
                    bar_rect.min + Vec2::new(handle_w, 0.0),
                    Vec2::new(bar_rect.width() - handle_w * 2.0, 5.0),
                );
                let top_handle_resp = ui.allocate_rect(top_handle_rect, egui::Sense::click_and_drag());
                if top_handle_resp.hovered() || top_handle_resp.dragged() {
                    ui.output_mut(|o| o.cursor_icon = egui::CursorIcon::ResizeVertical);
                }
                if top_handle_resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(egui::ResizeDirection::North));
                }
                if top_handle_resp.drag_stopped() {
                    self.save_window_state();
                }

                let total_w = bar_rect.width();

                // Adaptive left zone width based on bar width
                let left_w = if total_w > 1200.0 {
                    280.0_f32
                } else if total_w > 850.0 {
                    210.0_f32
                } else if total_w > 620.0 {
                    160.0_f32
                } else {
                    115.0_f32
                };

                // Track Right-click Context Menu activation
                let mut open_context_menu = ui.input(|i| {
                    i.pointer.button_clicked(egui::PointerButton::Secondary)
                        || i.pointer.button_released(egui::PointerButton::Secondary)
                }) || left_handle_resp.secondary_clicked()
                    || right_handle_resp.secondary_clicked()
                    || top_handle_resp.secondary_clicked();

                // 1. Right volume cluster sizing:
                // >= 720px: full slider (65px) + speaker + % (~130px)
                // 560px..720px: compact slider (40px) + speaker + % (~95px)
                // < 560px: speaker + % (~56px, mouse wheel adjusts volume)
                let show_vol_slider = total_w >= 560.0;
                let vol_slider_w = if total_w >= 720.0 { 65.0_f32 } else { 40.0_f32 };
                let right_w = if show_vol_slider {
                    vol_slider_w + 22.0 + 28.0 + 14.0
                } else {
                    22.0 + 28.0 + 8.0
                };

                let left_rect = Rect::from_min_size(
                    Pos2::new(bar_rect.left() + handle_w + 3.0, bar_rect.top() + 4.0),
                    Vec2::new(left_w, bar_rect.height() - 8.0),
                );

                let right_rect = Rect::from_min_size(
                    Pos2::new(bar_rect.right() - right_w - handle_w - 3.0, bar_rect.top() + 4.0),
                    Vec2::new(right_w, bar_rect.height() - 8.0),
                );

                let center_x1 = left_rect.right() + 6.0;
                let center_x2 = right_rect.left() - 6.0;
                let avail_center_w = (center_x2 - center_x1).max(0.0);

                // 1. LEFT ZONE: Art Thumbnail & Title/Artist Marquee
                #[allow(deprecated)]
                ui.allocate_ui_at_rect(left_rect, |ui| {
                    ui.set_clip_rect(left_rect);
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;

                        // Dynamic album art size based on bar height
                        let art_side = (bar_h - 14.0).clamp(24.0, 56.0);
                        let (art_rect, art_resp) = ui.allocate_exact_size(Vec2::splat(art_side), egui::Sense::click_and_drag());
                        if art_resp.drag_started() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }
                        if art_resp.drag_stopped() {
                            self.save_window_state();
                        }
                        if art_resp.secondary_clicked() {
                            open_context_menu = true;
                        }

                        let song_file = self.current_song.as_ref().map(|s| s.file.clone());
                        let tex_opt = if let Some(ref f) = song_file {
                            if self.current_art_texture.is_some() {
                                self.current_art_texture.clone()
                            } else {
                                self.get_or_fetch_art(f)
                            }
                        } else {
                            None
                        };

                        if let Some(ref texture) = tex_opt {
                            ui.painter().rect_filled(art_rect, Rounding::same(5.0), c.bg_recessed);
                            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                            ui.painter().image(texture.id(), art_rect, uv, Color32::WHITE);
                            ui.painter().rect_stroke(
                                art_rect,
                                Rounding::same(5.0),
                                Stroke::new(1.0_f32, c.card_stroke),
                            );
                        } else {
                            paint_vinyl_art_placeholder(ui, art_rect);
                        }

                        // Title & Artist with Marquee / Multi-line adaptive
                        let title_avail_w = (left_w - art_side - 14.0).max(60.0);
                        let title = self.current_song.as_ref().map(|s| s.display_title().to_string()).unwrap_or_else(|| "No track loaded".to_string());
                        let artist = self.current_song.as_ref().map(|s| s.display_artist().to_string()).unwrap_or_else(|| "MPD Idle".to_string());

                        let (title_rect, title_resp) = ui.allocate_exact_size(Vec2::new(title_avail_w, bar_rect.height() - 10.0), egui::Sense::click_and_drag());
                        if title_resp.drag_started() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }
                        if title_resp.drag_stopped() {
                            self.save_window_state();
                        }
                        if title_resp.secondary_clicked() {
                            open_context_menu = true;
                        }

                        if bar_h >= 62.0 {
                            // Two-line stacked typography when vertically expanded
                            let painter = ui.painter().with_clip_rect(title_rect);
                            let t_y = title_rect.center().y - 8.0;
                            let a_y = title_rect.center().y + 8.0;
                            painter.text(
                                Pos2::new(title_rect.left(), t_y),
                                egui::Align2::LEFT_CENTER,
                                title,
                                egui::FontId::proportional(12.5),
                                c.text_primary,
                            );
                            painter.text(
                                Pos2::new(title_rect.left(), a_y),
                                egui::Align2::LEFT_CENTER,
                                artist,
                                egui::FontId::proportional(11.0),
                                c.accent_hover,
                            );
                        } else {
                            // Single-line marquee when in slim mode
                            let full_str = format!("{}  •  {}", title, artist);
                            let estimated_w = full_str.len() as f32 * 6.5;

                            let offset_x = if estimated_w > title_avail_w {
                                let overflow = estimated_w - title_avail_w;
                                let time = ctx.input(|i| i.time) as f32;
                                let pause_start = 3.5_f32;
                                let scroll_speed = 22.0_f32;
                                let scroll_dur = overflow / scroll_speed;
                                let pause_end = 2.0_f32;
                                let cycle_len = pause_start + scroll_dur + pause_end + scroll_dur;
                                let t = time % cycle_len;
                                if t < pause_start {
                                    0.0
                                } else if t < pause_start + scroll_dur {
                                    (t - pause_start) * scroll_speed
                                } else if t < pause_start + scroll_dur + pause_end {
                                    overflow
                                } else {
                                    overflow - (t - (pause_start + scroll_dur + pause_end)) * scroll_speed
                                }
                            } else {
                                0.0
                            };

                            let text_pos = Pos2::new(title_rect.left() - offset_x, title_rect.center().y);
                            let mut job = egui::text::LayoutJob::default();
                            job.append(
                                &title,
                                0.0,
                                egui::text::TextFormat {
                                    font_id: egui::FontId::proportional(11.5),
                                    color: c.text_primary,
                                    ..Default::default()
                                },
                            );
                            job.append(
                                "  •  ",
                                0.0,
                                egui::text::TextFormat {
                                    font_id: egui::FontId::proportional(9.5),
                                    color: c.text_muted,
                                    ..Default::default()
                                },
                            );
                            job.append(
                                &artist,
                                0.0,
                                egui::text::TextFormat {
                                    font_id: egui::FontId::proportional(10.5),
                                    color: c.accent,
                                    ..Default::default()
                                },
                            );
                            job.wrap.max_width = f32::INFINITY;
                            job.wrap.max_rows = 1;

                            let painter = ui.painter().with_clip_rect(title_rect);
                            painter.galley(text_pos - Vec2::new(0.0, 7.0), ui.fonts(|f| f.layout_job(job)), c.text_primary);
                        }

                        let elapsed = self.current_elapsed();
                        let duration = self.current_duration();
                        let dur_str = if duration > 0.0 { format_time(duration) } else { "--:--".to_string() };
                        title_resp.on_hover_text(format!("{} / {}\nRight-click for options", format_time(elapsed), dur_str));
                    });
                });

                // Draggable space between Left Zone and Center Zone
                let bridge1_rect = Rect::from_min_max(
                    Pos2::new(left_rect.right() + 1.0, bar_rect.top() + 4.0),
                    Pos2::new(center_x1 - 1.0, bar_rect.bottom() - 4.0),
                );
                if bridge1_rect.width() > 2.0 {
                    let b1 = ui.allocate_rect(bridge1_rect, egui::Sense::click_and_drag());
                    if b1.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    if b1.drag_stopped() {
                        self.save_window_state();
                    }
                    if b1.secondary_clicked() {
                        open_context_menu = true;
                    }
                }

                // 2. CENTER ZONE: Previous, Play/Pause Circle, Next + Expanding Progress Timeline Slider
                let center_rect = Rect::from_min_max(
                    Pos2::new(center_x1, bar_rect.top() + 4.0),
                    Pos2::new(center_x2, bar_rect.bottom() - 4.0),
                );
                let mut used_inline_slider = false;

                #[allow(deprecated)]
                ui.allocate_ui_at_rect(center_rect, |ui| {
                    ui.set_clip_rect(center_rect);
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;

                        let btn_sz = (bar_h - 18.0).clamp(18.0, 24.0);

                        // Previous
                        if icon_button(ui, Vec2::splat(btn_sz), false, "Previous (P)", paint_icon_prev).clicked() {
                            self.mpd.send(MpdCommand::Previous);
                        }

                        // Play / Pause Circle
                        let play_sz = (btn_sz + 4.0).clamp(22.0, 28.0);
                        let (play_rect, play_resp) = ui.allocate_exact_size(Vec2::splat(play_sz), egui::Sense::click());
                        let play_bg = if play_resp.is_pointer_button_down_on() {
                            c.text_secondary
                        } else if play_resp.hovered() {
                            Color32::WHITE
                        } else {
                            c.text_primary
                        };
                        let radius = play_sz * 0.5;
                        ui.painter().circle_filled(play_rect.center(), radius, play_bg);
                        let play_c = play_rect.center();
                        let fg = c.bg_app;
                        let is_playing = self.status.state == PlayState::Play;
                        if is_playing {
                            let bw = 2.2;
                            let bh = play_sz * 0.38;
                            let gap = 2.8;
                            let r1 = Rect::from_center_size(play_c - Vec2::new((bw + gap) * 0.5, 0.0), Vec2::new(bw, bh));
                            let r2 = Rect::from_center_size(play_c + Vec2::new((bw + gap) * 0.5, 0.0), Vec2::new(bw, bh));
                            ui.painter().rect_filled(r1, Rounding::same(1.0), fg);
                            ui.painter().rect_filled(r2, Rounding::same(1.0), fg);
                        } else {
                            let tc = play_c + Vec2::new(1.0, 0.0);
                            let half = play_sz * 0.22;
                            let p1 = tc + Vec2::new(-half * 0.8, -half * 1.1);
                            let p2 = tc + Vec2::new(-half * 0.8, half * 1.1);
                            let p3 = tc + Vec2::new(half * 1.1, 0.0);
                            ui.painter().add(egui::Shape::convex_polygon(vec![p1, p2, p3], fg, Stroke::NONE));
                        }
                        if play_resp.on_hover_text("Play / Pause (Space)").clicked() {
                            self.mpd.send(MpdCommand::TogglePause);
                        }

                        // Next
                        if icon_button(ui, Vec2::splat(btn_sz), false, "Next (N)", paint_icon_next).clicked() {
                            self.mpd.send(MpdCommand::Next);
                        }

                        let elapsed = self.current_elapsed();
                        let duration = self.current_duration();
                        let dur_str = if duration > 0.0 { format_time(duration) } else { "--:--".to_string() };

                        let buttons_width = btn_sz * 2.0 + play_sz + 10.0;
                        let space_after_buttons = (avail_center_w - buttons_width - 8.0).max(0.0);

                        // Show elapsed time if there is room
                        if space_after_buttons >= 36.0 {
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new(format_time(elapsed))
                                    .size(10.5)
                                    .monospace()
                                    .color(c.text_muted),
                            );
                        }

                        let space_for_slider = if space_after_buttons >= 36.0 {
                            space_after_buttons - 40.0
                        } else {
                            0.0
                        };

                        if space_for_slider >= 140.0 {
                            // Full slider + duration label (scales cleanly up to ultra-wide displays)
                            let slider_w = (space_for_slider - 52.0).clamp(40.0, 1400.0);
                            used_inline_slider = true;
                            let (scrub_resp, new_seek) = paint_pill_slider(
                                ui,
                                elapsed,
                                if duration > 0.0 { duration } else { 1.0 },
                                Vec2::new(slider_w, 14.0),
                                c.accent,
                            );
                            if scrub_resp.dragged() || scrub_resp.clicked() {
                                if let Some(target) = new_seek {
                                    self.seeking_val = Some(target);
                                }
                            }
                            if scrub_resp.drag_stopped() || scrub_resp.clicked() {
                                let target = new_seek.or_else(|| self.seeking_val.take());
                                if let Some(target) = target {
                                    self.mpd.send(MpdCommand::SeekCur(target));
                                }
                                self.seeking_val = None;
                            }

                            // Duration Time
                            ui.label(
                                RichText::new(dur_str)
                                    .size(10.5)
                                    .monospace()
                                    .color(c.text_muted),
                            );
                        } else if space_for_slider >= 50.0 {
                            // Compact slider only (duration visible on hover)
                            let slider_w = (space_for_slider - 6.0).clamp(36.0, 130.0);
                            used_inline_slider = true;
                            let (mut scrub_resp, new_seek) = paint_pill_slider(
                                ui,
                                elapsed,
                                if duration > 0.0 { duration } else { 1.0 },
                                Vec2::new(slider_w, 14.0),
                                c.accent,
                            );
                            scrub_resp = scrub_resp.on_hover_text(format!("{} / {}", format_time(elapsed), dur_str));
                            if scrub_resp.dragged() || scrub_resp.clicked() {
                                if let Some(target) = new_seek {
                                    self.seeking_val = Some(target);
                                }
                            }
                            if scrub_resp.drag_stopped() || scrub_resp.clicked() {
                                let target = new_seek.or_else(|| self.seeking_val.take());
                                if let Some(target) = target {
                                    self.mpd.send(MpdCommand::SeekCur(target));
                                }
                                self.seeking_val = None;
                            }
                        }
                    });
                });

                // Fallback bottom progress bar when compact and inline slider cannot fit
                if !used_inline_slider {
                    let elapsed = self.current_elapsed();
                    let duration = self.current_duration();
                    let progress_pct = if duration > 0.0 { (elapsed / duration).clamp(0.0, 1.0) as f32 } else { 0.0 };
                    let bottom_bar_rect = Rect::from_min_max(
                        Pos2::new(bar_rect.left() + handle_w, bar_rect.bottom() - 2.5),
                        Pos2::new(bar_rect.right() - handle_w, bar_rect.bottom()),
                    );
                    ui.painter().rect_filled(bottom_bar_rect, Rounding::ZERO, c.card_stroke);
                    let fill_w = bottom_bar_rect.width() * progress_pct;
                    if fill_w > 0.0 {
                        let fill_rect = Rect::from_min_max(
                            bottom_bar_rect.min,
                            Pos2::new(bottom_bar_rect.left() + fill_w, bottom_bar_rect.bottom()),
                        );
                        ui.painter().rect_filled(fill_rect, Rounding::ZERO, c.accent);
                    }
                    let scrub_resp = ui.allocate_rect(bottom_bar_rect.expand2(Vec2::new(0.0, 3.0)), egui::Sense::click_and_drag());
                    if scrub_resp.dragged() || scrub_resp.clicked() {
                        if let Some(pos) = scrub_resp.interact_pointer_pos() {
                            let rel = (pos.x - bottom_bar_rect.left()).clamp(0.0, bottom_bar_rect.width());
                            let pct = (rel / bottom_bar_rect.width()) as f64;
                            let target = pct * if duration > 0.0 { duration } else { 1.0 };
                            self.seeking_val = Some(target);
                        }
                    }
                    if scrub_resp.drag_stopped() || scrub_resp.clicked() {
                        if let Some(target) = self.seeking_val.take() {
                            self.mpd.send(MpdCommand::SeekCur(target));
                        }
                    }
                }

                // Draggable space between Center Zone and Right Zone
                let bridge2_rect = Rect::from_min_max(
                    Pos2::new(center_x2 + 1.0, bar_rect.top() + 4.0),
                    Pos2::new(right_rect.left() - 1.0, bar_rect.bottom() - 4.0),
                );
                if bridge2_rect.width() > 2.0 {
                    let b2 = ui.allocate_rect(bridge2_rect, egui::Sense::click_and_drag());
                    if b2.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    if b2.drag_stopped() {
                        self.save_window_state();
                    }
                    if b2.secondary_clicked() {
                        open_context_menu = true;
                    }
                }

                // 3. RIGHT ZONE: Volume Slider & Speaker Mute (Window buttons moved to right-click menu)
                #[allow(deprecated)]
                ui.allocate_ui_at_rect(right_rect, |ui| {
                    ui.set_clip_rect(right_rect);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;

                        // Volume Percentage Display
                        let current_vol = self.status.volume.max(0) as u8;
                        let vol_lbl_resp = ui.label(
                            RichText::new(format!("{:2}%", current_vol))
                                .size(10.5)
                                .monospace()
                                .color(c.text_muted),
                        );

                        // Volume Slider (only shown when there is sufficient room)
                        let mut v_resp_opt = None;
                        if show_vol_slider {
                            let (v_resp, new_v) = paint_pill_slider(
                                ui,
                                current_vol as f64,
                                100.0,
                                Vec2::new(vol_slider_w, 11.0),
                                c.accent,
                            );
                            if v_resp.dragged() || v_resp.clicked() {
                                if let Some(v) = new_v {
                                    self.mpd.send(MpdCommand::SetVolume(v as u8));
                                }
                            }
                            v_resp_opt = Some(v_resp);
                        }

                        // Speaker Mute / Unmute Button
                        let is_muted = self.status.volume == 0;
                        let spk_resp = icon_button(
                            ui,
                            Vec2::new(22.0, 22.0),
                            is_muted,
                            if is_muted { "Unmute (M) • Scroll to adjust" } else { "Mute (M) • Scroll to adjust" },
                            move |p, c, s, color| paint_icon_speaker(p, c, s, color, is_muted),
                        );
                        if spk_resp.clicked() {
                            if is_muted {
                                let restore = if self.last_volume_before_mute > 0 { self.last_volume_before_mute } else { 25 };
                                self.mpd.send(MpdCommand::SetVolume(restore));
                            } else {
                                self.last_volume_before_mute = current_vol;
                                self.mpd.send(MpdCommand::SetVolume(0));
                            }
                        }

                        // MOUSE SCROLL TO ADJUST VOLUME
                        let vol_cluster_hovered = vol_lbl_resp.hovered()
                            || spk_resp.hovered()
                            || v_resp_opt.as_ref().map_or(false, |r| r.hovered());
                        if let Some(scrolled_vol) = handle_volume_scroll(ui, vol_cluster_hovered, current_vol) {
                            self.mpd.send(MpdCommand::SetVolume(scrolled_vol));
                        }
                    });
                });

                if open_context_menu {
                    let pos = ui
                        .input(|i| i.pointer.interact_pos().or(i.pointer.latest_pos()).or(i.pointer.hover_pos()))
                        .unwrap_or(bar_rect.center());
                    self.trigger_context_menu(ctx, 1, pos);
                }
            });
    }
}

// Helpers
fn themed_badge(ui: &mut egui::Ui, text: &str, highlight: bool, c: &crate::theme::ThemeColors) {
    let fill = if highlight { c.accent_subtle } else { c.bg_recessed };
    let border = if highlight { c.accent } else { c.border };
    let fg = if highlight { c.accent_hover } else { c.text_secondary };
    egui::Frame::none()
        .fill(fill)
        .rounding(Rounding::same(5.0))
        .stroke(Stroke::new(1.0_f32, border))
        .inner_margin(egui::Margin::symmetric(7.0, 2.5))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.0).monospace().color(fg));
        });
}

fn header_icon_badge(ui: &mut egui::Ui, tab: ActiveTab, c: &crate::theme::ThemeColors) {
    let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
    ui.painter().rect_filled(badge_rect, Rounding::same(6.0), c.accent_subtle);
    ui.painter().rect_stroke(badge_rect, Rounding::same(6.0), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(c.accent.r(), c.accent.g(), c.accent.b(), 80)));
    paint_sidebar_icon(ui.painter(), badge_rect.center(), tab, c.accent);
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
    let rounding = if side < 48.0 { 5.0 } else { 10.0 };

    // Outer subtle card frame
    ui.painter().rect_filled(rect, Rounding::same(rounding), Color32::from_rgb(16, 16, 20));
    ui.painter().rect_stroke(rect, Rounding::same(rounding), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)));

    // Vinyl dark record body
    ui.painter().circle_filled(center, r, Color32::from_rgb(11, 11, 14));
    ui.painter().circle_stroke(center, r, Stroke::new(1.0_f32, Color32::from_rgb(38, 38, 46)));

    if side >= 56.0 {
        let groove_ratios = [0.88, 0.78, 0.68, 0.58];
        for &ratio in &groove_ratios {
            ui.painter().circle_stroke(
                center,
                r * ratio,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 10)),
            );
        }
    }

    // Center label circle
    let label_r = r * 0.36;
    ui.painter().circle_filled(center, label_r, Color32::from_rgb(20, 32, 30));
    ui.painter().circle_stroke(center, label_r, Stroke::new(1.2_f32, Color32::from_rgb(16, 185, 129)));

    if side >= 80.0 {
        ui.painter().text(
            center - Vec2::new(0.0, 2.0),
            egui::Align2::CENTER_CENTER,
            "♪",
            egui::FontId::proportional((r * 0.22).max(10.0)),
            Color32::from_rgb(16, 185, 129),
        );
    }

    // Spindle hole
    let spindle_r = (r * 0.08).max(1.5);
    ui.painter().circle_filled(center, spindle_r, Color32::from_rgb(8, 8, 10));
}

fn paint_artist_avatar(ui: &mut egui::Ui, rect: Rect, name: &str) {
    let side = rect.width().min(rect.height());
    let center = rect.center();
    let r = side * 0.44;

    ui.painter().rect_filled(rect, Rounding::same(10.0), Color32::from_rgb(16, 16, 20));
    ui.painter().rect_stroke(rect, Rounding::same(10.0), Stroke::new(1.0_f32, Color32::from_rgb(36, 36, 44)));

    ui.painter().circle_filled(center, r, Color32::from_rgb(22, 22, 28));
    ui.painter().circle_stroke(center, r, Stroke::new(1.5_f32, Color32::from_rgb(56, 62, 74)));

    let initials: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let label = if initials.is_empty() { "♪".to_string() } else { initials };

    ui.painter().text(
        center,
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::monospace((r * 0.50).max(11.0)),
        Color32::from_rgb(228, 228, 231),
    );
}

fn paint_sidebar_icon(painter: &egui::Painter, c: Pos2, tab: ActiveTab, color: Color32) {
    let stroke = Stroke::new(1.4_f32, color);
    match tab {
        ActiveTab::NowPlayingQueue => {
            // Crisp musical note
            painter.circle_filled(c + Vec2::new(-2.8, 3.2), 2.3, color);
            painter.vline(c.x - 0.8, (c.y - 5.2)..=(c.y + 3.2), stroke);
            painter.line_segment([c + Vec2::new(-0.8, -5.2), c + Vec2::new(4.2, -3.4)], stroke);
            painter.line_segment([c + Vec2::new(-0.8, -2.8), c + Vec2::new(4.2, -1.0)], stroke);
        }
        ActiveTab::Artists => {
            // Crisp user silhouette
            painter.circle_stroke(c + Vec2::new(0.0, -2.5), 2.6, stroke);
            let arc_pts = [
                c + Vec2::new(-4.8, 5.2),
                c + Vec2::new(-3.2, 2.5),
                c + Vec2::new(0.0, 1.8),
                c + Vec2::new(3.2, 2.5),
                c + Vec2::new(4.8, 5.2),
            ];
            for w in arc_pts.windows(2) {
                painter.line_segment([w[0], w[1]], stroke);
            }
        }
        ActiveTab::Albums => {
            // Vinyl disc outline + spindle
            painter.circle_stroke(c, 5.6, stroke);
            painter.circle_stroke(c, 1.8, stroke);
        }
        ActiveTab::Folders => {
            // Geometric folder
            let body = Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(11.6, 7.6));
            painter.rect_stroke(body, Rounding::same(1.5), stroke);
            painter.line_segment([c + Vec2::new(-5.8, -2.8), c + Vec2::new(-5.8, -4.4)], stroke);
            painter.line_segment([c + Vec2::new(-5.8, -4.4), c + Vec2::new(-1.5, -4.4)], stroke);
            painter.line_segment([c + Vec2::new(-1.5, -4.4), c + Vec2::new(0.0, -2.8)], stroke);
        }
        ActiveTab::Playlists => {
            // Queue / playlist lines with accent play triangle
            painter.hline((c.x - 5.2)..=(c.x + 5.2), c.y - 3.6, stroke);
            painter.hline((c.x - 5.2)..=(c.x + 5.2), c.y, stroke);
            painter.hline((c.x - 5.2)..=(c.x + 1.0), c.y + 3.6, stroke);
            painter.add(egui::Shape::convex_polygon(
                vec![c + Vec2::new(2.8, 1.6), c + Vec2::new(2.8, 5.6), c + Vec2::new(6.0, 3.6)],
                color,
                Stroke::NONE,
            ));
        }
        ActiveTab::Search => {
            let glass_c = c + Vec2::new(-1.4, -1.4);
            painter.circle_stroke(glass_c, 3.8, stroke);
            painter.line_segment([glass_c + Vec2::new(2.7, 2.7), c + Vec2::new(5.4, 5.4)], stroke);
        }
        ActiveTab::Outputs => {
            // Equalizer sliders
            painter.vline(c.x - 3.6, (c.y - 5.0)..=(c.y + 5.0), Stroke::new(1.2_f32, color));
            painter.circle_filled(c + Vec2::new(-3.6, -1.5), 2.1, color);
            painter.vline(c.x, (c.y - 5.0)..=(c.y + 5.0), Stroke::new(1.2_f32, color));
            painter.circle_filled(c + Vec2::new(0.0, 2.2), 2.1, color);
            painter.vline(c.x + 3.6, (c.y - 5.0)..=(c.y + 5.0), Stroke::new(1.2_f32, color));
            painter.circle_filled(c + Vec2::new(3.6, -0.4), 2.1, color);
        }
        ActiveTab::StatsConsole => {
            // Dev terminal chevron >_
            painter.line_segment([c + Vec2::new(-5.0, -3.6), c + Vec2::new(-1.2, 0.0)], stroke);
            painter.line_segment([c + Vec2::new(-1.2, 0.0), c + Vec2::new(-5.0, 3.6)], stroke);
            painter.hline((c.x + 0.5)..=(c.x + 5.2), c.y + 3.4, stroke);
        }
    }
}

fn paint_icon_search(painter: &egui::Painter, c: Pos2, color: Color32) {
    let stroke = Stroke::new(1.4_f32, color);
    let glass_c = c + Vec2::new(-1.2, -1.2);
    painter.circle_stroke(glass_c, 3.8, stroke);
    painter.line_segment([glass_c + Vec2::new(2.7, 2.7), c + Vec2::new(5.2, 5.2)], stroke);
}

fn icon_button(
    ui: &mut egui::Ui,
    size: Vec2,
    active: bool,
    tooltip: &str,
    paint: impl FnOnce(&egui::Painter, Pos2, f32, Color32),
) -> egui::Response {
    let accent = ui.ctx().style().visuals.selection.stroke.color;
    let accent = if accent == Color32::TRANSPARENT { Color32::from_rgb(16, 185, 129) } else { accent };
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let is_hovered = resp.hovered();
    let is_down = resp.is_pointer_button_down_on();

    let bg_color = if is_down {
        Color32::from_rgba_unmultiplied(255, 255, 255, 22)
    } else if is_hovered {
        Color32::from_rgba_unmultiplied(255, 255, 255, 12)
    } else {
        Color32::TRANSPARENT
    };

    ui.painter().rect_filled(rect, Rounding::same(6.0), bg_color);

    let fg_color = if active {
        accent
    } else if is_hovered {
        Color32::WHITE
    } else {
        Color32::from_rgb(161, 161, 170)
    };

    let icon_size = size.x.min(size.y) * 0.52;
    paint(ui.painter(), rect.center(), icon_size, fg_color);

    if active {
        let dot_pos = Pos2::new(rect.center().x, rect.bottom() - 2.5);
        ui.painter().circle_filled(dot_pos, 1.5, accent);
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
        Color32::from_rgba_unmultiplied(255, 255, 255, 24)
    } else if is_hovered {
        Color32::from_rgba_unmultiplied(255, 255, 255, 14)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 6)
    };

    let border = if is_hovered {
        Color32::from_rgba_unmultiplied(255, 255, 255, 45)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 18)
    };

    ui.painter().rect_filled(rect, Rounding::same(6.0), bg);
    ui.painter().rect_stroke(rect, Rounding::same(6.0), Stroke::new(1.0_f32, border));

    let fg = if is_hovered { Color32::WHITE } else { Color32::from_rgb(180, 180, 192) };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(11.0), fg);

    resp.on_hover_text(tooltip)
}

fn themed_pill_button(
    ui: &mut egui::Ui,
    text: &str,
    size: Vec2,
    tooltip: &str,
    c: &crate::theme::ThemeColors,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let is_hovered = resp.hovered();
    let is_down = resp.is_pointer_button_down_on();

    let bg = if is_down {
        c.bg_elevated
    } else if is_hovered {
        c.bg_elevated
    } else {
        c.bg_recessed
    };
    let border = if is_hovered { c.accent } else { c.card_stroke };
    let fg = if is_hovered { c.text_primary } else { c.text_secondary };

    ui.painter().rect_filled(rect, Rounding::same(6.0), bg);
    ui.painter().rect_stroke(rect, Rounding::same(6.0), Stroke::new(1.0_f32, border));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(11.0), fg);

    resp.on_hover_text(tooltip)
}

fn accent_pill_button(
    ui: &mut egui::Ui,
    text: &str,
    size: Vec2,
    tooltip: &str,
    c: &crate::theme::ThemeColors,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let is_hovered = resp.hovered();
    let is_down = resp.is_pointer_button_down_on();

    let bg = if is_down || is_hovered { c.accent } else { c.accent_subtle };
    let fg = if is_down || is_hovered { Color32::BLACK } else { c.accent_hover };

    ui.painter().rect_filled(rect, Rounding::same(6.0), bg);
    ui.painter().rect_stroke(rect, Rounding::same(6.0), Stroke::new(1.0_f32, c.accent));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(11.5), fg);

    resp.on_hover_text(tooltip)
}

fn sidebar_item(
    ui: &mut egui::Ui,
    current_tab: &mut ActiveTab,
    tab: ActiveTab,
    title: &str,
    badge: Option<String>,
    c: &crate::theme::ThemeColors,
) {
    let desired_size = Vec2::new(ui.available_width(), 34.0);
    let (rect, resp) = ui.allocate_exact_size(desired_size, egui::Sense::click());
    let is_selected = *current_tab == tab;

    if is_selected || resp.hovered() {
        let bg = if is_selected {
            c.accent_subtle
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 8)
        };
        ui.painter().rect_filled(rect, Rounding::same(7.0), bg);
        if is_selected {
            ui.painter().rect_stroke(
                rect,
                Rounding::same(7.0),
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(c.accent.r(), c.accent.g(), c.accent.b(), 80)),
            );
        }
    }

    if is_selected {
        let bar = Rect::from_min_max(
            Pos2::new(rect.left() + 3.0, rect.top() + 8.0),
            Pos2::new(rect.left() + 5.5, rect.bottom() - 8.0),
        );
        ui.painter().rect_filled(bar, Rounding::same(1.2), c.accent);
    }

    let icon_color = if is_selected {
        c.accent
    } else if resp.hovered() {
        c.text_primary
    } else {
        c.text_muted
    };
    paint_sidebar_icon(ui.painter(), Pos2::new(rect.left() + 18.0, rect.center().y), tab, icon_color);

    let text_color = if is_selected {
        c.text_primary
    } else if resp.hovered() {
        c.text_primary
    } else {
        c.text_secondary
    };

    let badge_w = badge.as_ref().map(|b| (b.len() as f32 * 6.5 + 12.0).max(24.0)).unwrap_or(0.0);
    let max_text_x = if badge_w > 0.0 { rect.right() - badge_w - 10.0 } else { rect.right() - 8.0 };
    let text_clip = Rect::from_min_max(rect.min, Pos2::new(max_text_x, rect.max.y));
    let painter = ui.painter().with_clip_rect(text_clip);
    painter.text(
        Pos2::new(rect.left() + 34.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(12.5),
        text_color,
    );

    if let Some(count) = badge {
        let badge_bg = if is_selected { c.accent } else { c.bg_recessed };
        let badge_fg = if is_selected { Color32::BLACK } else { c.text_muted };
        let badge_rect = Rect::from_center_size(
            Pos2::new(rect.right() - badge_w * 0.5 - 6.0, rect.center().y),
            Vec2::new(badge_w, 18.0),
        );
        ui.painter().rect_filled(badge_rect, Rounding::same(5.0), badge_bg);
        if !is_selected {
            ui.painter().rect_stroke(badge_rect, Rounding::same(5.0), Stroke::new(1.0_f32, c.border));
        }
        ui.painter().text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            count,
            egui::FontId::monospace(10.0),
            badge_fg,
        );
    }

    if resp.clicked() {
        *current_tab = tab;
    }
    ui.add_space(2.0);
}

fn sidebar_icon_item(
    ui: &mut egui::Ui,
    current_tab: &mut ActiveTab,
    tab: ActiveTab,
    title: &str,
    badge: Option<String>,
    c: &crate::theme::ThemeColors,
) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(38.0, 36.0), egui::Sense::click());
    let is_selected = *current_tab == tab;
    let is_hov = resp.hovered();

    if is_selected {
        ui.painter().rect_filled(rect, Rounding::same(7.0), c.accent_subtle);
        ui.painter().rect_stroke(rect, Rounding::same(7.0), Stroke::new(1.0_f32, c.accent));
        let bar = Rect::from_min_max(Pos2::new(rect.left() + 2.0, rect.top() + 9.0), Pos2::new(rect.left() + 4.5, rect.bottom() - 9.0));
        ui.painter().rect_filled(bar, Rounding::same(1.2), c.accent);
    } else if is_hov {
        ui.painter().rect_filled(rect, Rounding::same(7.0), Color32::from_rgba_unmultiplied(255, 255, 255, 10));
    }

    let glyph_color = if is_selected { c.accent } else if is_hov { c.text_primary } else { c.text_secondary };
    paint_sidebar_icon(ui.painter(), rect.center(), tab, glyph_color);

    let tip = if let Some(b) = badge {
        format!("{} ({})", title, b)
    } else {
        title.to_string()
    };
    let resp = resp.on_hover_text(tip);

    if resp.clicked() {
        *current_tab = tab;
    }
}

fn handle_volume_scroll(ui: &egui::Ui, is_hovered: bool, current_vol: u8) -> Option<u8> {
    if !is_hovered {
        return None;
    }
    let scroll_y = ui.input(|i| {
        if i.raw_scroll_delta.y.abs() > 0.001 {
            i.raw_scroll_delta.y
        } else {
            i.smooth_scroll_delta.y
        }
    });
    if scroll_y != 0.0 {
        let step = if scroll_y.abs() >= 20.0 {
            let notches = (scroll_y / 50.0).round();
            if notches == 0.0 {
                if scroll_y > 0.0 { 2 } else { -2 }
            } else {
                (notches as i32) * 2
            }
        } else if scroll_y > 0.0 {
            2
        } else {
            -2
        };
        let new_vol = (current_vol as i32 + step).clamp(0, 100) as u8;
        if new_vol != current_vol {
            return Some(new_vol);
        }
    }
    None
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

fn paint_icon_replay_10(painter: &egui::Painter, c: Pos2, s: f32, color: Color32) {
    let r = s * 0.44;
    let stroke = Stroke::new(1.3_f32, color);
    let mut points = Vec::with_capacity(16);
    let start_angle = -0.3_f32;
    let end_angle = 3.9_f32;
    let steps = 14;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let angle = start_angle + (end_angle - start_angle) * t;
        let pt = Pos2::new(c.x + r * angle.cos(), c.y - 0.5 + r * angle.sin());
        points.push(pt);
    }
    for i in 0..points.len() - 1 {
        painter.line_segment([points[i], points[i + 1]], stroke);
    }
    // Arrowhead pointing counter-clockwise
    let tip = points[0];
    let arrow_p1 = tip + Vec2::new(3.5, -0.5);
    let arrow_p2 = tip + Vec2::new(1.0, 3.5);
    painter.line_segment([tip, arrow_p1], stroke);
    painter.line_segment([tip, arrow_p2], stroke);

    // Number "10"
    painter.text(
        Pos2::new(c.x, c.y + 0.5),
        egui::Align2::CENTER_CENTER,
        "10",
        egui::FontId::proportional(s * 0.38),
        color,
    );
}

fn paint_icon_forward_10(painter: &egui::Painter, c: Pos2, s: f32, color: Color32) {
    let r = s * 0.44;
    let stroke = Stroke::new(1.3_f32, color);
    let mut points = Vec::with_capacity(16);
    let start_angle = std::f32::consts::PI + 0.3;
    let end_angle = -0.7_f32;
    let steps = 14;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let angle = start_angle + (end_angle - start_angle) * t;
        let pt = Pos2::new(c.x + r * angle.cos(), c.y - 0.5 + r * angle.sin());
        points.push(pt);
    }
    for i in 0..points.len() - 1 {
        painter.line_segment([points[i], points[i + 1]], stroke);
    }
    // Arrowhead pointing clockwise
    let tip = points[0];
    let arrow_p1 = tip + Vec2::new(-3.5, -0.5);
    let arrow_p2 = tip + Vec2::new(-1.0, 3.5);
    painter.line_segment([tip, arrow_p1], stroke);
    painter.line_segment([tip, arrow_p2], stroke);

    // Number "10"
    painter.text(
        Pos2::new(c.x, c.y + 0.5),
        egui::Align2::CENTER_CENTER,
        "10",
        egui::FontId::proportional(s * 0.38),
        color,
    );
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

fn render_metric_card(ui: &mut egui::Ui, width: f32, title: &str, value: &str, accent: Color32, c: &crate::theme::ThemeColors) {
    egui::Frame::none()
        .fill(c.bg_recessed)
        .rounding(Rounding::same(8.0))
        .stroke(Stroke::new(1.0_f32, c.border))
        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
        .show(ui, |ui| {
            let inner_w = (width - 24.0).max(20.0);
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            ui.label(RichText::new(title).size(9.5).monospace().strong().color(c.text_muted));
            ui.add_space(4.0);
            let val_size = if inner_w < 80.0 || value.len() > 7 { 16.0 } else { 19.0 };
            ui.label(RichText::new(value).size(val_size).monospace().strong().color(accent));
        });
}

fn format_epoch_timestamp(epoch: u64) -> String {
    if epoch == 0 {
        return "Never".to_string();
    }
    let secs = epoch;
    let days = secs / 86400;
    let day_secs = secs % 86400;
    let hours = day_secs / 3600;
    let mins = (day_secs % 3600) / 60;
    let z = days as i64 + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1024 + doe / 1461 - doe / 142401) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02} {:02}:{:02} UTC", y, m, d, hours, mins)
}

fn format_duration_human(secs: u64) -> String {
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{}d {}h {}m", days, hours, mins)
    } else if hours > 0 {
        format!("{}h {}m", hours, mins)
    } else {
        format!("{}m", mins)
    }
}

fn render_styled_stat_row(ui: &mut egui::Ui, label: &str, value: &str, c: &crate::theme::ThemeColors) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).color(c.text_secondary));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).monospace().size(12.0).strong().color(c.text_primary));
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
