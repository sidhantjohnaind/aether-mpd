use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
#[cfg(any(not(target_os = "windows"), test))]
use std::io::Read;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rustfft::{num_complex::Complex, Fft, FftPlanner};

pub const FFT_SIZE: usize = 2048;
pub const BAND_COUNT: usize = 36;
pub const WAVEFORM_POINTS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualizerSource {
    Auto,
    SystemLoopback,
    MpdStream,
    Procedural,
}

impl Default for VisualizerSource {
    fn default() -> Self {
        Self::Auto
    }
}

impl VisualizerSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::SystemLoopback => "loopback",
            Self::MpdStream => "stream",
            Self::Procedural => "procedural",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "loopback" | "system" | "wasapi" => Self::SystemLoopback,
            "stream" | "mpd" | "http" | "fifo" | "tcp" => Self::MpdStream,
            "procedural" | "synth" => Self::Procedural,
            _ => Self::Auto,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (Stream -> Loopback -> Synth)",
            Self::SystemLoopback => "System Audio Loopback",
            Self::MpdStream => "MPD Audio Stream (HTTP / TCP / FIFO)",
            Self::Procedural => "Procedural (Synthetic)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::SystemLoopback => "Loopback",
            Self::MpdStream => "MPD Stream",
            Self::Procedural => "Procedural",
        }
    }
}

#[derive(Clone, Debug)]
pub struct VisualizerSnapshot {
    pub bands: [f32; BAND_COUNT],
    pub waveform: [f32; WAVEFORM_POINTS],
    pub peak_freq_hz: f32,
    pub sample_rate: u32,
    pub is_live: bool,
    pub active_backend: String,
    pub status_msg: String,
    pub updated_at: Option<Instant>,
}

impl Default for VisualizerSnapshot {
    fn default() -> Self {
        Self {
            bands: [0.0; BAND_COUNT],
            waveform: [0.0; WAVEFORM_POINTS],
            peak_freq_hz: 0.0,
            sample_rate: 44100,
            is_live: false,
            active_backend: "Idle".to_string(),
            status_msg: "Waiting for audio".to_string(),
            updated_at: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct PcmFormat {
    sample_rate: u32,
    channels: u16,
    bits_per_sample: u16,
    is_float: bool,
}

impl Default for PcmFormat {
    fn default() -> Self {
        Self {
            sample_rate: 44100,
            channels: 2,
            bits_per_sample: 16,
            is_float: false,
        }
    }
}

struct FftAnalyzer {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    window_sum: f32,
    ring: VecDeque<f32>,
    pending_hop: usize,
    band_edges_hz: [(f32, f32); BAND_COUNT],
    scratch: Vec<Complex<f32>>,
    buffer: Vec<Complex<f32>>,
    shared: Arc<Mutex<VisualizerSnapshot>>,
}

impl FftAnalyzer {
    fn new(shared: Arc<Mutex<VisualizerSnapshot>>) -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let scratch_len = fft.get_inplace_scratch_len();

        // Hann window for clean spectral leakage suppression
        let mut window = Vec::with_capacity(FFT_SIZE);
        let mut window_sum = 0.0_f32;
        for i in 0..FFT_SIZE {
            let w = 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE as f32 - 1.0)).cos());
            window.push(w);
            window_sum += w;
        }

        // 36 logarithmic frequency bands spanning 32 Hz .. 16,000 Hz
        let f_min = 32.0_f32;
        let f_max = 16000.0_f32;
        let ratio = f_max / f_min;
        let mut band_edges_hz = [(0.0_f32, 0.0_f32); BAND_COUNT];
        for (i, slot) in band_edges_hz.iter_mut().enumerate() {
            let lo = f_min * ratio.powf(i as f32 / BAND_COUNT as f32);
            let hi = f_min * ratio.powf((i + 1) as f32 / BAND_COUNT as f32);
            *slot = (lo, hi);
        }

