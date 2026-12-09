use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use super::parser::*;
use super::types::*;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum MpdCommand {
    Connect { address: String, password: Option<String> },
    Disconnect,
    Play,
    Pause,
    TogglePause,
    Stop,
    Next,
    Previous,
    SeekCur(f64),
    SeekPos(u32, f64),
    SetVolume(u8),
    ToggleRandom(bool),
    ToggleRepeat(bool),
    ToggleSingle(bool),
    ToggleConsume(bool),
    PlayId(u32),
    DeleteId(u32),
    MoveId { id: u32, to_pos: u32 },
    ClearQueue,
    ShuffleQueue,
    Add(String),
    AddNext(String),
    FetchQueue,
    FetchOutputs,
    ToggleOutput(u32, bool),
    FetchStats,
    FetchAlbumArt(String),
    ListArtists,
    ListAllAlbums,
    ListAlbums(String),
    ListAlbumTracks(String),
    ListPlaylists,
    LoadPlaylist(String),
    SavePlaylist(String),
    DeletePlaylist(String),
    SetCrossfade(u32),
    SetReplayGain(String),
    ListDirectory(String),
    Search(String),
    UpdateDb,
    SendRaw(String),
    PlayAll,
    PlayArtist(String),
    AddArtist(String),
    PlayAlbum(String),
    AddAlbum(String),
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum MpdEvent {
    ConnectionChanged(ConnectionStatus),
    StatusUpdated(MpdStatus),
    CurrentSongUpdated(Option<MpdSong>),
    AlbumArtLoaded { file: String, width: usize, height: usize, rgba: Vec<u8> },
    AlbumArtFailed { file: String },
    QueueUpdated(Vec<MpdSong>),
    ArtistsLoaded(Vec<ArtistCardData>),
    AllAlbumsLoaded(Vec<AlbumCardData>),
    AlbumsLoaded { artist: String, albums: Vec<String> },
    AlbumTracksLoaded { album: String, tracks: Vec<MpdSong> },
    PlaylistsLoaded(Vec<String>),
    OutputsUpdated(Vec<MpdOutput>),
    StatsUpdated(MpdStats),
    DirectoryListed { path: String, entries: Vec<MpdDirectoryEntry> },
    SearchResults { results: Vec<MpdSong> },
    RawResponse { command: String, response: Result<String, String> },
    Notification(String),
}

pub struct MpdHandle {
    cmd_tx: Sender<MpdCommand>,
    event_rx: Receiver<MpdEvent>,
}

impl MpdHandle {
    pub fn new() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();

        thread::Builder::new()
            .name("mpd-worker".to_string())
            .spawn(move || {
                run_mpd_worker(cmd_rx, event_tx);
            })
            .expect("Failed to spawn mpd worker thread");

        Self { cmd_tx, event_rx }
    }

    pub fn send(&self, cmd: MpdCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn try_recv(&self) -> Option<MpdEvent> {
        self.event_rx.try_recv().ok()
    }
}

struct MpdConnection {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    address: String,
    version: String,
}

impl MpdConnection {
    fn connect(address: &str, password: Option<&str>) -> Result<Self, String> {
        let addr = if address.contains(':') {
            address.to_string()
        } else {
            format!("{}:6600", address)
        };

        let socket_addrs: Vec<SocketAddr> = addr
            .to_socket_addrs()
            .map_err(|e| format!("Invalid address '{}': {}", addr, e))?
            .collect();

        if socket_addrs.is_empty() {
            return Err("Could not resolve address".to_string());
        }

        let stream = TcpStream::connect_timeout(&socket_addrs[0], Duration::from_secs(4))
            .map_err(|e| format!("Connection failed: {}", e))?;

        stream
            .set_read_timeout(Some(Duration::from_secs(8)))
            .map_err(|e| e.to_string())?;
        stream
            .set_write_timeout(Some(Duration::from_secs(8)))
            .map_err(|e| e.to_string())?;

        let read_stream = stream.try_clone().map_err(|e| e.to_string())?;
        let mut reader = BufReader::new(read_stream);

        // Read greeting
        let mut greeting = String::new();
        reader
            .read_line(&mut greeting)
            .map_err(|e| format!("Failed to read MPD greeting: {}", e))?;

        let greeting = greeting.trim();
        if !greeting.starts_with("OK MPD ") {
            return Err(format!("Unexpected server greeting: {}", greeting));
        }

        let version = greeting.trim_start_matches("OK MPD ").trim().to_string();

        let mut conn = Self {
            reader,
            writer: stream,
            address: addr,
            version,
        };

        if let Some(pass) = password {
            if !pass.is_empty() {
                conn.execute_simple(&format!("password \"{}\"", escape_str(pass)))?;
            }
        }

        Ok(conn)
    }

    fn execute_command(&mut self, cmd: &str) -> Result<Vec<String>, String> {
        let cmd_formatted = format!("{}\n", cmd.trim());
        self.writer
            .write_all(cmd_formatted.as_bytes())
            .map_err(|e| format!("Write failed: {}", e))?;
        self.writer.flush().map_err(|e| format!("Flush failed: {}", e))?;

        let mut lines = Vec::new();
        let mut line_buf = String::new();

        loop {
            line_buf.clear();
            let bytes_read = self
                .reader
                .read_line(&mut line_buf)
                .map_err(|e| format!("Read failed: {}", e))?;

            if bytes_read == 0 {
                return Err("Connection closed by server".to_string());
            }

            let trimmed = line_buf.trim_end_matches(&['\r', '\n'][..]);
            if trimmed == "OK" {
                break;
            } else if trimmed.starts_with("ACK") {
                return Err(trimmed.to_string());
            } else {
                lines.push(trimmed.to_string());
            }
        }

        Ok(lines)
    }

    fn execute_simple(&mut self, cmd: &str) -> Result<(), String> {
        self.execute_command(cmd)?;
        Ok(())
    }

    fn fetch_art_chunks(&mut self, cmd_name: &str, uri: &str) -> Option<Vec<u8>> {
        let mut offset = 0usize;
        let mut total_size = 0usize;
        let mut image_bytes = Vec::new();

        loop {
            let cmd = format!("{} \"{}\" {}\n", cmd_name, escape_str(uri), offset);
            if self.writer.write_all(cmd.as_bytes()).is_err() || self.writer.flush().is_err() {
                return None;
            }

            let mut chunk_size = 0usize;
            let mut got_binary = false;
            let mut line = String::new();

            loop {
                line.clear();
                if self.reader.read_line(&mut line).unwrap_or(0) == 0 {
                    return None;
                }
                let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
                if trimmed.starts_with("ACK") {
                    return None;
                }
                if trimmed == "OK" {
                    break;
                }
                if let Some((k, v)) = split_kv(trimmed) {
                    if k == "size" {
                        total_size = v.parse().unwrap_or(0);
                    } else if k == "binary" {
                        chunk_size = v.parse().unwrap_or(0);
                        got_binary = true;
                        break;
                    }
                }
            }

            if !got_binary || chunk_size == 0 {
                break;
            }

            let mut chunk = vec![0u8; chunk_size];
            if self.reader.read_exact(&mut chunk).is_err() {
                return None;
            }
            image_bytes.extend_from_slice(&chunk);
            offset += chunk_size;

            // Consume trailing newline and OK
            line.clear();
            let _ = self.reader.read_line(&mut line);
            line.clear();
            let _ = self.reader.read_line(&mut line);

            if total_size > 0 && offset >= total_size {
                break;
            }
        }

        if image_bytes.is_empty() {
            None
        } else {
            Some(image_bytes)
        }
    }

    fn get_album_art(&mut self, uri: &str) -> Option<Vec<u8>> {
        // Try albumart first, then fallback to readpicture
        if let Some(data) = self.fetch_art_chunks("albumart", uri) {
            Some(data)
        } else {
            self.fetch_art_chunks("readpicture", uri)
        }
    }
}

fn escape_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn cache_art_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("cache").join("art");
            if p.exists() {
                return p;
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        let p_proj = PathBuf::from("D:\\Programming\\mpd-controller\\cache\\art");
        if p_proj.exists() {
            return p_proj;
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(cache_home) = std::env::var("XDG_CACHE_HOME") {
            let p = PathBuf::from(cache_home).join("mpd-controller").join("art");
            let _ = std::fs::create_dir_all(&p);
            return p;
        } else if let Ok(home) = std::env::var("HOME") {
            let p = PathBuf::from(home).join(".cache").join("mpd-controller").join("art");
            let _ = std::fs::create_dir_all(&p);
            return p;
        }
    }
    let p = PathBuf::from("cache").join("art");
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn hash_art_file(file: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in file.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}.jpg", hash)
}

fn handle_fetch_art(conn: &mut MpdConnection, uri: &str, event_tx: &Sender<MpdEvent>) {
    let cache_dir = cache_art_dir();
    let cache_file = cache_dir.join(hash_art_file(uri));

    // 1. Check disk cache first
    if cache_file.exists() {
        if let Ok(bytes) = std::fs::read(&cache_file) {
            if let Ok(img) = image::load_from_memory(&bytes) {
                let rgba = img.to_rgba8();
                let width = rgba.width() as usize;
                let height = rgba.height() as usize;
                let _ = event_tx.send(MpdEvent::AlbumArtLoaded {
                    file: uri.to_string(),
                    width,
                    height,
                    rgba: rgba.into_raw(),
                });
                return;
            }
        }
    }

    // 2. Fetch from MPD server
    if let Some(bytes) = conn.get_album_art(uri) {
        if let Ok(img) = image::load_from_memory(&bytes) {
            let thumb = img.thumbnail(320, 320);
            let rgba = thumb.to_rgba8();
            let width = rgba.width() as usize;
            let height = rgba.height() as usize;

            // Save downscaled thumbnail to disk cache
            let _ = thumb.save(&cache_file);

            let _ = event_tx.send(MpdEvent::AlbumArtLoaded {
                file: uri.to_string(),
                width,
                height,
                rgba: rgba.into_raw(),
            });
            return;
        }
    }

    let _ = event_tx.send(MpdEvent::AlbumArtFailed {
        file: uri.to_string(),
    });
}

fn fetch_all_library_items(conn: &mut MpdConnection, event_tx: &Sender<MpdEvent>) {
    if let Ok(lines) = conn.execute_command("search \"(file != '')\"") {
        let songs = parse_songs(&lines);
        let mut albums_map: BTreeMap<String, AlbumCardData> = BTreeMap::new();
        let mut artists_map: BTreeMap<String, (HashSet<String>, u32, String)> = BTreeMap::new();

        for song in &songs {
            let album_name = if !song.album.is_empty() {
                song.album.clone()
            } else {
                "Unknown Album".to_string()
            };

            let album_artist = if !song.album_artist.is_empty() {
                song.album_artist.clone()
            } else {
                song.display_artist().to_string()
            };
            let track_artist = song.display_artist().to_string();

            let entry = albums_map.entry(album_name.clone()).or_insert_with(|| AlbumCardData {
                name: album_name.clone(),
                artist: album_artist.clone(),
                year: song.date.clone(),
                genre: song.genre.clone(),
                track_count: 0,
                total_duration: 0.0,
                sample_file: song.file.clone(),
            });
            if !song.album_artist.is_empty() && entry.artist != song.album_artist {
                entry.artist = song.album_artist.clone();
            }
            entry.track_count += 1;
            entry.total_duration += song.duration;
            if entry.sample_file.is_empty() && !song.file.is_empty() {
                entry.sample_file = song.file.clone();
            }
            if entry.year.is_empty() && !song.date.is_empty() {
                entry.year = song.date.clone();
            }
            if entry.genre.is_empty() && !song.genre.is_empty() {
                entry.genre = song.genre.clone();
            }

            let art_entry = artists_map.entry(track_artist.clone()).or_insert_with(|| {
                (HashSet::new(), 0, song.file.clone())
            });
            art_entry.0.insert(album_name);
            art_entry.1 += 1;
            if art_entry.2.is_empty() && !song.file.is_empty() {
                art_entry.2 = song.file.clone();
            }
        }

        let mut albums: Vec<AlbumCardData> = albums_map.into_values().collect();
        albums.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        let _ = event_tx.send(MpdEvent::AllAlbumsLoaded(albums));

        let mut artists: Vec<ArtistCardData> = artists_map.into_iter().map(|(name, (albs, tracks, sample))| {
            ArtistCardData {
                name,
                album_count: albs.len() as u32,
                track_count: tracks,
                sample_file: sample,
            }
        }).collect();
        artists.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        let _ = event_tx.send(MpdEvent::ArtistsLoaded(artists));
    }
}


fn run_mpd_worker(cmd_rx: Receiver<MpdCommand>, event_tx: Sender<MpdEvent>) {
    let mut conn: Option<MpdConnection> = None;
    let mut last_status_poll = Instant::now();
    let mut last_playlist_version = 0u32;
    let mut last_song_id: Option<u32> = None;
    let mut last_song_file = String::new();
    let mut last_state = PlayState::Stop;
    let mut auto_connect_target: Option<(String, Option<String>)> = None;
    let mut last_reconnect_attempt = Instant::now();

    loop {
        // Handle incoming commands
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                MpdCommand::Connect { address, password } => {
                    auto_connect_target = Some((address.clone(), password.clone()));
                    let _ = event_tx.send(MpdEvent::ConnectionChanged(ConnectionStatus::Connecting(
                        address.clone(),
                    )));

                    match MpdConnection::connect(&address, password.as_deref()) {
                        Ok(new_conn) => {
                            let _ = event_tx.send(MpdEvent::ConnectionChanged(
                                ConnectionStatus::Connected {
                                    version: new_conn.version.clone(),
                                    address: new_conn.address.clone(),
                                },
                            ));
                            let _ = event_tx.send(MpdEvent::Notification(format!(
                                "Connected to MPD {} ({})",
                                new_conn.version, new_conn.address
                            )));
                            conn = Some(new_conn);
                            last_playlist_version = 0;
                            last_song_id = None;
                            last_song_file.clear();
                            refresh_all(&mut conn, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                        }
                        Err(e) => {
                            conn = None;
                            let _ = event_tx.send(MpdEvent::ConnectionChanged(
                                ConnectionStatus::Error(e.clone()),
                            ));
                            let _ = event_tx.send(MpdEvent::Notification(format!("Connect error: {}", e)));
                        }
                    }
                }
                MpdCommand::Disconnect => {
                    auto_connect_target = None;
                    if let Some(mut c) = conn.take() {
                        let _ = c.execute_simple("close");
                    }
                    let _ = event_tx.send(MpdEvent::ConnectionChanged(
                        ConnectionStatus::Disconnected,
                    ));
                    let _ = event_tx.send(MpdEvent::Notification("Disconnected".to_string()));
                }
                MpdCommand::Play => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple("play");
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::Pause => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple("pause 1");
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::TogglePause => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple("pause");
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::Stop => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple("stop");
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::Next => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple("next");
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::Previous => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple("previous");
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::SeekCur(pos) => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple(&format!("seekcur {:.2}", pos.max(0.0)));
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::SeekPos(pos, time) => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple(&format!("seek {} {:.2}", pos, time.max(0.0)));
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::SetVolume(vol) => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple(&format!("setvol {}", vol.min(100)));
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::ToggleRandom(state) => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple(&format!("random {}", if state { 1 } else { 0 }));
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::ToggleRepeat(state) => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple(&format!("repeat {}", if state { 1 } else { 0 }));
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::ToggleSingle(state) => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple(&format!("single {}", if state { 1 } else { 0 }));
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::ToggleConsume(state) => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple(&format!("consume {}", if state { 1 } else { 0 }));
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::PlayId(id) => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple(&format!("playid {}", id));
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::DeleteId(id) => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple(&format!("deleteid {}", id));
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::MoveId { id, to_pos } => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple(&format!("moveid {} {}", id, to_pos));
                        fetch_queue(c, &event_tx);
                    }
                }
                MpdCommand::ClearQueue => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple("clear");
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::ShuffleQueue => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple("shuffle");
                        fetch_queue(c, &event_tx);
                    }
                }
                MpdCommand::Add(uri) => {
                    if let Some(ref mut c) = conn {
                        match c.execute_simple(&format!("add \"{}\"", escape_str(&uri))) {
                            Ok(_) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Added to queue: {}", uri)));
                                poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                            }
                            Err(e) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Add error: {}", e)));
                            }
                        }
                    }
                }
                MpdCommand::AddNext(uri) => {
                    if let Some(ref mut c) = conn {
                        let next_pos = if let Ok(lines) = c.execute_command("status") {
                            let s = parse_status(&lines);
                            s.song.map(|p| p + 1).unwrap_or(0)
                        } else {
                            0
                        };
                        match c.execute_simple(&format!("addid \"{}\" {}", escape_str(&uri), next_pos)) {
                            Ok(_) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Queued next: {}", uri)));
                                poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                            }
                            Err(e) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("AddNext error: {}", e)));
                            }
                        }
                    }
                }
                MpdCommand::FetchQueue => {
                    if let Some(ref mut c) = conn {
                        fetch_queue(c, &event_tx);
                    }
                }
                MpdCommand::FetchOutputs => {
                    if let Some(ref mut c) = conn {
                        fetch_outputs(c, &event_tx);
                    }
                }
                MpdCommand::ToggleOutput(id, enable) => {
                    if let Some(ref mut c) = conn {
                        let cmd_str = if enable {
                            format!("enableoutput {}", id)
                        } else {
                            format!("disableoutput {}", id)
                        };
                        let _ = c.execute_simple(&cmd_str);
                        fetch_outputs(c, &event_tx);
                    }
                }
                MpdCommand::FetchStats => {
                    if let Some(ref mut c) = conn {
                        fetch_stats(c, &event_tx);
                    }
                }
                MpdCommand::FetchAlbumArt(uri) => {
                    if let Some(ref mut c) = conn {
                        handle_fetch_art(c, &uri, &event_tx);
                    }
                }
                MpdCommand::ListArtists => {
                    if let Some(ref mut c) = conn {
                        fetch_all_library_items(c, &event_tx);
                    }
                }
                MpdCommand::ListAllAlbums => {
                    if let Some(ref mut c) = conn {
                        fetch_all_library_items(c, &event_tx);
                    }
                }
                MpdCommand::ListAlbums(artist) => {
                    if let Some(ref mut c) = conn {
                        let cmd = format!("list album artist \"{}\"", escape_str(&artist));
                        if let Ok(lines) = c.execute_command(&cmd) {
                            let mut albums = parse_list_values(&lines, "Album");
                            albums.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
                            let _ = event_tx.send(MpdEvent::AlbumsLoaded { artist, albums });
                        }
                    }
                }
                MpdCommand::ListAlbumTracks(album) => {
                    if let Some(ref mut c) = conn {
                        let cmd = format!("find album \"{}\"", escape_str(&album));
                        if let Ok(lines) = c.execute_command(&cmd) {
                            let mut tracks = parse_songs(&lines);
                            tracks.sort_by_key(|t| t.track.parse::<u32>().unwrap_or(0));
                            let _ = event_tx.send(MpdEvent::AlbumTracksLoaded { album, tracks });
                        }
                    }
                }
                MpdCommand::ListPlaylists => {
                    if let Some(ref mut c) = conn {
                        if let Ok(lines) = c.execute_command("listplaylists") {
                            let playlists = parse_list_values(&lines, "playlist");
                            let _ = event_tx.send(MpdEvent::PlaylistsLoaded(playlists));
                        }
                    }
                }
                MpdCommand::LoadPlaylist(name) => {
                    if let Some(ref mut c) = conn {
                        let cmd = format!("load \"{}\"", escape_str(&name));
                        match c.execute_simple(&cmd) {
                            Ok(_) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Loaded playlist '{}'", name)));
                                poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                            }
                            Err(e) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Load playlist error: {}", e)));
                            }
                        }
                    }
                }
                MpdCommand::SavePlaylist(name) => {
                    if let Some(ref mut c) = conn {
                        let cmd = format!("save \"{}\"", escape_str(&name));
                        match c.execute_simple(&cmd) {
                            Ok(_) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Saved playlist '{}'", name)));
                                if let Ok(lines) = c.execute_command("listplaylists") {
                                    let playlists = parse_list_values(&lines, "playlist");
                                    let _ = event_tx.send(MpdEvent::PlaylistsLoaded(playlists));
                                }
                            }
                            Err(e) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Save playlist error: {}", e)));
                            }
                        }
                    }
                }
                MpdCommand::DeletePlaylist(name) => {
                    if let Some(ref mut c) = conn {
                        let cmd = format!("rm \"{}\"", escape_str(&name));
                        match c.execute_simple(&cmd) {
                            Ok(_) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Deleted playlist '{}'", name)));
                                if let Ok(lines) = c.execute_command("listplaylists") {
                                    let playlists = parse_list_values(&lines, "playlist");
                                    let _ = event_tx.send(MpdEvent::PlaylistsLoaded(playlists));
                                }
                            }
                            Err(e) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Delete error: {}", e)));
                            }
                        }
                    }
                }
                MpdCommand::SetCrossfade(secs) => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple(&format!("crossfade {}", secs));
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::SetReplayGain(mode) => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple(&format!("replay_gain_mode {}", mode));
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                    }
                }
                MpdCommand::ListDirectory(path) => {
                    if let Some(ref mut c) = conn {
                        let cmd_str = if path.is_empty() {
                            "lsinfo".to_string()
                        } else {
                            format!("lsinfo \"{}\"", escape_str(&path))
                        };
                        match c.execute_command(&cmd_str) {
                            Ok(lines) => {
                                let entries = parse_directory_entries(&lines);
                                let _ = event_tx.send(MpdEvent::DirectoryListed { path, entries });
                            }
                            Err(e) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("List error: {}", e)));
                            }
                        }
                    }
                }
                MpdCommand::Search(query) => {
                    if let Some(ref mut c) = conn {
                        let cmd_str = format!("search any \"{}\"", escape_str(&query));
                        match c.execute_command(&cmd_str) {
                            Ok(lines) => {
                                let results = parse_songs(&lines);
                                let _ = event_tx.send(MpdEvent::SearchResults { results });
                            }
                            Err(e) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Search error: {}", e)));
                            }
                        }
                    }
                }
                MpdCommand::UpdateDb => {
                    if let Some(ref mut c) = conn {
                        match c.execute_command("update") {
                            Ok(_) => {
                                let _ = event_tx.send(MpdEvent::Notification("Started MPD database update".to_string()));
                            }
                            Err(e) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Update error: {}", e)));
                            }
                        }
                    }
                }
                MpdCommand::SendRaw(raw_cmd) => {
                    if let Some(ref mut c) = conn {
                        match c.execute_command(&raw_cmd) {
                            Ok(lines) => {
                                let resp = lines.join("\n");
                                let _ = event_tx.send(MpdEvent::RawResponse {
                                    command: raw_cmd,
                                    response: Ok(resp),
                                });
                            }
                            Err(e) => {
                                let _ = event_tx.send(MpdEvent::RawResponse {
                                    command: raw_cmd,
                                    response: Err(e),
                                });
                            }
                        }
                    } else {
                        let _ = event_tx.send(MpdEvent::RawResponse {
                            command: raw_cmd,
                            response: Err("Not connected".to_string()),
                        });
                    }
                }
                MpdCommand::PlayAll => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple("clear");
                        let _ = c.execute_simple("add \"\"");
                        let _ = c.execute_simple("play");
                        let _ = event_tx.send(MpdEvent::Notification("Playing all tracks in library".to_string()));
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                        fetch_queue(c, &event_tx);
                    }
                }
                MpdCommand::PlayArtist(artist) => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple("clear");
                        let cmd = format!("findadd artist \"{}\"", escape_str(&artist));
                        match c.execute_simple(&cmd) {
                            Ok(_) => {
                                let _ = c.execute_simple("play");
                                let _ = event_tx.send(MpdEvent::Notification(format!("Playing artist: {}", artist)));
                            }
                            Err(e) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Play artist error: {}", e)));
                            }
                        }
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                        fetch_queue(c, &event_tx);
                    }
                }
                MpdCommand::AddArtist(artist) => {
                    if let Some(ref mut c) = conn {
                        let cmd = format!("findadd artist \"{}\"", escape_str(&artist));
                        match c.execute_simple(&cmd) {
                            Ok(_) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Added artist to queue: {}", artist)));
                            }
                            Err(e) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Add artist error: {}", e)));
                            }
                        }
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                        fetch_queue(c, &event_tx);
                    }
                }
                MpdCommand::PlayAlbum(album) => {
                    if let Some(ref mut c) = conn {
                        let _ = c.execute_simple("clear");
                        let cmd = format!("findadd album \"{}\"", escape_str(&album));
                        match c.execute_simple(&cmd) {
                            Ok(_) => {
                                let _ = c.execute_simple("play");
                                let _ = event_tx.send(MpdEvent::Notification(format!("Playing album: {}", album)));
                            }
                            Err(e) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Play album error: {}", e)));
                            }
                        }
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                        fetch_queue(c, &event_tx);
                    }
                }
                MpdCommand::AddAlbum(album) => {
                    if let Some(ref mut c) = conn {
                        let cmd = format!("findadd album \"{}\"", escape_str(&album));
                        match c.execute_simple(&cmd) {
                            Ok(_) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Added album to queue: {}", album)));
                            }
                            Err(e) => {
                                let _ = event_tx.send(MpdEvent::Notification(format!("Add album error: {}", e)));
                            }
                        }
                        poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                        fetch_queue(c, &event_tx);
                    }
                }
            }
        }

        // Periodic status polling (every 300ms if playing, 1000ms if stopped)
        let poll_interval = if last_state == PlayState::Play {
            Duration::from_millis(300)
        } else {
            Duration::from_millis(1000)
        };

        if last_status_poll.elapsed() >= poll_interval {
            last_status_poll = Instant::now();
            if let Some(ref mut c) = conn {
                if !poll_status(c, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state) {
                    let _ = event_tx.send(MpdEvent::ConnectionChanged(ConnectionStatus::Error(
                        "Connection lost".to_string(),
                    )));
                    let _ = event_tx.send(MpdEvent::Notification("Connection to MPD lost".to_string()));
                    conn = None;
                }
            } else if let Some((ref target_addr, ref target_pass)) = auto_connect_target {
                if last_reconnect_attempt.elapsed() >= Duration::from_secs(4) {
                    last_reconnect_attempt = Instant::now();
                    let _ = event_tx.send(MpdEvent::ConnectionChanged(ConnectionStatus::Connecting(
                        target_addr.clone(),
                    )));
                    if let Ok(new_conn) = MpdConnection::connect(target_addr, target_pass.as_deref()) {
                        let _ = event_tx.send(MpdEvent::ConnectionChanged(
                            ConnectionStatus::Connected {
                                version: new_conn.version.clone(),
                                address: new_conn.address.clone(),
                            },
                        ));
                        let _ = event_tx.send(MpdEvent::Notification(format!(
                            "Reconnected to MPD {} ({})",
                            new_conn.version, new_conn.address
                        )));
                        last_playlist_version = 0;
                        last_song_id = None;
                        last_song_file.clear();
                        let mut opt = Some(new_conn);
                        refresh_all(&mut opt, &event_tx, &mut last_playlist_version, &mut last_song_id, &mut last_song_file, &mut last_state);
                        conn = opt;
                    }
                }
            }
        }

        thread::sleep(Duration::from_millis(30));
    }
}

