use super::types::*;

pub fn parse_status(lines: &[String]) -> MpdStatus {
    let mut status = MpdStatus::default();

    for line in lines {
        if let Some((k, v)) = split_kv(line) {
            match k {
                "volume" => status.volume = v.parse().unwrap_or(-1),
                "repeat" => status.repeat = v == "1",
                "random" => status.random = v == "1",
                "single" => status.single = v == "1" || v == "oneshot",
                "consume" => status.consume = v == "1" || v == "oneshot",
                "playlist" => status.playlist_version = v.parse().unwrap_or(0),
                "playlistlength" => status.playlist_length = v.parse().unwrap_or(0),
                "state" => {
                    status.state = match v {
                        "play" => PlayState::Play,
                        "pause" => PlayState::Pause,
                        _ => PlayState::Stop,
                    }
                }
                "song" => status.song = v.parse().ok(),
                "songid" => status.song_id = v.parse().ok(),
                "nextsong" => status.next_song = v.parse().ok(),
                "nextsongid" => status.next_song_id = v.parse().ok(),
                "time" => {
                    if let Some((e, d)) = v.split_once(':') {
                        if status.elapsed == 0.0 {
                            status.elapsed = e.parse().unwrap_or(0.0);
                        }
                        if status.duration == 0.0 {
                            status.duration = d.parse().unwrap_or(0.0);
                        }
                    }
                }
                "elapsed" => status.elapsed = v.parse().unwrap_or(0.0),
                "duration" => status.duration = v.parse().unwrap_or(0.0),
                "bitrate" => status.bitrate = v.parse().unwrap_or(0),
                "audio" => status.audio_format = v.to_string(),
                "mixrampdb" => status.mixrampdb = v.parse().unwrap_or(0.0),
                "xfade" => status.crossfade = v.parse().unwrap_or(0),
                "replay_gain_mode" => status.replay_gain_mode = v.to_string(),
                _ => {}
            }
        }
    }

    status
}

pub fn parse_song(lines: &[String]) -> Option<MpdSong> {
    let songs = parse_songs(lines);
    songs.into_iter().next()
}

pub fn parse_songs(lines: &[String]) -> Vec<MpdSong> {
    let mut songs = Vec::new();
    let mut current: Option<MpdSong> = None;

    for line in lines {
        if let Some((k, v)) = split_kv(line) {
            if k == "file" {
                if let Some(s) = current.take() {
                    songs.push(s);
                }
                let mut new_song = MpdSong::default();
                new_song.file = v.to_string();
                current = Some(new_song);
            } else if let Some(ref mut song) = current {
                match k {
                    "Id" => song.id = v.parse().unwrap_or(0),
                    "Pos" => song.pos = v.parse().unwrap_or(0),
                    "Title" => song.title = v.to_string(),
                    "Artist" => song.artist = v.to_string(),
                    "Album" => song.album = v.to_string(),
                    "AlbumArtist" => song.album_artist = v.to_string(),
                    "Date" => song.date = v.to_string(),
                    "Track" => song.track = v.to_string(),
                    "Genre" => song.genre = v.to_string(),
                    "duration" | "Time" | "time" => {
                        if song.duration == 0.0 {
                            song.duration = v.parse().unwrap_or(0.0);
                        }
                    }
                    "Format" => song.audio_format = v.to_string(),
                    _ => {}
                }
            }
        }
    }

    if let Some(s) = current {
        songs.push(s);
    }

    songs
}

pub fn parse_list_values(lines: &[String], target_key: &str) -> Vec<String> {
    let mut values = Vec::new();
    for line in lines {
        if let Some((k, v)) = split_kv(line) {
            if k.eq_ignore_ascii_case(target_key) && !v.is_empty() {
                values.push(v.to_string());
            }
        }
    }
    values
}

pub fn parse_outputs(lines: &[String]) -> Vec<MpdOutput> {
    let mut outputs = Vec::new();
    let mut current_id: Option<u32> = None;
    let mut current_name = String::new();
    let mut current_plugin = String::new();
    let mut current_enabled = false;

    for line in lines {
        if let Some((k, v)) = split_kv(line) {
            match k {
                "outputid" => {
                    if let Some(id) = current_id {
                        outputs.push(MpdOutput {
                            id,
                            name: current_name.clone(),
                            plugin: current_plugin.clone(),
                            enabled: current_enabled,
                        });
                    }
                    current_id = v.parse().ok();
                    current_name.clear();
                    current_plugin.clear();
                    current_enabled = false;
                }
                "outputname" => current_name = v.to_string(),
                "plugin" => current_plugin = v.to_string(),
                "outputenabled" => current_enabled = v == "1",
                _ => {}
            }
        }
    }

    if let Some(id) = current_id {
        outputs.push(MpdOutput {
            id,
            name: current_name,
            plugin: current_plugin,
            enabled: current_enabled,
        });
    }

    outputs
}

pub fn parse_stats(lines: &[String]) -> MpdStats {
    let mut stats = MpdStats::default();

    for line in lines {
        if let Some((k, v)) = split_kv(line) {
            match k {
                "artists" => stats.artists = v.parse().unwrap_or(0),
                "albums" => stats.albums = v.parse().unwrap_or(0),
                "songs" => stats.songs = v.parse().unwrap_or(0),
                "uptime" => stats.uptime = v.parse().unwrap_or(0),
                "playtime" => stats.playtime = v.parse().unwrap_or(0),
                "db_playtime" => stats.db_playtime = v.parse().unwrap_or(0),
                "db_update" => stats.db_update = v.parse().unwrap_or(0),
                _ => {}
            }
        }
    }

    stats
}

pub fn parse_directory_entries(lines: &[String]) -> Vec<MpdDirectoryEntry> {
    let mut entries = Vec::new();
    let mut current_song: Option<MpdSong> = None;

    for line in lines {
        if let Some((k, v)) = split_kv(line) {
            match k {
                "directory" => {
                    if let Some(s) = current_song.take() {
                        entries.push(MpdDirectoryEntry::File(s));
                    }
                    entries.push(MpdDirectoryEntry::Directory(v.to_string()));
                }
                "playlist" => {
                    if let Some(s) = current_song.take() {
                        entries.push(MpdDirectoryEntry::File(s));
                    }
                    entries.push(MpdDirectoryEntry::Playlist(v.to_string()));
                }
                "file" => {
                    if let Some(s) = current_song.take() {
                        entries.push(MpdDirectoryEntry::File(s));
                    }
                    let mut song = MpdSong::default();
                    song.file = v.to_string();
                    current_song = Some(song);
                }
                _ => {
                    if let Some(ref mut song) = current_song {
                        match k {
                            "Title" => song.title = v.to_string(),
                            "Artist" => song.artist = v.to_string(),
                            "Album" => song.album = v.to_string(),
                            "AlbumArtist" => song.album_artist = v.to_string(),
                            "Date" => song.date = v.to_string(),
                            "Track" => song.track = v.to_string(),
                            "duration" | "Time" | "time" => {
                                if song.duration == 0.0 {
                                    song.duration = v.parse().unwrap_or(0.0);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    if let Some(s) = current_song {
        entries.push(MpdDirectoryEntry::File(s));
    }

    entries
}

pub fn split_kv(line: &str) -> Option<(&str, &str)> {
    let mut parts = line.splitn(2, ": ");
    let k = parts.next()?.trim();
    let v = parts.next()?.trim();
    Some((k, v))
}