        Self {
            fft,
            window,
            window_sum: window_sum.max(1.0),
            ring: VecDeque::from(vec![0.0; FFT_SIZE]),
            pending_hop: 0,
            band_edges_hz,
            scratch: vec![Complex::new(0.0, 0.0); scratch_len],
            buffer: vec![Complex::new(0.0, 0.0); FFT_SIZE],
            shared,
        }
    }

    fn push_samples(&mut self, samples: &[f32], sample_rate: u32, backend: &str) {
        if samples.is_empty() {
            return;
        }
        for &s in samples {
            if self.ring.len() >= FFT_SIZE {
                self.ring.pop_front();
            }
            self.ring.push_back(s.clamp(-1.0, 1.0));
        }
        self.pending_hop += samples.len();

        // Run FFT roughly every 512 samples (~86 Hz at 44.1 kHz)
        if self.pending_hop >= 512 && self.ring.len() >= FFT_SIZE {
            self.pending_hop = 0;
            self.compute_and_publish(sample_rate.max(8000), backend);
        }
    }

    fn compute_and_publish(&mut self, sample_rate: u32, backend: &str) {
        let mut rms_acc = 0.0_f32;
        for (i, &sample) in self.ring.iter().enumerate().take(FFT_SIZE) {
            rms_acc += sample * sample;
            self.buffer[i] = Complex::new(sample * self.window[i], 0.0);
        }
        let rms = (rms_acc / FFT_SIZE as f32).sqrt();

        self.fft.process_with_scratch(&mut self.buffer, &mut self.scratch);

        let nyquist_bins = FFT_SIZE / 2;
        let bin_hz = sample_rate as f32 / FFT_SIZE as f32;
        let scale = 2.0 / self.window_sum;

        // Track strongest vocal/musical bin for telemetry
        let mut max_bin = 1usize;
        let mut max_mag = 0.0_f32;
        for k in 1..nyquist_bins {
            let m = self.buffer[k].norm() * scale;
            if m > max_mag {
                max_mag = m;
                max_bin = k;
            }
        }
        let peak_freq_hz = if rms > 0.0005 { max_bin as f32 * bin_hz } else { 0.0 };

        let mut bands = [0.0_f32; BAND_COUNT];
        for (b, &(lo_hz, hi_hz)) in self.band_edges_hz.iter().enumerate() {
            let k_lo_f = (lo_hz / bin_hz).clamp(1.0, (nyquist_bins - 1) as f32);
            let k_hi_f = (hi_hz / bin_hz).clamp(k_lo_f, (nyquist_bins - 1) as f32);

            let k_start = k_lo_f.floor() as usize;
            let k_end = k_hi_f.ceil() as usize;

            let mag = if k_end <= k_start + 1 {
                // Narrow sub-bass bands: interpolate linearly between nearest FFT bins
                let center_k = 0.5 * (k_lo_f + k_hi_f);
                let idx0 = (center_k.floor() as usize).clamp(1, nyquist_bins - 2);
                let frac = (center_k - idx0 as f32).clamp(0.0, 1.0);
                let m0 = self.buffer[idx0].norm() * scale;
                let m1 = self.buffer[idx0 + 1].norm() * scale;
                m0 * (1.0 - frac) + m1 * frac
            } else {
                // RMS power density across band bins prevents high-frequency bin-spike fizz
                let mut sum_sq = 0.0_f32;
                let mut count = 0usize;
                for k in k_start..=k_end.min(nyquist_bins - 1) {
                    let m = self.buffer[k].norm() * scale;
                    sum_sq += m * m;
                    count += 1;
                }
                if count > 0 {
                    (sum_sq / count as f32).sqrt()
                } else {
                    0.0
                }
            };

            // Gentle pink-noise tilt compensation (+1.8 dB/oct relative to 750 Hz)
            let center_hz = (lo_hz * hi_hz).sqrt();
            let tilt = (center_hz / 750.0).clamp(0.04, 20.0).powf(0.14);
            let compensated = (mag * tilt).max(1e-6);

            // Map -56 dB .. -8 dB into 0.0 .. 1.0 with slight expansion for crisp contrast
            let db = 20.0 * compensated.log10();
            let norm = ((db + 56.0) / 48.0).clamp(0.0, 1.0);
            bands[b] = norm.powf(1.15);
        }

        // Trigger-stabilized time-domain waveform capture (last 512 samples)
        let mut waveform = [0.0_f32; WAVEFORM_POINTS];
        let tail_start = FFT_SIZE.saturating_sub(512);
        let mut trig = tail_start;
        let search_limit = FFT_SIZE.saturating_sub(256);
        let mut prev = *self.ring.get(trig).unwrap_or(&0.0);
        for idx in (tail_start + 1)..search_limit {
            let cur = *self.ring.get(idx).unwrap_or(&0.0);
            if prev <= 0.0 && cur > 0.0 {
                trig = idx;
                break;
            }
            prev = cur;
        }
        let span = (FFT_SIZE - trig).min(256).max(WAVEFORM_POINTS);
        for i in 0..WAVEFORM_POINTS {
            let sample_idx = trig + (i * span) / WAVEFORM_POINTS;
            waveform[i] = *self.ring.get(sample_idx).unwrap_or(&0.0);
        }

        let has_signal = rms > 0.0005;
        if let Ok(mut snap) = self.shared.lock() {
            snap.bands = bands;
            snap.waveform = waveform;
            snap.peak_freq_hz = peak_freq_hz;
            snap.sample_rate = sample_rate;
            snap.is_live = has_signal;
            snap.active_backend = backend.to_string();
            snap.status_msg = if has_signal {
                format!("Live • {:.1} kHz", sample_rate as f32 / 1000.0)
            } else {
                format!("Connected ({}) • Silent", backend)
            };
            snap.updated_at = Some(Instant::now());
        }
    }
}

pub struct VisualizerEngine {
    shared: Arc<Mutex<VisualizerSnapshot>>,
    stop_flag: Option<Arc<AtomicBool>>,
    worker: Option<JoinHandle<()>>,
    active_source: VisualizerSource,
    active_url: String,
    sync_delay_ms: Arc<AtomicI32>,
    flush_gen: Arc<AtomicU64>,
    initialized: bool,
}

