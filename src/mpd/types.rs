use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayState {
    Play,
    Pause,
    Stop,
}

impl Default for PlayState {
    fn default() -> Self {
        PlayState::Stop
    }
}

impl fmt::Display for PlayState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlayState::Play => write!(f, "Playing"),
            PlayState::Pause => write!(f, "Paused"),
            PlayState::Stop => write!(f, "Stopped"),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct MpdStatus {
    pub volume: i32, // -1 if unknown / disabled
    pub repeat: bool,
    pub random: bool,
    pub single: bool,
    pub consume: bool,
    pub playlist_version: u32,
    pub playlist_length: u32,
    pub state: PlayState,
    pub song: Option<u32>,
    pub song_id: Option<u32>,
    pub next_song: Option<u32>,
    pub next_song_id: Option<u32>,
    pub elapsed: f64,
    pub duration: f64,
    pub bitrate: u32,
    pub audio_format: String, // e.g. "44100:16:2"
    pub mixrampdb: f32,
    pub crossfade: u32,
    pub replay_gain_mode: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MpdSong {
    pub id: u32,
    pub pos: u32,
    pub file: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub date: String,
    pub track: String,
    pub genre: String,
    pub duration: f64,
    pub audio_format: String,
}

impl MpdSong {
    pub fn display_title(&self) -> &str {
        if !self.title.is_empty() {
            &self.title
        } else if !self.file.is_empty() {
            self.file.rsplit('/').next().unwrap_or(&self.file)
        } else {
            "Unknown Title"
        }
    }

    pub fn display_artist(&self) -> &str {
        if !self.artist.is_empty() {
            &self.artist
        } else if !self.album_artist.is_empty() {
            &self.album_artist
        } else {
            "Unknown Artist"
        }
    }

    pub fn display_album(&self) -> &str {
        if !self.album.is_empty() {
            &self.album
        } else {
            "Unknown Album"
        }
    }

    pub fn format_duration(&self) -> String {
        format_time(self.duration)
    }
}

pub fn format_time(seconds: f64) -> String {
    if seconds <= 0.0 || seconds.is_nan() {
        return "00:00".to_string();
    }
    let total_secs = seconds.round() as u64;
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;

    if hours > 0 {
        format!("{:02}:{:02}:{:02}", hours, mins, secs)
    } else {
        format!("{:02}:{:02}", mins, secs)
    }
}

#[derive(Debug, Clone)]
pub struct MpdOutput {
    pub id: u32,
    pub name: String,
    pub plugin: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default)]
pub struct MpdStats {
    pub artists: u32,
    pub albums: u32,
    pub songs: u32,
    pub uptime: u64,
    pub playtime: u64,
    pub db_playtime: u64,
    pub db_update: u64,
}

#[derive(Debug, Clone)]
pub enum MpdDirectoryEntry {
    Directory(String),
    File(MpdSong),
    Playlist(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionStatus {
    Disconnected,
    Connecting(String),
    Connected { version: String, address: String },
    Error(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AlbumCardData {
    pub name: String,
    pub artist: String,
    pub year: String,
    pub genre: String,
    pub track_count: u32,
    pub total_duration: f64,
    pub sample_file: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ArtistCardData {
    pub name: String,
    pub album_count: u32,
    pub track_count: u32,
    pub sample_file: String,
}

