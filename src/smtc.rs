use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

pub struct SmtcManager {
    controls: MediaControls,
    rx: Receiver<MediaControlEvent>,
    last_state: Option<(bool, String, String, String, bool)>,
}

impl SmtcManager {
    #[cfg(target_os = "windows")]
    pub fn new(hwnd: *mut std::ffi::c_void) -> Option<Self> {
        if hwnd.is_null() {
            return None;
        }

        let config = PlatformConfig {
            dbus_name: "mpd_controller",
            display_name: "MPD Controller",
            hwnd: Some(hwnd),
        };

        let mut controls = MediaControls::new(config).ok()?;
        let (tx, rx) = channel();

        controls.attach(move |event| {
            let _ = tx.send(event);
        }).ok()?;

        Some(Self {
            controls,
            rx,
            last_state: None,
        })
    }

    #[cfg(not(target_os = "windows"))]
    pub fn new(_hwnd: *mut std::ffi::c_void) -> Option<Self> {
        let config = PlatformConfig {
            dbus_name: "mpd_controller",
            display_name: "MPD Controller",
            hwnd: None,
        };

        let mut controls = MediaControls::new(config).ok()?;
        let (tx, rx) = channel();

        controls.attach(move |event| {
            let _ = tx.send(event);
        }).ok()?;

        Some(Self {
            controls,
            rx,
            last_state: None,
        })
    }

    pub fn poll_events(&self) -> Vec<MediaControlEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.rx.try_recv() {
            events.push(event);
        }
        events
    }

    pub fn sync(
        &mut self,
        is_playing: bool,
        title: &str,
        artist: &str,
        album: &str,
        cover_path: Option<&std::path::Path>,
        elapsed_secs: f64,
        duration_secs: f64,
    ) {
        let cover_exists = cover_path.map(|p| p.exists()).unwrap_or(false);
        let state_key = (is_playing, title.to_string(), artist.to_string(), album.to_string(), cover_exists);
        let meta_changed = self.last_state.as_ref() != Some(&state_key);

        if meta_changed {
            self.last_state = Some(state_key);

            let cover_url = cover_path.and_then(|p| {
                if p.exists() {
                    let path_str = p.to_string_lossy();
                    #[cfg(target_os = "windows")]
                    {
                        // souvlaki's Windows backend trims "file://" and passes remainder to StorageFile::GetFileFromPathAsync,
                        // which requires a native Windows backslash path without leading slash.
                        Some(format!("file://{}", path_str.replace('/', "\\")))
                    }
                    #[cfg(not(target_os = "windows"))]
                    {
                        Some(format!("file://{}", path_str))
                    }
                } else {
                    None
                }
            });

            let duration = if duration_secs > 0.0 {
                Some(Duration::from_secs_f64(duration_secs))
            } else {
                None
            };

            let res = self.controls.set_metadata(MediaMetadata {
                title: if title.is_empty() { None } else { Some(title) },
                album: if album.is_empty() { None } else { Some(album) },
                artist: if artist.is_empty() { None } else { Some(artist) },
                cover_url: cover_url.as_deref(),
                duration,
            });
            if let Err(e) = res {
                eprintln!("SMTC set_metadata error: {:?}", e);
            }
        }

        let progress = if elapsed_secs > 0.0 {
            Some(souvlaki::MediaPosition(Duration::from_secs_f64(elapsed_secs)))
        } else {
            None
        };

        let playback = if is_playing {
            MediaPlayback::Playing { progress }
        } else {
            MediaPlayback::Paused { progress }
        };
        let _ = self.controls.set_playback(playback);
    }
}