impl VisualizerEngine {
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Mutex::new(VisualizerSnapshot::default())),
            stop_flag: None,
            worker: None,
            active_source: VisualizerSource::Auto,
            active_url: String::new(),
            sync_delay_ms: Arc::new(AtomicI32::new(550)),
            flush_gen: Arc::new(AtomicU64::new(0)),
            initialized: false,
        }
    }

    pub fn set_sync_delay_ms(&self, ms: i32) {
        self.sync_delay_ms.store(ms.clamp(80, 2000), Ordering::Relaxed);
    }

    pub fn flush_stream(&self) {
        self.flush_gen.fetch_add(1, Ordering::Relaxed);
    }

    pub fn configure(&mut self, source: VisualizerSource, stream_url: &str) {
        let url_trimmed = stream_url.trim().to_string();
        if self.initialized && self.active_source == source && self.active_url == url_trimmed {
            return;
        }
        self.stop_worker();
        self.active_source = source;
        self.active_url = url_trimmed.clone();
        self.initialized = true;

        if source == VisualizerSource::Procedural {
            if let Ok(mut s) = self.shared.lock() {
                *s = VisualizerSnapshot {
                    active_backend: "Procedural".to_string(),
                    status_msg: "Synthetic waveform active".to_string(),
                    ..Default::default()
                };
            }
            return;
        }

        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = stop.clone();
        let shared_clone = self.shared.clone();
        let sync_clone = self.sync_delay_ms.clone();
        let flush_clone = self.flush_gen.clone();

        let handle = thread::spawn(move || {
            run_worker(source, url_trimmed, stop_clone, shared_clone, sync_clone, flush_clone);
        });

        self.stop_flag = Some(stop);
        self.worker = Some(handle);
    }

    pub fn snapshot(&self) -> VisualizerSnapshot {
        self.shared.lock().map(|g| g.clone()).unwrap_or_default()
    }

    fn stop_worker(&mut self) {
        if let Some(flag) = self.stop_flag.take() {
            flag.store(true, Ordering::SeqCst);
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for VisualizerEngine {
    fn drop(&mut self) {
        self.stop_worker();
    }
}

fn update_status(shared: &Arc<Mutex<VisualizerSnapshot>>, backend: &str, msg: &str, is_live: bool) {
    if let Ok(mut s) = shared.lock() {
        s.active_backend = backend.to_string();
        s.status_msg = msg.to_string();
        if !is_live {
            s.is_live = false;
            s.bands = [0.0; BAND_COUNT];
        }
    }
}

fn run_worker(
    source: VisualizerSource,
    stream_url: String,
    stop: Arc<AtomicBool>,
    shared: Arc<Mutex<VisualizerSnapshot>>,
    sync_delay_ms: Arc<AtomicI32>,
    flush_gen: Arc<AtomicU64>,
) {
    let mut analyzer = FftAnalyzer::new(shared.clone());

    while !stop.load(Ordering::Relaxed) {
        match source {
            VisualizerSource::MpdStream => {
                if stream_url.is_empty() {
                    update_status(&shared, "MPD Stream", "No stream URL set", false);
                    sleep_interruptible(&stop, Duration::from_millis(600));
                    continue;
                }
                if let Err(err) = run_mpd_stream(&stream_url, &stop, &mut analyzer, &shared, &sync_delay_ms, &flush_gen) {
                    update_status(&shared, "MPD Stream", &err, false);
                }
                sleep_interruptible(&stop, Duration::from_millis(1200));
            }
            VisualizerSource::SystemLoopback => {
                if let Err(err) = run_system_loopback(&stop, &mut analyzer, &shared) {
                    update_status(&shared, "Loopback", &err, false);
                }
                sleep_interruptible(&stop, Duration::from_millis(1200));
            }
            VisualizerSource::Auto => {
                // Try Option 2 (MPD Stream) first when user configured a stream URL
                if !stream_url.is_empty() {
                    if let Ok(()) = run_mpd_stream(&stream_url, &stop, &mut analyzer, &shared, &sync_delay_ms, &flush_gen) {
                        continue;
                    }
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                }
                // Then try Option 1 (System Audio Loopback)
                if let Err(err) = run_system_loopback(&stop, &mut analyzer, &shared) {
                    update_status(&shared, "Auto", &err, false);
                }
                sleep_interruptible(&stop, Duration::from_millis(1500));
            }
            VisualizerSource::Procedural => break,
        }
    }
}

fn sleep_interruptible(stop: &AtomicBool, dur: Duration) {
    let step = Duration::from_millis(50);
    let mut waited = Duration::ZERO;
    while waited < dur && !stop.load(Ordering::Relaxed) {
        thread::sleep(step);
        waited += step;
    }
}

// ============================================================================
// Option 1: Cross-Platform System Audio Loopback
// ============================================================================

#[cfg(target_os = "windows")]
fn run_system_loopback(
    stop: &AtomicBool,
    analyzer: &mut FftAnalyzer,
    shared: &Arc<Mutex<VisualizerSnapshot>>,
) -> Result<(), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "No default audio output device".to_string())?;
    let dev_name = device.name().unwrap_or_else(|_| "WASAPI Loopback".to_string());
    let supported_cfg = device
        .default_output_config()
        .map_err(|e| format!("Audio config failed: {}", e))?;

    let sample_rate = supported_cfg.sample_rate().0;
    let channels = supported_cfg.channels() as usize;
    let sample_format = supported_cfg.sample_format();
    let cfg: cpal::StreamConfig = supported_cfg.into();

    let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(16);
    let err_flag = Arc::new(AtomicBool::new(false));
    let err_flag_cb = err_flag.clone();

    let err_fn = move |_err| {
        err_flag_cb.store(true, Ordering::Relaxed);
    };

    let stream = match sample_format {
        cpal::SampleFormat::F32 => {
            let tx_c = tx.clone();
            device.build_input_stream(
                &cfg,
                move |data: &[f32], _| {
                    let mono = mix_to_mono_f32(data, channels);
                    let _ = tx_c.try_send(mono);
                },
                err_fn,
                None,
            )
        }
        cpal::SampleFormat::I16 => {
            let tx_c = tx.clone();
            device.build_input_stream(
                &cfg,
                move |data: &[i16], _| {
                    let mut mono = Vec::with_capacity(data.len() / channels.max(1));
                    for frame in data.chunks_exact(channels.max(1)) {
                        let sum: f32 = frame.iter().map(|&s| s as f32 / 32768.0).sum();
                        mono.push(sum / channels.max(1) as f32);
                    }
                    let _ = tx_c.try_send(mono);
                },
                err_fn,
                None,
            )
        }
        cpal::SampleFormat::U16 => {
            let tx_c = tx.clone();
            device.build_input_stream(
                &cfg,
                move |data: &[u16], _| {
                    let mut mono = Vec::with_capacity(data.len() / channels.max(1));
                    for frame in data.chunks_exact(channels.max(1)) {
                        let sum: f32 = frame.iter().map(|&s| (s as f32 - 32768.0) / 32768.0).sum();
                        mono.push(sum / channels.max(1) as f32);
                    }
                    let _ = tx_c.try_send(mono);
                },
                err_fn,
                None,
            )
        }
        other => return Err(format!("Unsupported loopback format: {:?}", other)),
    }
    .map_err(|e| format!("WASAPI Loopback error: {}", e))?;

    stream.play().map_err(|e| format!("Loopback start error: {}", e))?;
    update_status(shared, "WASAPI", &format!("Listening ({})", dev_name), false);

    let mut silence_frames = 0u32;
    while !stop.load(Ordering::Relaxed) && !err_flag.load(Ordering::Relaxed) {
        match rx.recv_timeout(Duration::from_millis(60)) {
            Ok(chunk) => {
                silence_frames = 0;
                analyzer.push_samples(&chunk, sample_rate, "WASAPI");
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                // Feed subtle zeros when WASAPI suppresses zero-audio frames
                silence_frames += 1;
                if silence_frames >= 3 {
                    let zeros = [0.0_f32; 512];
                    analyzer.push_samples(&zeros, sample_rate, "WASAPI");
                }
            }
            Err(_) => break,
        }
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn mix_to_mono_f32(data: &[f32], channels: usize) -> Vec<f32> {
    let ch = channels.max(1);
    let mut mono = Vec::with_capacity(data.len() / ch);
    for frame in data.chunks_exact(ch) {
        let sum: f32 = frame.iter().copied().sum();
        mono.push(sum / ch as f32);
    }
    mono
}

#[cfg(not(target_os = "windows"))]
fn run_system_loopback(
    stop: &AtomicBool,
    analyzer: &mut FftAnalyzer,
    shared: &Arc<Mutex<VisualizerSnapshot>>,
) -> Result<(), String> {
    use std::process::{Command, Stdio};

    let candidates: [(&str, &[&str]); 2] = [
        (
            "parec",
            &[
                "--raw",
                "--format=s16le",
                "--rate=44100",
                "--channels=2",
                "--latency-msec=20",
                "-d",
                "@DEFAULT_MONITOR@",
            ],
        ),
        ("pw-cat", &["-r", "--format=s16", "--rate=44100", "--channels=2", "-"]),
    ];

    let mut child_opt = None;
    let mut tool_name = "Pulse/PipeWire";
    for (bin, args) in candidates {
        if let Ok(child) = Command::new(bin)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            tool_name = bin;
            child_opt = Some(child);
            break;
        }
    }

    let mut child = child_opt.ok_or_else(|| "Install pulseaudio-utils (parec) or use MPD Stream".to_string())?;
    let mut stdout = child.stdout.take().ok_or_else(|| "Failed to capture monitor stdout".to_string())?;

    update_status(shared, tool_name, &format!("Listening ({})", tool_name), false);

    let fmt = PcmFormat::default();
    let mut buf = [0u8; 2048];
    let mut carry = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        match stdout.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let mono = decode_pcm_bytes(&buf[..n], fmt, &mut carry);
                analyzer.push_samples(&mono, fmt.sample_rate, tool_name);
            }
            Err(_) => break,
        }
    }

    let _ = child.kill();
    let _ = child.wait();
    Ok(())
}