fn poll_status(
    conn: &mut MpdConnection,
    event_tx: &Sender<MpdEvent>,
    last_playlist_version: &mut u32,
    last_song_id: &mut Option<u32>,
    last_song_file: &mut String,
    last_state: &mut PlayState,
) -> bool {
    let lines = match conn.execute_command("status") {
        Ok(l) => l,
        Err(_) => return false,
    };

    let status = parse_status(&lines);
    *last_state = status.state;

    let playlist_changed = *last_playlist_version != status.playlist_version;
    if playlist_changed {
        *last_playlist_version = status.playlist_version;
        fetch_queue(conn, event_tx);
    }

    let song_changed = *last_song_id != status.song_id;
    if song_changed {
        *last_song_id = status.song_id;
        fetch_current_song(conn, event_tx, last_song_file);
    }

    let _ = event_tx.send(MpdEvent::StatusUpdated(status));
    true
}

fn fetch_current_song(conn: &mut MpdConnection, event_tx: &Sender<MpdEvent>, last_song_file: &mut String) {
    if let Ok(lines) = conn.execute_command("currentsong") {
        let song = parse_song(&lines);
        if let Some(ref s) = song {
            if *last_song_file != s.file {
                *last_song_file = s.file.clone();
                handle_fetch_art(conn, &s.file, event_tx);
            }
        }
        let _ = event_tx.send(MpdEvent::CurrentSongUpdated(song));
    }
}