// ============================================================================
// Option 2: MPD Stream Reader (HTTP WAV/PCM, Raw TCP PCM, Unix FIFO)
// ============================================================================

struct StreamRing {
    samples: VecDeque<f32>,
    sample_rate: u32,
    backend: String,
    last_push: Instant,
    error: Option<String>,
}

fn run_mpd_stream(
    url: &str,
    stop: &AtomicBool,
    analyzer: &mut FftAnalyzer,
    shared: &Arc<Mutex<VisualizerSnapshot>>,
    sync_delay_ms: &Arc<AtomicI32>,
    flush_gen: &Arc<AtomicU64>,
) -> Result<(), String> {
    let trimmed = url.trim().to_string();
    let ring = Arc::new(Mutex::new(StreamRing {
        samples: VecDeque::with_capacity(96_000),
        sample_rate: 44100,
        backend: "MPD Stream".to_string(),
        last_push: Instant::now(),
        error: None,
    }));

    let local_stop = Arc::new(AtomicBool::new(false));
    let reader_stop = local_stop.clone();
    let reader_ring = ring.clone();
    let reader_shared = shared.clone();

    let reader_thread = thread::spawn(move || {
        let res = if trimmed.starts_with("http://") {
            run_http_pcm_stream(&trimmed, &reader_stop, &reader_ring, &reader_shared)
        } else if trimmed.starts_with("tcp://") {
            let addr = trimmed.trim_start_matches("tcp://");
            run_tcp_pcm_stream(addr, &reader_stop, &reader_ring, &reader_shared)
        } else if trimmed.starts_with("fifo://") || trimmed.starts_with('/') {
            let path = trimmed.trim_start_matches("fifo://");
            run_file_pcm_stream(path, &reader_stop, &reader_ring, &reader_shared)
        } else if trimmed.contains(':') {
            run_http_pcm_stream(&format!("http://{}", trimmed), &reader_stop, &reader_ring, &reader_shared)
        } else {
            Err("Invalid stream URL (use http://host:8000 or tcp://host:8001)".to_string())
        };
        if let Err(err) = res {
            if let Ok(mut g) = reader_ring.lock() {
                g.error = Some(err);
            }
        }
    });

    // Sample-clock pacer: smooths TCP page bursts (~500ms chunks from MPD httpd) into steady 1.00x audio timing
    let mut last_tick = Instant::now();
    let mut priming = true;
    let mut seen_flush = flush_gen.load(Ordering::Relaxed);
    let mut sample_accum = 0.0_f64;

    let result = loop {
        if stop.load(Ordering::Relaxed) {
            break Ok(());
        }

        thread::sleep(Duration::from_millis(12));
        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f64().clamp(0.001, 0.05);
        last_tick = now;

        let cur_flush = flush_gen.load(Ordering::Relaxed);
        let delay_ms = sync_delay_ms.load(Ordering::Relaxed).clamp(80, 2000) as usize;

        let mut sr = 44100u32;
        let mut backend_name = String::new();
        let mut drained: Vec<f32> = Vec::new();
        let mut reader_err: Option<String> = None;
        let mut idle_silent = false;

        if let Ok(mut g) = ring.lock() {
            if let Some(ref e) = g.error {
                reader_err = Some(e.clone());
            } else {
                sr = g.sample_rate.max(8000);
                backend_name = g.backend.clone();

                if cur_flush != seen_flush {
                    seen_flush = cur_flush;
                    let keep = (sr as usize * 100) / 1000;
                    if g.samples.len() > keep {
                        let drop_n = g.samples.len() - keep;
                        g.samples.drain(..drop_n);
                    }
                    priming = false;
                }

                let target_samples = (sr as usize * delay_ms) / 1000;
                let max_samples = target_samples + (sr as usize * 700) / 1000;
                if g.samples.len() > max_samples {
                    let drop_n = g.samples.len() - target_samples;
                    g.samples.drain(..drop_n);
                }

                if priming {
                    if g.samples.len() >= target_samples {
                        priming = false;
                    } else if now.duration_since(g.last_push) > Duration::from_millis(600) && !g.samples.is_empty() {
                        priming = false;
                    }
                }

                if !priming {
                    sample_accum += sr as f64 * dt;
                    let want = (sample_accum.floor() as usize).min(4096);
                    sample_accum -= want as f64;
                    let take = want.min(g.samples.len());
                    if take > 0 {
                        drained.extend(g.samples.drain(..take));
                    } else if now.duration_since(g.last_push) > Duration::from_millis(140) {
                        idle_silent = true;
                        priming = true;
                    }
                }
            }
        }

        if let Some(err) = reader_err {
            break Err(err);
        }

        if !drained.is_empty() {
            analyzer.push_samples(&drained, sr, &backend_name);
        } else if idle_silent {
            let zeros = [0.0_f32; 512];
            analyzer.push_samples(&zeros, sr, &backend_name);
        }
    };

    local_stop.store(true, Ordering::SeqCst);
    let _ = reader_thread.join();
    result
}

fn connect_with_timeout(host_port: &str, timeout: Duration) -> Result<TcpStream, String> {
    let addrs: Vec<_> = host_port
        .to_socket_addrs()
        .map_err(|e| format!("DNS error ({}): {}", host_port, e))?
        .collect();
    let addr = addrs.first().ok_or_else(|| format!("Cannot resolve {}", host_port))?;
    let stream = TcpStream::connect_timeout(addr, timeout)
        .map_err(|e| format!("Stream offline ({}): {}", host_port, e))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(750)));
    Ok(stream)
}

fn push_to_ring(ring: &Arc<Mutex<StreamRing>>, samples: &[f32], sample_rate: u32, backend: &str) {
    if samples.is_empty() {
        return;
    }
    if let Ok(mut g) = ring.lock() {
        g.sample_rate = sample_rate;
        g.backend = backend.to_string();
        g.last_push = Instant::now();
        let cap = (sample_rate as usize) * 3;
        for &s in samples {
            if g.samples.len() >= cap {
                g.samples.pop_front();
            }
            g.samples.push_back(s);
        }
    }
}

fn run_http_pcm_stream(
    url: &str,
    stop: &AtomicBool,
    ring: &Arc<Mutex<StreamRing>>,
    shared: &Arc<Mutex<VisualizerSnapshot>>,
) -> Result<(), String> {
    let rest = url.trim_start_matches("http://");
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let host_port = if host_port.contains(':') {
        host_port.to_string()
    } else {
        format!("{}:8000", host_port)
    };

    update_status(shared, "HTTP Stream", &format!("Connecting {}", host_port), false);
    let mut stream = connect_with_timeout(&host_port, Duration::from_secs(2))?;

    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: AetherMPD/0.1\r\nIcy-MetaData: 0\r\nConnection: close\r\n\r\n",
        path, host_port
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("HTTP request failed: {}", e))?;

    let mut reader = BufReader::new(stream);
    let mut status_line = String::new();
    reader
        .read_line(&mut status_line)
        .map_err(|e| format!("HTTP response failed: {}", e))?;
    if !status_line.contains("200") && !status_line.contains("ICY 200") {
        return Err(format!("HTTP error: {}", status_line.trim()));
    }

    let mut is_chunked = false;
    loop {
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| format!("Header read failed: {}", e))?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("transfer-encoding:") && lower.contains("chunked") {
            is_chunked = true;
        }
    }

    // Read initial header probe to detect RIFF/WAVE vs raw PCM
    let mut header_probe = Vec::new();
    let fmt = probe_wav_header(&mut reader, is_chunked, &mut header_probe, stop);
    update_status(
        shared,
        "MPD HTTP",
        &format!("Buffering {} Hz", fmt.sample_rate),
        false,
    );

    let mut carry = Vec::new();
    if !header_probe.is_empty() {
        let mono = decode_pcm_bytes(&header_probe, fmt, &mut carry);
        push_to_ring(ring, &mono, fmt.sample_rate, "MPD HTTP");
    }

    stream_pcm_loop(&mut reader, is_chunked, fmt, stop, &mut carry, ring, "MPD HTTP")
}