fn fetch_queue(conn: &mut MpdConnection, event_tx: &Sender<MpdEvent>) {
    if let Ok(lines) = conn.execute_command("playlistinfo") {
        let songs = parse_songs(&lines);
        let _ = event_tx.send(MpdEvent::QueueUpdated(songs));
    }
}

fn fetch_outputs(conn: &mut MpdConnection, event_tx: &Sender<MpdEvent>) {
    if let Ok(lines) = conn.execute_command("outputs") {
        let outputs = parse_outputs(&lines);
        let _ = event_tx.send(MpdEvent::OutputsUpdated(outputs));
    }
}

fn fetch_stats(conn: &mut MpdConnection, event_tx: &Sender<MpdEvent>) {
    if let Ok(lines) = conn.execute_command("stats") {
        let stats = parse_stats(&lines);
        let _ = event_tx.send(MpdEvent::StatsUpdated(stats));
    }
}

fn refresh_all(
    conn: &mut Option<MpdConnection>,
    event_tx: &Sender<MpdEvent>,
    last_playlist_version: &mut u32,
    last_song_id: &mut Option<u32>,
    last_song_file: &mut String,
    last_state: &mut PlayState,
) {
    if let Some(ref mut c) = conn {
        poll_status(c, event_tx, last_playlist_version, last_song_id, last_song_file, last_state);
        fetch_current_song(c, event_tx, last_song_file);
        fetch_queue(c, event_tx);
        fetch_outputs(c, event_tx);
        fetch_stats(c, event_tx);
        fetch_all_library_items(c, event_tx);
        if let Ok(lines) = c.execute_command("listplaylists") {
            let playlists = parse_list_values(&lines, "playlist");
            let _ = event_tx.send(MpdEvent::PlaylistsLoaded(playlists));
        }
    }
}