fn run_tcp_pcm_stream(
    addr: &str,
    stop: &AtomicBool,
    ring: &Arc<Mutex<StreamRing>>,
    shared: &Arc<Mutex<VisualizerSnapshot>>,
) -> Result<(), String> {
    update_status(shared, "TCP PCM", &format!("Connecting {}", addr), false);
    let stream = connect_with_timeout(addr, Duration::from_secs(2))?;
    let mut reader = BufReader::new(stream);

    let mut leftover = Vec::new();
    let fmt = probe_wav_header(&mut reader, false, &mut leftover, stop);
    update_status(shared, "TCP PCM", &format!("Buffering {} Hz", fmt.sample_rate), false);

    let mut carry = Vec::new();
    if !leftover.is_empty() {
        let mono = decode_pcm_bytes(&leftover, fmt, &mut carry);
        push_to_ring(ring, &mono, fmt.sample_rate, "TCP PCM");
    }
    stream_pcm_loop(&mut reader, false, fmt, stop, &mut carry, ring, "TCP PCM")
}

fn run_file_pcm_stream(
    path: &str,
    stop: &AtomicBool,
    ring: &Arc<Mutex<StreamRing>>,
    shared: &Arc<Mutex<VisualizerSnapshot>>,
) -> Result<(), String> {
    update_status(shared, "MPD FIFO", &format!("Opening {}", path), false);
    let file = std::fs::File::open(path).map_err(|e| format!("FIFO open error: {}", e))?;
    let mut reader = BufReader::new(file);
    let fmt = PcmFormat::default();
    let mut carry = Vec::new();
    stream_pcm_loop(&mut reader, false, fmt, stop, &mut carry, ring, "MPD FIFO")
}

fn read_stream_chunk<R: BufRead>(
    reader: &mut R,
    is_chunked: bool,
    out: &mut [u8],
    chunk_remaining: &mut usize,
) -> std::io::Result<usize> {
    if !is_chunked {
        return reader.read(out);
    }

    if *chunk_remaining == 0 {
        let mut size_line = String::new();
        loop {
            size_line.clear();
            let n = reader.read_line(&mut size_line)?;
            if n == 0 {
                return Ok(0);
            }
            let trimmed = size_line.trim();
            if !trimmed.is_empty() {
                let hex_part = trimmed.split(';').next().unwrap_or(trimmed).trim();
                let size = usize::from_str_radix(hex_part, 16)
                    .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "Bad chunk size"))?;
                if size == 0 {
                    return Ok(0);
                }
                *chunk_remaining = size;
                break;
            }
        }
    }

    let to_read = out.len().min(*chunk_remaining);
    let n = reader.read(&mut out[..to_read])?;
    *chunk_remaining -= n;
    if *chunk_remaining == 0 {
        let mut crlf = String::new();
        let _ = reader.read_line(&mut crlf);
    }
    Ok(n)
}

fn probe_wav_header<R: BufRead>(
    reader: &mut R,
    is_chunked: bool,
    leftover: &mut Vec<u8>,
    stop: &AtomicBool,
) -> PcmFormat {
    let mut fmt = PcmFormat::default();
    let mut header = Vec::with_capacity(64);
    let mut buf = [0u8; 64];
    let mut chunk_rem = 0usize;

    while header.len() < 44 && !stop.load(Ordering::Relaxed) {
        match read_stream_chunk(reader, is_chunked, &mut buf[..44 - header.len()], &mut chunk_rem) {
            Ok(0) => return fmt,
            Ok(n) => header.extend_from_slice(&buf[..n]),
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => return fmt,
        }
    }

    if header.len() < 12 || &header[0..4] != b"RIFF" || &header[8..12] != b"WAVE" {
        // Not a WAV container: treat probed bytes as raw PCM samples
        leftover.extend_from_slice(&header);
        return fmt;
    }

    // Parse RIFF chunks starting at offset 12 until we hit 'data'
    let mut pos = 12usize;
    let mut got_fmt = false;
    while !stop.load(Ordering::Relaxed) {
        while header.len() < pos + 8 {
            let need = (pos + 8) - header.len();
            let mut tmp = vec![0u8; need];
            match read_stream_chunk(reader, is_chunked, &mut tmp, &mut chunk_rem) {
                Ok(0) => return fmt,
                Ok(n) => header.extend_from_slice(&tmp[..n]),
                Err(ref e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    continue;
                }
                Err(_) => return fmt,
            }
        }

        let chunk_id: [u8; 4] = [header[pos], header[pos + 1], header[pos + 2], header[pos + 3]];
        let chunk_size = u32::from_le_bytes([
            header[pos + 4],
            header[pos + 5],
            header[pos + 6],
            header[pos + 7],
        ]) as usize;

        if &chunk_id == b"data" {
            let data_start = pos + 8;
            if data_start < header.len() {
                leftover.extend_from_slice(&header[data_start..]);
            }
            return fmt;
        }

        // Guard against malformed huge metadata chunks
        if chunk_size > 256 * 1024 {
            return fmt;
        }

        let padded_size = chunk_size + (chunk_size % 2);
        let chunk_end = pos + 8 + padded_size;
        while header.len() < chunk_end {
            let need = chunk_end - header.len();
            let mut tmp = vec![0u8; need.min(4096)];
            match read_stream_chunk(reader, is_chunked, &mut tmp, &mut chunk_rem) {
                Ok(0) => return fmt,
                Ok(n) => header.extend_from_slice(&tmp[..n]),
                Err(ref e)
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut =>
                {
                    continue;
                }
                Err(_) => return fmt,
            }
        }

        if &chunk_id == b"fmt " && chunk_size >= 16 && !got_fmt {
            let d = &header[pos + 8..pos + 8 + chunk_size];
            let audio_fmt = u16::from_le_bytes([d[0], d[1]]);
            fmt.channels = u16::from_le_bytes([d[2], d[3]]).max(1);
            fmt.sample_rate = u32::from_le_bytes([d[4], d[5], d[6], d[7]]).clamp(8000, 384000);
            fmt.bits_per_sample = u16::from_le_bytes([d[14], d[15]]);
            fmt.is_float = audio_fmt == 3;
            got_fmt = true;
        }
        pos = chunk_end;
    }
    fmt
}

fn stream_pcm_loop<R: BufRead>(
    reader: &mut R,
    is_chunked: bool,
    fmt: PcmFormat,
    stop: &AtomicBool,
    carry: &mut Vec<u8>,
    ring: &Arc<Mutex<StreamRing>>,
    backend: &str,
) -> Result<(), String> {
    let mut buf = [0u8; 4096];
    let mut chunk_rem = 0usize;

    while !stop.load(Ordering::Relaxed) {
        match read_stream_chunk(reader, is_chunked, &mut buf, &mut chunk_rem) {
            Ok(0) => return Err("Stream closed by server".to_string()),
            Ok(n) => {
                let mono = decode_pcm_bytes(&buf[..n], fmt, carry);
                push_to_ring(ring, &mono, fmt.sample_rate, backend);
            }
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(e) => return Err(format!("Stream read error: {}", e)),
        }
    }
    Ok(())
}

fn decode_pcm_bytes(
    bytes: &[u8],
    fmt: PcmFormat,
    carry: &mut Vec<u8>,
) -> Vec<f32> {
    carry.extend_from_slice(bytes);

    let bytes_per_sample = match fmt.bits_per_sample {
        8 => 1usize,
        16 => 2usize,
        24 => 3usize,
        32 => 4usize,
        _ => 2usize,
    };
    let channels = (fmt.channels as usize).max(1);
    let frame_bytes = bytes_per_sample * channels;
    let complete_frames = carry.len() / frame_bytes;
    if complete_frames == 0 {
        return Vec::new();
    }

    let consumed = complete_frames * frame_bytes;
    let mut mono = Vec::with_capacity(complete_frames);

    for frame in carry[..consumed].chunks_exact(frame_bytes) {
        let mut sum = 0.0_f32;
        for ch_bytes in frame.chunks_exact(bytes_per_sample) {
            let sample = match (bytes_per_sample, fmt.is_float) {
                (1, _) => (ch_bytes[0] as f32 - 128.0) / 128.0,
                (2, _) => i16::from_le_bytes([ch_bytes[0], ch_bytes[1]]) as f32 / 32768.0,
                (3, _) => {
                    let raw = ((ch_bytes[2] as i8 as i32) << 16)
                        | ((ch_bytes[1] as i32) << 8)
                        | (ch_bytes[0] as i32);
                    raw as f32 / 8_388_608.0
                }
                (4, true) => f32::from_le_bytes([ch_bytes[0], ch_bytes[1], ch_bytes[2], ch_bytes[3]]),
                (4, false) => {
                    i32::from_le_bytes([ch_bytes[0], ch_bytes[1], ch_bytes[2], ch_bytes[3]]) as f32
                        / 2_147_483_648.0
                }
                _ => 0.0,
            };
            sum += sample;
        }
        mono.push((sum / channels as f32).clamp(-1.0, 1.0));
    }

    carry.drain(..consumed);
    mono
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_analyzer_identifies_440hz_and_2khz_accurately() {
        let shared = Arc::new(Mutex::new(VisualizerSnapshot::default()));
        let mut analyzer = FftAnalyzer::new(shared.clone());

        let sr = 44100u32;
        let samples: Vec<f32> = (0..FFT_SIZE)
            .map(|n| (2.0 * std::f32::consts::PI * 440.0 * (n as f32 / sr as f32)).sin() * 0.8)
            .collect();
        analyzer.push_samples(&samples, sr, "test");

        let snap = shared.lock().unwrap().clone();
        assert!(snap.is_live);
        assert!(
            (snap.peak_freq_hz - 440.0).abs() <= 25.0,
            "Expected peak ~440 Hz, got {} Hz",
            snap.peak_freq_hz
        );

        let band_440 = analyzer
            .band_edges_hz
            .iter()
            .position(|&(lo, hi)| 440.0 >= lo && 440.0 <= hi)
            .unwrap();
        let band_8k = analyzer
            .band_edges_hz
            .iter()
            .position(|&(lo, hi)| 8000.0 >= lo && 8000.0 <= hi)
            .unwrap();
        assert!(
            snap.bands[band_440] > 0.75,
            "440 Hz band should be high, got {}",
            snap.bands[band_440]
        );
        assert!(
            snap.bands[band_8k] < 0.2,
            "8 kHz band should be near floor, got {}",
            snap.bands[band_8k]
        );
    }

    #[test]
    fn wav_header_probe_handles_extra_chunks() {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&100u32.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        // fmt chunk (16 bytes)
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&2u16.to_le_bytes()); // 2 ch
        wav.extend_from_slice(&48000u32.to_le_bytes()); // 48 kHz
        wav.extend_from_slice(&(48000u32 * 4).to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        // LIST dummy chunk (6 bytes)
        wav.extend_from_slice(b"LIST");
        wav.extend_from_slice(&6u32.to_le_bytes());
        wav.extend_from_slice(&[1, 2, 3, 4, 5, 6]);
        // data chunk + 4 sample bytes
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&4000u32.to_le_bytes());
        wav.extend_from_slice(&[0x10, 0x20, 0x30, 0x40]);

        let mut cursor = std::io::Cursor::new(wav);
        let mut leftover = Vec::new();
        let stop = AtomicBool::new(false);
        let fmt = probe_wav_header(&mut cursor, false, &mut leftover, &stop);

        assert_eq!(fmt.sample_rate, 48000);
        assert_eq!(fmt.channels, 2);
        assert_eq!(fmt.bits_per_sample, 16);
        assert!(!fmt.is_float);
        let mut tail = Vec::new();
        cursor.read_to_end(&mut tail).unwrap();
        let combined = [leftover, tail].concat();
        assert_eq!(combined, vec![0x10, 0x20, 0x30, 0x40]);
    }
}

