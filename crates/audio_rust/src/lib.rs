mod decoder;
mod dsp;
pub mod gdrive_stream;
pub mod loudness;
pub mod stream;
#[cfg(windows)]
mod wasapi_exclusive;
pub mod wsola;

pub use gdrive_stream::{
    download_cloud_track_complete, CloudMediaResolver, CloudStreamSpec, CLOUD_BLOCK_SIZE,
};
pub use loudness::analyze_track_loudness;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, Stream, StreamConfig};
use decoder::OpenedDecoder;
use dsp::{compute_replaygain_linear, soft_limit, StereoEqualizer};
use rubato::{
    Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
};
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tonedeaf_core::traits::{
    AudioDeviceInfo, CoreError, LiveStreamSnapshot, ParametricBand, PlaybackStateSnapshot,
    PlaybackStatus, SignalPathSnapshot,
};
use tonedeaf_core::AudioBackend;
use wsola::StereoWsola;

#[derive(Debug, Clone, Copy)]
pub(crate) struct StereoFrame {
    gen_id: u64,
    track_seq: u64,
    l: f32,
    r: f32,
}

#[derive(Debug, Clone)]
struct TrackMetaEntry {
    seq: u64,
    uri: String,
    duration_ms: u64,
}

enum EngineCommand {
    PlayUri { uri: String, gen_id: u64, seq: u64 },
    PlayLiveStream { url: String, user_agent: String, gen_id: u64, seq: u64 },
    QueueNext { uri: Option<String> },
    Pause,
    Resume,
    Stop { gen_id: u64 },
    SeekMs { position_ms: u64, gen_id: u64 },
    SelectDevice { device_id: Option<String> },
    SetPlaybackSpeed(f32),
    SetExclusiveMode(bool),
    Shutdown,
}

pub(crate) const SPECTRUM_FFT_SIZE: usize = 2048;

pub(crate) struct SharedAudioState {
    status: AtomicU8,
    generation: AtomicU64,
    next_track_seq: AtomicU64,
    playing_track_seq: AtomicU64,
    gapless_transitions: AtomicU64,
    played_frames: AtomicU64,
    played_ms_fp: AtomicU64,
    device_sample_rate: AtomicU32,
    volume_bits: AtomicU32,
    volume_curve_exp: AtomicBool,
    playback_speed_bits: AtomicU32,
    crossfade_ms: AtomicU32,
    active_rg_bits: AtomicU32,
    next_rg_bits: AtomicU32,
    eq_enabled: AtomicBool,
    eq_generation: AtomicU64,
    eq_gains_bits: [AtomicU32; 10],
    eq_mode_parametric: AtomicBool,
    eq_preamp_bits: AtomicU32,
    eq_parametric_bands: Mutex<Vec<ParametricBand>>,
    source_codec: Mutex<Option<String>>,
    source_sample_rate: AtomicU32,
    source_bit_depth: AtomicU32,
    source_channels: AtomicU32,
    output_device_name: Mutex<String>,
    output_sample_format: Mutex<String>,
    output_bit_depth: AtomicU32,
    output_mode: Mutex<String>,
    exclusive_mode: AtomicBool,
    limiter_active: AtomicBool,
    eof_reached: AtomicBool,
    device_lost: AtomicBool,
    track_meta_queue: Mutex<VecDeque<TrackMetaEntry>>,
    live_mode: AtomicBool,
    live_underrun: AtomicBool,
    live_bytes_read: Arc<AtomicU64>,
    live_reconnect_attempt: AtomicU32,
    live_state: Mutex<String>,
    live_stream_title: Arc<Mutex<Option<String>>>,
    live_error: Mutex<Option<String>>,
    live_host: Mutex<Option<String>>,
    live_cancel: Mutex<Option<Arc<AtomicBool>>>,
    cloud_buffering: Arc<AtomicBool>,
    cloud_cancel: Mutex<Option<Arc<AtomicBool>>>,
    spectrum_samples: Box<[AtomicU32; SPECTRUM_FFT_SIZE]>,
    spectrum_write_idx: AtomicUsize,
}

impl SharedAudioState {
    fn cancel_live_reader(&self) {
        if let Ok(mut guard) = self.live_cancel.lock() {
            if let Some(flag) = guard.take() {
                flag.store(true, Ordering::Release);
            }
        }
    }

    fn cancel_cloud_reader(&self) {
        self.cloud_buffering.store(false, Ordering::Release);
        if let Ok(mut guard) = self.cloud_cancel.lock() {
            if let Some(flag) = guard.take() {
                flag.store(true, Ordering::Release);
            }
        }
    }

    fn next_cloud_cancel(&self) -> Arc<AtomicBool> {
        let next = Arc::new(AtomicBool::new(false));
        if let Ok(mut guard) = self.cloud_cancel.lock() {
            if let Some(prev) = guard.take() {
                prev.store(true, Ordering::Release);
            }
            *guard = Some(Arc::clone(&next));
        }
        next
    }

    fn reset_live_meta(&self) {
        self.live_mode.store(false, Ordering::Release);
        self.live_underrun.store(false, Ordering::Release);
        self.live_bytes_read.store(0, Ordering::Release);
        self.live_reconnect_attempt.store(0, Ordering::Release);
        if let Ok(mut s) = self.live_state.lock() {
            *s = "idle".to_string();
        }
        if let Ok(mut t) = self.live_stream_title.lock() {
            *t = None;
        }
        if let Ok(mut e) = self.live_error.lock() {
            *e = None;
        }
        if let Ok(mut h) = self.live_host.lock() {
            *h = None;
        }
    }

    fn set_live_state(&self, state: &str, err: Option<String>) {
        if let Ok(mut s) = self.live_state.lock() {
            *s = state.to_string();
        }
        if let Ok(mut e) = self.live_error.lock() {
            *e = err;
        }
    }
    fn update_source_meta(
        &self,
        codec: Option<String>,
        sample_rate: u32,
        bit_depth: u32,
        channels: u32,
    ) {
        if let Ok(mut c) = self.source_codec.lock() {
            *c = codec;
        }
        self.source_sample_rate.store(sample_rate, Ordering::Release);
        self.source_bit_depth.store(bit_depth, Ordering::Release);
        self.source_channels.store(channels, Ordering::Release);
    }

    fn status_enum(&self) -> PlaybackStatus {
        match self.status.load(Ordering::Acquire) {
            1 => PlaybackStatus::Playing,
            2 => PlaybackStatus::Paused,
            _ => PlaybackStatus::Stopped,
        }
    }

    fn set_status(&self, status: PlaybackStatus) {
        let val = match status {
            PlaybackStatus::Stopped => 0,
            PlaybackStatus::Playing => 1,
            PlaybackStatus::Paused => 2,
        };
        self.status.store(val, Ordering::Release);
    }

    fn push_track_meta(&self, seq: u64, uri: String, duration_ms: u64) {
        if let Ok(mut q) = self.track_meta_queue.lock() {
            q.push_back(TrackMetaEntry {
                seq,
                uri,
                duration_ms,
            });
            while q.len() > 8 {
                q.pop_front();
            }
        }
    }

    fn clear_and_set_track_meta(&self, seq: u64, uri: String, duration_ms: u64) {
        if let Ok(mut q) = self.track_meta_queue.lock() {
            q.clear();
            q.push_back(TrackMetaEntry {
                seq,
                uri,
                duration_ms,
            });
        }
    }

    fn active_track_meta(&self) -> Option<TrackMetaEntry> {
        let seq = self.playing_track_seq.load(Ordering::Acquire);
        let q = self.track_meta_queue.lock().ok()?;
        q.iter()
            .rev()
            .find(|e| e.seq == seq)
            .or_else(|| q.back())
            .cloned()
    }
}

/// Rust-first audio playback engine (Symphonia + opus-decoder + rubato + CPAL)
/// with sample-accurate gapless handoff, equal-power crossfade, WSOLA speed, and device hotplug recovery.
pub struct RustAudioEngine {
    tx: Sender<EngineCommand>,
    shared: Arc<SharedAudioState>,
    worker_handle: Option<JoinHandle<()>>,
}

impl Default for RustAudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl RustAudioEngine {
    pub fn new() -> Self {
        Self::new_with_cloud(None)
    }

    pub fn new_with_cloud(cloud_resolver: Option<Arc<dyn CloudMediaResolver>>) -> Self {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(SharedAudioState {
            status: AtomicU8::new(0),
            generation: AtomicU64::new(1),
            next_track_seq: AtomicU64::new(1),
            playing_track_seq: AtomicU64::new(1),
            gapless_transitions: AtomicU64::new(0),
            played_frames: AtomicU64::new(0),
            played_ms_fp: AtomicU64::new(0),
            device_sample_rate: AtomicU32::new(48_000),
            volume_bits: AtomicU32::new(0.8f32.to_bits()),
            volume_curve_exp: AtomicBool::new(false),
            playback_speed_bits: AtomicU32::new(1.0f32.to_bits()),
            crossfade_ms: AtomicU32::new(0),
            active_rg_bits: AtomicU32::new(1.0f32.to_bits()),
            next_rg_bits: AtomicU32::new(1.0f32.to_bits()),
            eq_enabled: AtomicBool::new(false),
            eq_generation: AtomicU64::new(1),
            eq_gains_bits: std::array::from_fn(|_| AtomicU32::new(0.0f32.to_bits())),
            eq_mode_parametric: AtomicBool::new(false),
            eq_preamp_bits: AtomicU32::new(0.0f32.to_bits()),
            eq_parametric_bands: Mutex::new(Vec::new()),
            source_codec: Mutex::new(None),
            source_sample_rate: AtomicU32::new(0),
            source_bit_depth: AtomicU32::new(0),
            source_channels: AtomicU32::new(0),
            output_device_name: Mutex::new("Default Device".to_string()),
            output_sample_format: Mutex::new("32-bit Float".to_string()),
            output_bit_depth: AtomicU32::new(32),
            output_mode: Mutex::new("WASAPI Shared".to_string()),
            exclusive_mode: AtomicBool::new(false),
            limiter_active: AtomicBool::new(false),
            eof_reached: AtomicBool::new(false),
            device_lost: AtomicBool::new(false),
            track_meta_queue: Mutex::new(VecDeque::new()),
            live_mode: AtomicBool::new(false),
            live_underrun: AtomicBool::new(false),
            live_bytes_read: Arc::new(AtomicU64::new(0)),
            live_reconnect_attempt: AtomicU32::new(0),
            live_state: Mutex::new("idle".to_string()),
            live_stream_title: Arc::new(Mutex::new(None)),
            live_error: Mutex::new(None),
            live_host: Mutex::new(None),
            live_cancel: Mutex::new(None),
            cloud_buffering: Arc::new(AtomicBool::new(false)),
            cloud_cancel: Mutex::new(None),
            spectrum_samples: Box::new(std::array::from_fn(|_| AtomicU32::new(0.0f32.to_bits()))),
            spectrum_write_idx: AtomicUsize::new(0),
        });

        let shared_clone = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("tonedeaf-audio-decode".into())
            .spawn(move || decode_worker(rx, shared_clone, cloud_resolver))
            .expect("failed to spawn audio decode thread");

        Self {
            tx,
            shared,
            worker_handle: Some(handle),
        }
    }

    /// Monotonically increasing counter incremented whenever a pre-queued gapless track begins playing.
    pub fn gapless_transition_count(&self) -> u64 {
        self.shared.gapless_transitions.load(Ordering::Acquire)
    }
}

impl Drop for RustAudioEngine {
    fn drop(&mut self) {
        self.shared.cancel_live_reader();
        self.shared.cancel_cloud_reader();
        let _ = self.tx.send(EngineCommand::Shutdown);
        if let Some(h) = self.worker_handle.take() {
            let _ = h.join();
        }
    }
}

impl AudioBackend for RustAudioEngine {
    fn play_uri(&self, uri: &str) -> Result<(), CoreError> {
        self.shared.cancel_live_reader();
        self.shared.cancel_cloud_reader();
        self.shared.reset_live_meta();
        let gen_id = self.shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let seq = self.shared.next_track_seq.fetch_add(1, Ordering::AcqRel) + 1;
        self.shared.playing_track_seq.store(seq, Ordering::Release);
        self.shared.clear_and_set_track_meta(seq, uri.to_string(), 0);
        self.shared.played_frames.store(0, Ordering::Release);
        self.shared.played_ms_fp.store(0, Ordering::Release);
        self.shared.eof_reached.store(false, Ordering::Release);
        self.shared.set_status(PlaybackStatus::Playing);
        self.tx
            .send(EngineCommand::PlayUri {
                uri: uri.to_string(),
                gen_id,
                seq,
            })
            .map_err(|e| CoreError::Audio(format!("audio command channel closed: {e}")))
    }

    fn play_live_stream(&self, url: &str, user_agent: &str) -> Result<(), CoreError> {
        self.shared.cancel_live_reader();
        self.shared.cancel_cloud_reader();
        self.shared.reset_live_meta();
        let gen_id = self.shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let seq = self.shared.next_track_seq.fetch_add(1, Ordering::AcqRel) + 1;
        self.shared.playing_track_seq.store(seq, Ordering::Release);
        self.shared.clear_and_set_track_meta(seq, url.to_string(), 0);
        self.shared.played_frames.store(0, Ordering::Release);
        self.shared.played_ms_fp.store(0, Ordering::Release);
        self.shared.eof_reached.store(false, Ordering::Release);
        self.shared
            .active_rg_bits
            .store(1.0f32.to_bits(), Ordering::Release);
        self.shared.live_mode.store(true, Ordering::Release);
        self.shared.set_live_state("connecting", None);
        self.shared.set_status(PlaybackStatus::Playing);
        self.tx
            .send(EngineCommand::PlayLiveStream {
                url: url.to_string(),
                user_agent: user_agent.to_string(),
                gen_id,
                seq,
            })
            .map_err(|e| CoreError::Audio(format!("audio command channel closed: {e}")))
    }

    fn live_stream_state(&self) -> LiveStreamSnapshot {
        let active = self.shared.live_mode.load(Ordering::Acquire);
        let mut state = self
            .shared
            .live_state
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| "idle".to_string());
        if active && state == "playing" && self.shared.live_underrun.load(Ordering::Acquire) {
            state = "buffering".to_string();
        }
        let stream_title = self
            .shared
            .live_stream_title
            .lock()
            .ok()
            .and_then(|t| t.clone());
        let error = self.shared.live_error.lock().ok().and_then(|e| e.clone());
        let host = self.shared.live_host.lock().ok().and_then(|h| h.clone());
        LiveStreamSnapshot {
            active,
            state,
            stream_title,
            error,
            reconnect_attempt: self.shared.live_reconnect_attempt.load(Ordering::Acquire),
            bytes_read: self.shared.live_bytes_read.load(Ordering::Acquire),
            host,
        }
    }

    fn queue_next_uri(&self, uri: Option<&str>) -> Result<(), CoreError> {
        if self.shared.live_mode.load(Ordering::Acquire) {
            return Ok(());
        }
        self.tx
            .send(EngineCommand::QueueNext {
                uri: uri.map(str::to_string),
            })
            .map_err(|e| CoreError::Audio(format!("audio command channel closed: {e}")))
    }

    fn pause(&self) -> Result<(), CoreError> {
        self.shared.cloud_buffering.store(false, Ordering::Release);
        if self.shared.status_enum() == PlaybackStatus::Playing {
            self.shared.set_status(PlaybackStatus::Paused);
            let _ = self.tx.send(EngineCommand::Pause);
        }
        Ok(())
    }

    fn resume(&self) -> Result<(), CoreError> {
        if self.shared.status_enum() == PlaybackStatus::Paused {
            self.shared.set_status(PlaybackStatus::Playing);
            let _ = self.tx.send(EngineCommand::Resume);
        }
        Ok(())
    }

    fn stop(&self) -> Result<(), CoreError> {
        self.shared.cancel_live_reader();
        self.shared.cancel_cloud_reader();
        self.shared.reset_live_meta();
        let gen_id = self.shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
        self.shared.set_status(PlaybackStatus::Stopped);
        self.shared.played_frames.store(0, Ordering::Release);
        self.shared.played_ms_fp.store(0, Ordering::Release);
        if let Ok(mut q) = self.shared.track_meta_queue.lock() {
            q.clear();
        }
        let _ = self.tx.send(EngineCommand::Stop { gen_id });
        Ok(())
    }

    fn seek_ms(&self, position_ms: u64) -> Result<(), CoreError> {
        if self.shared.live_mode.load(Ordering::Acquire) {
            return Ok(());
        }
        let gen_id = self.shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let sr = self.shared.device_sample_rate.load(Ordering::Acquire).max(1) as u64;
        let target_frames = (position_ms * sr) / 1000;
        self.shared
            .played_frames
            .store(target_frames, Ordering::Release);
        self.shared
            .played_ms_fp
            .store(position_ms.saturating_mul(1000), Ordering::Release);
        self.shared.eof_reached.store(false, Ordering::Release);
        self.tx
            .send(EngineCommand::SeekMs {
                position_ms,
                gen_id,
            })
            .map_err(|e| CoreError::Audio(format!("audio command channel closed: {e}")))
    }

    fn set_volume(&self, volume: f32) -> Result<(), CoreError> {
        let clamped = volume.clamp(0.0, 1.0);
        self.shared
            .volume_bits
            .store(clamped.to_bits(), Ordering::Release);
        Ok(())
    }

    fn set_replaygain_db(&self, gain_db: f32, peak: Option<f32>) -> Result<(), CoreError> {
        if self.shared.live_mode.load(Ordering::Acquire) {
            self.shared
                .active_rg_bits
                .store(1.0f32.to_bits(), Ordering::Release);
            return Ok(());
        }
        let linear = compute_replaygain_linear(gain_db, peak);
        self.shared
            .active_rg_bits
            .store(linear.to_bits(), Ordering::Release);
        Ok(())
    }

    fn set_next_replaygain_db(&self, gain_db: f32, peak: Option<f32>) -> Result<(), CoreError> {
        let linear = compute_replaygain_linear(gain_db, peak);
        self.shared
            .next_rg_bits
            .store(linear.to_bits(), Ordering::Release);
        Ok(())
    }

    fn set_eq_enabled(&self, enabled: bool) -> Result<(), CoreError> {
        self.shared.eq_enabled.store(enabled, Ordering::Release);
        self.shared.eq_generation.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }

    fn set_eq_bands(&self, gains_db: &[f32; 10]) -> Result<(), CoreError> {
        self.shared
            .eq_mode_parametric
            .store(false, Ordering::Release);
        for (i, &g) in gains_db.iter().enumerate() {
            self.shared.eq_gains_bits[i].store(g.clamp(-12.0, 12.0).to_bits(), Ordering::Release);
        }
        self.shared.eq_generation.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }

    fn set_parametric_eq(
        &self,
        enabled: bool,
        preamp_db: f32,
        bands: &[ParametricBand],
    ) -> Result<(), CoreError> {
        self.shared.eq_enabled.store(enabled, Ordering::Release);
        self.shared
            .eq_mode_parametric
            .store(true, Ordering::Release);
        self.shared
            .eq_preamp_bits
            .store(preamp_db.clamp(-24.0, 12.0).to_bits(), Ordering::Release);
        if let Ok(mut guard) = self.shared.eq_parametric_bands.lock() {
            *guard = bands.to_vec();
        }
        self.shared.eq_generation.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }

    fn set_exclusive_mode(&self, enabled: bool) -> Result<(), CoreError> {
        self.shared.exclusive_mode.store(enabled, Ordering::Release);
        let _ = self.tx.send(EngineCommand::SetExclusiveMode(enabled));
        Ok(())
    }

    fn spectrum_bands(&self, band_count: usize) -> Vec<f32> {
        let count = band_count.clamp(8, 64);
        if self.shared.status_enum() != PlaybackStatus::Playing {
            return vec![0.0; count];
        }
        let sr = self.shared.device_sample_rate.load(Ordering::Acquire).max(8_000) as f32;
        let write_idx = self.shared.spectrum_write_idx.load(Ordering::Acquire);
        let mut ring = [0.0f32; SPECTRUM_FFT_SIZE];
        for (i, slot) in ring.iter_mut().enumerate() {
            let pos = write_idx.wrapping_add(i) & (SPECTRUM_FFT_SIZE - 1);
            *slot = f32::from_bits(self.shared.spectrum_samples[pos].load(Ordering::Relaxed));
        }
        compute_spectrum_bands(&ring, sr, count)
    }

    fn signal_path(&self) -> SignalPathSnapshot {
        let source_sr = self.shared.source_sample_rate.load(Ordering::Acquire);
        let source_bd = self.shared.source_bit_depth.load(Ordering::Acquire);
        let source_ch = self.shared.source_channels.load(Ordering::Acquire);
        let out_sr = self.shared.device_sample_rate.load(Ordering::Acquire);
        let source_codec = self
            .shared
            .source_codec
            .lock()
            .ok()
            .and_then(|g| g.clone());
        let output_device = self
            .shared
            .output_device_name
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "Default Device".to_string());
        let output_sample_format = self
            .shared
            .output_sample_format
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "32-bit Float".to_string());
        let eq_active = self.shared.eq_enabled.load(Ordering::Acquire);
        let is_param = self.shared.eq_mode_parametric.load(Ordering::Acquire);
        let (eq_mode, eq_band_count, preamp_db) = if is_param {
            let count = self
                .shared
                .eq_parametric_bands
                .lock()
                .map(|g| g.iter().filter(|b| b.enabled).count())
                .unwrap_or(0);
            let pre = f32::from_bits(self.shared.eq_preamp_bits.load(Ordering::Acquire));
            ("parametric".to_string(), count, pre)
        } else {
            ("graphic".to_string(), 10, 0.0)
        };
        let rg_linear = f32::from_bits(self.shared.active_rg_bits.load(Ordering::Acquire));
        let replaygain_db = if (rg_linear - 1.0).abs() > 0.005 {
            Some(20.0 * rg_linear.max(0.001).log10())
        } else {
            None
        };
        let playback_speed = f32::from_bits(self.shared.playback_speed_bits.load(Ordering::Acquire));
        let limiter_active = self.shared.limiter_active.load(Ordering::Acquire);
        let output_mode = self
            .shared
            .output_mode
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "WASAPI Shared".to_string());
        let volume = f32::from_bits(self.shared.volume_bits.load(Ordering::Acquire));
        let out_bd = self.shared.output_bit_depth.load(Ordering::Acquire);
        let resampled = source_sr > 0 && out_sr > 0 && source_sr != out_sr;
        let bit_perfect = output_mode == "WASAPI Exclusive"
            && source_sr > 0
            && !resampled
            && !eq_active
            && replaygain_db.is_none()
            && !limiter_active
            && (volume - 1.0).abs() < 1e-4
            && (playback_speed - 1.0).abs() < 0.005
            && (source_bd == 0 || out_bd == 0 || out_bd >= source_bd);

        SignalPathSnapshot {
            source_codec,
            source_sample_rate: (source_sr > 0).then_some(source_sr),
            source_bit_depth: (source_bd > 0).then_some(source_bd),
            source_channels: (source_ch > 0).then_some(source_ch as u16),
            resampled,
            output_sample_rate: out_sr,
            output_device,
            output_sample_format,
            eq_active,
            eq_mode,
            eq_band_count,
            preamp_db,
            replaygain_db,
            playback_speed,
            limiter_active,
            output_mode,
            bit_perfect,
        }
    }

    fn set_volume_curve_exponential(&self, enabled: bool) -> Result<(), CoreError> {
        self.shared
            .volume_curve_exp
            .store(enabled, Ordering::Release);
        Ok(())
    }

    fn set_playback_speed(&self, speed: f32) -> Result<(), CoreError> {
        if self.shared.live_mode.load(Ordering::Acquire) {
            return Ok(());
        }
        let clamped = speed.clamp(0.5, 2.0);
        self.shared
            .playback_speed_bits
            .store(clamped.to_bits(), Ordering::Release);
        let _ = self.tx.send(EngineCommand::SetPlaybackSpeed(clamped));
        Ok(())
    }

    fn set_crossfade_ms(&self, ms: u32) -> Result<(), CoreError> {
        self.shared
            .crossfade_ms
            .store(ms.min(12_000), Ordering::Release);
        Ok(())
    }

    fn list_output_devices(&self) -> Result<Vec<AudioDeviceInfo>, CoreError> {
        let host = cpal::default_host();
        let default_name = host.default_output_device().and_then(|d| d.name().ok());
        let devices = host
            .output_devices()
            .map_err(|e| CoreError::Audio(format!("device enumeration failed: {e}")))?;

        let mut out = Vec::new();
        for dev in devices {
            if let Ok(name) = dev.name() {
                let is_default = default_name.as_deref() == Some(name.as_str());
                out.push(AudioDeviceInfo {
                    id: name.clone(),
                    name,
                    is_default,
                });
            }
        }
        Ok(out)
    }

    fn select_output_device(&self, device_id: Option<&str>) -> Result<(), CoreError> {
        self.tx
            .send(EngineCommand::SelectDevice {
                device_id: device_id.map(str::to_string),
            })
            .map_err(|e| CoreError::Audio(format!("audio command channel closed: {e}")))
    }

    fn gapless_transition_count(&self) -> u64 {
        self.shared.gapless_transitions.load(Ordering::Acquire)
    }

    fn is_buffering(&self) -> bool {
        self.shared.cloud_buffering.load(Ordering::Acquire)
    }

    fn state(&self) -> PlaybackStateSnapshot {
        let meta = self.shared.active_track_meta();
        let duration_ms = meta.as_ref().map(|m| m.duration_ms).unwrap_or(0);
        let pos_ms = (self.shared.played_ms_fp.load(Ordering::Acquire) / 1000)
            .min(if duration_ms > 0 { duration_ms } else { u64::MAX });
        PlaybackStateSnapshot {
            status: self.shared.status_enum(),
            current_uri: meta.map(|m| m.uri),
            position_ms: pos_ms,
            duration_ms,
            volume: f32::from_bits(self.shared.volume_bits.load(Ordering::Acquire)),
        }
    }
}

#[allow(dead_code)]
enum OutputHandle {
    Cpal(Stream),
    #[cfg(windows)]
    WasapiExclusive(wasapi_exclusive::WasapiExclusiveOutput),
}

struct OutputPipeline {
    _stream: OutputHandle,
    device_name: String,
    sample_rate: u32,
    producer: rtrb::Producer<StereoFrame>,
}

fn build_output(
    device_name: Option<&str>,
    desired_sample_rate: u32,
    exclusive_requested: bool,
    shared: Arc<SharedAudioState>,
) -> Result<OutputPipeline, CoreError> {
    #[cfg(windows)]
    if exclusive_requested {
        match wasapi_exclusive::open_wasapi_exclusive(
            device_name,
            desired_sample_rate,
            Arc::clone(&shared),
        ) {
            Ok(mut excl) => {
                let (dummy_prod, _) = rtrb::RingBuffer::<StereoFrame>::new(1);
                let producer = std::mem::replace(&mut excl.producer, dummy_prod);
                let dev_name = excl.device_name.clone();
                let sr = excl.sample_rate;
                return Ok(OutputPipeline {
                    _stream: OutputHandle::WasapiExclusive(excl),
                    device_name: dev_name,
                    sample_rate: sr,
                    producer,
                });
            }
            Err(e) => {
                eprintln!("WASAPI Exclusive fallback to shared mode: {e}");
                let pipe = build_cpal_output(device_name, Arc::clone(&shared))?;
                if let Ok(mut m) = shared.output_mode.lock() {
                    *m = "WASAPI Shared (Exclusive unavailable)".to_string();
                }
                return Ok(pipe);
            }
        }
    }
    let _ = desired_sample_rate;
    let _ = exclusive_requested;
    if let Ok(mut m) = shared.output_mode.lock() {
        *m = "WASAPI Shared".to_string();
    }
    build_cpal_output(device_name, shared)
}

fn build_cpal_output(
    device_name: Option<&str>,
    shared: Arc<SharedAudioState>,
) -> Result<OutputPipeline, CoreError> {
    let host = cpal::default_host();
    let device: Device = match device_name {
        Some(target) => host
            .output_devices()
            .map_err(|e| CoreError::Audio(format!("failed to list output devices: {e}")))?
            .find(|d| d.name().ok().as_deref() == Some(target))
            .or_else(|| host.default_output_device()),
        None => host.default_output_device(),
    }
    .ok_or_else(|| CoreError::Audio("no audio output device available".into()))?;

    let actual_name = device.name().unwrap_or_else(|_| "Default Device".into());
    let default_cfg = device
        .default_output_config()
        .map_err(|e| CoreError::Audio(format!("no default output config: {e}")))?;

    let sample_rate = default_cfg.sample_rate().0;
    let out_channels = default_cfg.channels().max(1) as usize;
    let stream_cfg = StreamConfig {
        channels: default_cfg.channels(),
        sample_rate: default_cfg.sample_rate(),
        buffer_size: cpal::BufferSize::Default,
    };

    let prev_sr = shared
        .device_sample_rate
        .swap(sample_rate, Ordering::AcqRel);
    if let Ok(mut dev_name) = shared.output_device_name.lock() {
        *dev_name = actual_name.clone();
    }
    if let Ok(mut fmt_name) = shared.output_sample_format.lock() {
        *fmt_name = match default_cfg.sample_format() {
            SampleFormat::F32 => "32-bit Float",
            SampleFormat::I16 => "16-bit Int",
            SampleFormat::U16 => "16-bit Uint",
            _ => "PCM",
        }
        .to_string();
    }
    shared.output_bit_depth.store(
        match default_cfg.sample_format() {
            SampleFormat::I16 | SampleFormat::U16 => 16,
            _ => 32,
        },
        Ordering::Release,
    );
    if prev_sr > 0 && prev_sr != sample_rate {
        let prev_frames = shared.played_frames.load(Ordering::Acquire);
        let scaled = (prev_frames * sample_rate as u64) / prev_sr as u64;
        shared.played_frames.store(scaled, Ordering::Release);
    }

    let ring_capacity = (sample_rate as usize) * 3;
    let rebuffer_min = (sample_rate as usize) / 2;
    let (producer, mut consumer) = rtrb::RingBuffer::<StereoFrame>::new(ring_capacity);

    let err_shared = Arc::clone(&shared);
    let err_fn = move |err| {
        eprintln!("CPAL stream error (marking device lost for recovery): {err}");
        err_shared.device_lost.store(true, Ordering::Release);
    };

    let cb_shared = Arc::clone(&shared);
    let ramp_step = 1.0f32 / ((sample_rate as f32 * 0.020).max(64.0));
    let mut current_gain = 0.0f32;
    let mut current_rg = f32::from_bits(shared.active_rg_bits.load(Ordering::Acquire));
    let mut last_gen = 0u64;
    let mut cb_track_seq = shared.playing_track_seq.load(Ordering::Acquire);
    let mut eq = StereoEqualizer::new(sample_rate);
    let mut last_eq_gen = 0u64;
    let mut live_rebuffering = false;

    let stream = match default_cfg.sample_format() {
        SampleFormat::F32 => device.build_output_stream(
            &stream_cfg,
            move |data: &mut [f32], _| {
                fill_output_f32(
                    data,
                    out_channels,
                    &mut consumer,
                    &cb_shared,
                    ramp_step,
                    &mut current_gain,
                    &mut current_rg,
                    &mut last_gen,
                    &mut cb_track_seq,
                    &mut eq,
                    &mut last_eq_gen,
                    &mut live_rebuffering,
                    rebuffer_min,
                );
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => {
            let mut f32_buf = Vec::with_capacity(4096);
            device.build_output_stream(
                &stream_cfg,
                move |data: &mut [i16], _| {
                    f32_buf.resize(data.len(), 0.0f32);
                    fill_output_f32(
                        &mut f32_buf,
                        out_channels,
                        &mut consumer,
                        &cb_shared,
                        ramp_step,
                        &mut current_gain,
                        &mut current_rg,
                        &mut last_gen,
                        &mut cb_track_seq,
                        &mut eq,
                        &mut last_eq_gen,
                        &mut live_rebuffering,
                        rebuffer_min,
                    );
                    for (dst, src) in data.iter_mut().zip(f32_buf.iter()) {
                        *dst = (src.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                    }
                },
                err_fn,
                None,
            )
        }
        other => {
            return Err(CoreError::Audio(format!(
                "unsupported output sample format: {other:?}"
            )));
        }
    }
    .map_err(|e| CoreError::Audio(format!("failed to build output stream: {e}")))?;

    stream
        .play()
        .map_err(|e| CoreError::Audio(format!("failed to start audio stream: {e}")))?;

    Ok(OutputPipeline {
        _stream: OutputHandle::Cpal(stream),
        device_name: actual_name,
        sample_rate,
        producer,
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_output_f32(
    data: &mut [f32],
    out_channels: usize,
    consumer: &mut rtrb::Consumer<StereoFrame>,
    shared: &SharedAudioState,
    ramp_step: f32,
    current_gain: &mut f32,
    current_rg: &mut f32,
    last_gen: &mut u64,
    cb_track_seq: &mut u64,
    eq: &mut StereoEqualizer,
    last_eq_gen: &mut u64,
    live_rebuffering: &mut bool,
    rebuffer_min: usize,
) {
    let eq_gen = shared.eq_generation.load(Ordering::Acquire);
    if eq_gen != *last_eq_gen {
        let enabled = shared.eq_enabled.load(Ordering::Acquire);
        if shared.eq_mode_parametric.load(Ordering::Acquire) {
            if let Ok(bands) = shared.eq_parametric_bands.try_lock() {
                let preamp_db = f32::from_bits(shared.eq_preamp_bits.load(Ordering::Acquire));
                eq.update_parametric(enabled, preamp_db, &bands);
                *last_eq_gen = eq_gen;
            }
        } else {
            let gains: [f32; 10] = std::array::from_fn(|i| {
                f32::from_bits(shared.eq_gains_bits[i].load(Ordering::Acquire))
            });
            eq.update_gains(enabled, &gains);
            *last_eq_gen = eq_gen;
        }
    }

    let active_gen = shared.generation.load(Ordering::Acquire);
    if active_gen != *last_gen {
        *last_gen = active_gen;
        *current_gain = 0.0;
        *live_rebuffering = false;
        *current_rg = f32::from_bits(shared.active_rg_bits.load(Ordering::Acquire));
        *cb_track_seq = shared.playing_track_seq.load(Ordering::Acquire);
        while let Ok(peek) = consumer.peek() {
            if peek.gen_id != active_gen {
                let _ = consumer.pop();
            } else {
                break;
            }
        }
    }

    let status = shared.status_enum();
    let target_vol = if status == PlaybackStatus::Playing {
        let raw = f32::from_bits(shared.volume_bits.load(Ordering::Acquire)).clamp(0.0, 1.0);
        if shared.volume_curve_exp.load(Ordering::Acquire) {
            raw * raw * raw
        } else {
            raw
        }
    } else {
        0.0
    };

    let mut frames_in_current_track = 0u64;
    let mut hit_limiter = false;
    let mut spec_idx = shared.spectrum_write_idx.load(Ordering::Relaxed);
    for out_frame in data.chunks_exact_mut(out_channels) {
        if *current_gain < target_vol {
            *current_gain = (*current_gain + ramp_step).min(target_vol);
        } else if *current_gain > target_vol {
            *current_gain = (*current_gain - ramp_step).max(target_vol);
        }

        let target_rg = f32::from_bits(shared.active_rg_bits.load(Ordering::Acquire));
        if *current_rg < target_rg {
            *current_rg = (*current_rg + ramp_step).min(target_rg);
        } else if *current_rg > target_rg {
            *current_rg = (*current_rg - ramp_step).max(target_rg);
        }

        let is_live = shared.live_mode.load(Ordering::Acquire);
        if is_live && *live_rebuffering && consumer.slots() >= rebuffer_min {
            *live_rebuffering = false;
            shared.live_underrun.store(false, Ordering::Release);
        }

        let should_pull =
            (status == PlaybackStatus::Playing || *current_gain > 0.0005)
                && !(is_live && *live_rebuffering);
        let sample = if should_pull {
            let mut popped = None;
            while let Ok(frame) = consumer.pop() {
                if frame.gen_id == active_gen {
                    popped = Some(frame);
                    break;
                }
            }
            if let Some(frame) = popped {
                shared.live_underrun.store(false, Ordering::Release);
                if frame.track_seq != *cb_track_seq {
                    // Gapless handoff: promote pre-staged ReplayGain for Track B
                    *cb_track_seq = frame.track_seq;
                    frames_in_current_track = 0;
                    let next_rg = shared.next_rg_bits.load(Ordering::Acquire);
                    shared.active_rg_bits.store(next_rg, Ordering::Release);
                    shared.played_frames.store(0, Ordering::Release);
                    shared.played_ms_fp.store(0, Ordering::Release);
                    shared
                        .playing_track_seq
                        .store(frame.track_seq, Ordering::Release);
                    shared.gapless_transitions.fetch_add(1, Ordering::AcqRel);
                }
                if status == PlaybackStatus::Playing {
                    frames_in_current_track += 1;
                }
                let rg_l = frame.l * *current_rg;
                let rg_r = frame.r * *current_rg;
                let [eq_l, eq_r] = eq.process_stereo(rg_l, rg_r);
                let pre_l = eq_l * *current_gain;
                let pre_r = eq_r * *current_gain;
                if pre_l.abs() > 0.92 || pre_r.abs() > 0.92 {
                    hit_limiter = true;
                }
                [soft_limit(pre_l), soft_limit(pre_r)]
            } else {
                if status == PlaybackStatus::Playing && is_live {
                    *live_rebuffering = true;
                    shared.live_underrun.store(true, Ordering::Release);
                }
                [0.0, 0.0]
            }
        } else {
            [0.0, 0.0]
        };

        let mono = (sample[0] + sample[1]) * 0.5;
        shared.spectrum_samples[spec_idx & (SPECTRUM_FFT_SIZE - 1)]
            .store(mono.to_bits(), Ordering::Relaxed);
        spec_idx = spec_idx.wrapping_add(1);
        match out_channels {
            1 => out_frame[0] = mono,
            2 => {
                out_frame[0] = sample[0];
                out_frame[1] = sample[1];
            }
            _ => {
                out_frame[0] = sample[0];
                out_frame[1] = sample[1];
                for ch in out_frame.iter_mut().skip(2) {
                    *ch = 0.0;
                }
            }
        }
    }
    shared
        .spectrum_write_idx
        .store(spec_idx, Ordering::Release);
    shared.limiter_active.store(hit_limiter, Ordering::Release);

    if frames_in_current_track > 0 {
        shared
            .played_frames
            .fetch_add(frames_in_current_track, Ordering::AcqRel);
        let sr = shared.device_sample_rate.load(Ordering::Acquire).max(1) as f64;
        let speed = f32::from_bits(shared.playback_speed_bits.load(Ordering::Acquire)).clamp(0.5, 2.0) as f64;
        let delta_fp = ((frames_in_current_track as f64 * 1_000_000.0 * speed) / sr).round() as u64;
        shared.played_ms_fp.fetch_add(delta_fp, Ordering::AcqRel);
    }

    if status == PlaybackStatus::Playing
        && !shared.live_mode.load(Ordering::Acquire)
        && shared.eof_reached.load(Ordering::Acquire)
        && consumer.slots() == 0
    {
        shared.set_status(PlaybackStatus::Stopped);
    }
}

struct ResamplerState {
    resampler: SincFixedIn<f32>,
    src_rate: u32,
    dst_rate: u32,
    in_left: Vec<f32>,
    in_right: Vec<f32>,
    out_buf: Vec<Vec<f32>>,
    chunk_size: usize,
}

impl ResamplerState {
    fn new(src_rate: u32, dst_rate: u32) -> Result<Self, CoreError> {
        let ratio = dst_rate as f64 / src_rate as f64;
        let chunk_size = 1024;
        let params = SincInterpolationParameters {
            sinc_len: 128,
            f_cutoff: 0.95,
            interpolation: SincInterpolationType::Cubic,
            oversampling_factor: 128,
            window: WindowFunction::BlackmanHarris2,
        };
        let resampler = SincFixedIn::<f32>::new(ratio, 1.1, params, chunk_size, 2)
            .map_err(|e| CoreError::Audio(format!("resampler init failed: {e}")))?;
        let out_buf = resampler.output_buffer_allocate(true);
        Ok(Self {
            resampler,
            src_rate,
            dst_rate,
            in_left: Vec::with_capacity(chunk_size * 2),
            in_right: Vec::with_capacity(chunk_size * 2),
            out_buf,
            chunk_size,
        })
    }

    fn reset(&mut self) {
        self.in_left.clear();
        self.in_right.clear();
        self.resampler.reset();
    }

    fn push_and_process(
        &mut self,
        frames: &[[f32; 2]],
        out: &mut Vec<[f32; 2]>,
    ) -> Result<(), CoreError> {
        for &[l, r] in frames {
            self.in_left.push(l);
            self.in_right.push(r);
        }

        while self.in_left.len() >= self.chunk_size {
            let chunk = [
                &self.in_left[..self.chunk_size],
                &self.in_right[..self.chunk_size],
            ];
            let (_, out_frames) = self
                .resampler
                .process_into_buffer(&chunk, &mut self.out_buf, None)
                .map_err(|e| CoreError::Audio(format!("resample failed: {e}")))?;
            for i in 0..out_frames {
                out.push([self.out_buf[0][i], self.out_buf[1][i]]);
            }
            self.in_left.drain(..self.chunk_size);
            self.in_right.drain(..self.chunk_size);
        }
        Ok(())
    }

    fn flush(&mut self, out: &mut Vec<[f32; 2]>) -> Result<(), CoreError> {
        let remaining = self.in_left.len();
        if remaining == 0 {
            return Ok(());
        }
        let expected_out = ((remaining as f64 * self.dst_rate as f64) / self.src_rate as f64)
            .ceil() as usize;
        self.in_left.resize(self.chunk_size, 0.0);
        self.in_right.resize(self.chunk_size, 0.0);
        let chunk = [
            &self.in_left[..self.chunk_size],
            &self.in_right[..self.chunk_size],
        ];
        let (_, out_frames) = self
            .resampler
            .process_into_buffer(&chunk, &mut self.out_buf, None)
            .map_err(|e| CoreError::Audio(format!("resample flush failed: {e}")))?;
        for i in 0..out_frames.min(expected_out) {
            out.push([self.out_buf[0][i], self.out_buf[1][i]]);
        }
        self.in_left.clear();
        self.in_right.clear();
        Ok(())
    }
}

struct CrossfadeState {
    next_dec: OpenedDecoder,
    next_resampler: Option<ResamplerState>,
    next_seq: u64,
    total_frames: u64,
    mixed_frames: u64,
    handed_off_seq: bool,
    a_eof: bool,
    b_eof: bool,
    b_buf: Vec<[f32; 2]>,
}

fn open_live_decoder(
    url: &str,
    user_agent: &str,
    out_sr: u32,
    shared: &Arc<SharedAudioState>,
) -> Result<(OpenedDecoder, Option<ResamplerState>), CoreError> {
    shared.cancel_live_reader();
    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut guard) = shared.live_cancel.lock() {
        *guard = Some(Arc::clone(&cancel));
    }
    shared.set_live_state("buffering", None);
    let opened = stream::open_live_stream(
        url,
        user_agent,
        Arc::clone(&shared.live_stream_title),
        Arc::clone(&shared.live_bytes_read),
        cancel,
    )?;
    if let Ok(mut h) = shared.live_host.lock() {
        *h = Some(opened.host.clone());
    }
    let dec = OpenedDecoder::open_stream(Box::new(opened.source), opened.hint_ext.as_deref())?;
    let res = if dec.sample_rate != out_sr {
        ResamplerState::new(dec.sample_rate, out_sr).ok()
    } else {
        None
    };
    Ok((dec, res))
}

fn decode_worker(
    rx: Receiver<EngineCommand>,
    shared: Arc<SharedAudioState>,
    cloud_resolver: Option<Arc<dyn CloudMediaResolver>>,
) {
    let mut selected_device: Option<String> = None;
    let mut output: Option<OutputPipeline> = None;
    let mut decoder: Option<OpenedDecoder> = None;
    let mut resampler: Option<ResamplerState> = None;
    let mut live_stream_cfg: Option<(String, String)> = None;
    let mut wsola = StereoWsola::new();
    wsola.set_speed(f32::from_bits(
        shared.playback_speed_bits.load(Ordering::Acquire),
    ));
    let mut crossfade_next: Option<CrossfadeState> = None;
    let mut decoded_source_frames_a: u64 = 0;
    let mut queued_next_uri: Option<String> = None;
    let mut prewarmed_next_uri: Option<String> = None;
    let mut prewarm_cancel: Option<Arc<AtomicBool>> = None;
    let mut active_gen = shared.generation.load(Ordering::Acquire);
    let mut decode_seq = shared.playing_track_seq.load(Ordering::Acquire);

    let mut raw_frames: Vec<[f32; 2]> = Vec::with_capacity(4096);
    let mut raw_frames_b: Vec<[f32; 2]> = Vec::with_capacity(4096);
    let mut stage_a: Vec<[f32; 2]> = Vec::with_capacity(4096);
    let mut wsola_out: Vec<[f32; 2]> = Vec::with_capacity(4096);
    let mut ready_frames: Vec<(u64, [f32; 2])> = Vec::with_capacity(4096);
    let mut pending_idx = 0usize;
    let mut last_device_poll = Instant::now();

    loop {
        let poll_timeout = if decoder.is_some()
            && !shared.eof_reached.load(Ordering::Acquire)
            && shared.status_enum() == PlaybackStatus::Playing
        {
            Duration::ZERO
        } else {
            Duration::from_millis(20)
        };

        let mut cmds = Vec::new();
        if let Ok(cmd) = rx.recv_timeout(poll_timeout) {
            cmds.push(cmd);
            while let Ok(more) = rx.try_recv() {
                cmds.push(more);
            }
        }

        for cmd in cmds {
            match cmd {
                EngineCommand::Shutdown => return,
                EngineCommand::Pause | EngineCommand::Resume => {}
                EngineCommand::SetPlaybackSpeed(speed) => {
                    wsola.set_speed(speed);
                }
                EngineCommand::QueueNext { uri } => {
                    if queued_next_uri != uri {
                        if let Some(cancel) = prewarm_cancel.take() {
                            cancel.store(true, Ordering::Release);
                        }
                        prewarmed_next_uri = None;
                    }
                    queued_next_uri = uri;
                }
                EngineCommand::Stop { gen_id } => {
                    active_gen = gen_id;
                    live_stream_cfg = None;
                    decoder = None;
                    resampler = None;
                    crossfade_next = None;
                    decoded_source_frames_a = 0;
                    wsola.reset();
                    queued_next_uri = None;
                    if let Some(cancel) = prewarm_cancel.take() {
                        cancel.store(true, Ordering::Release);
                    }
                    prewarmed_next_uri = None;
                    shared.cancel_cloud_reader();
                    shared.update_source_meta(None, 0, 0, 0);
                    shared.limiter_active.store(false, Ordering::Release);
                    ready_frames.clear();
                    pending_idx = 0;
                }
                EngineCommand::SelectDevice { device_id } => {
                    selected_device = device_id;
                    if output.is_some() {
                        let desired_sr = decoder.as_ref().map(|d| d.sample_rate).unwrap_or(48_000);
                        let excl = shared.exclusive_mode.load(Ordering::Acquire);
                        if excl {
                            drop(output.take());
                        }
                        let next_out = build_output(
                            selected_device.as_deref(),
                            desired_sr,
                            excl,
                            Arc::clone(&shared),
                        )
                        .or_else(|_| {
                            if excl {
                                build_output(
                                    selected_device.as_deref(),
                                    desired_sr,
                                    false,
                                    Arc::clone(&shared),
                                )
                            } else {
                                Err(CoreError::Audio("output init failed".into()))
                            }
                        });
                        if let Ok(new_out) = next_out {
                            let new_rate = new_out.sample_rate;
                            output = Some(new_out);
                            if let Some(dec) = decoder.as_ref() {
                                resampler = if dec.sample_rate != new_rate {
                                    ResamplerState::new(dec.sample_rate, new_rate).ok()
                                } else {
                                    None
                                };
                            }
                        }
                    }
                }
                EngineCommand::SetExclusiveMode(enabled) => {
                    if output.is_some() {
                        let desired_sr = decoder.as_ref().map(|d| d.sample_rate).unwrap_or(48_000);
                        drop(output.take());
                        let next_out = build_output(
                            selected_device.as_deref(),
                            desired_sr,
                            enabled,
                            Arc::clone(&shared),
                        )
                        .or_else(|_| {
                            if enabled {
                                build_output(
                                    selected_device.as_deref(),
                                    desired_sr,
                                    false,
                                    Arc::clone(&shared),
                                )
                            } else {
                                Err(CoreError::Audio("output init failed".into()))
                            }
                        });
                        if let Ok(new_out) = next_out {
                            let new_rate = new_out.sample_rate;
                            output = Some(new_out);
                            if let Some(dec) = decoder.as_ref() {
                                resampler = if dec.sample_rate != new_rate {
                                    ResamplerState::new(dec.sample_rate, new_rate).ok()
                                } else {
                                    None
                                };
                            }
                        }
                    }
                }
                EngineCommand::PlayUri { uri, gen_id, seq } => {
                    active_gen = gen_id;
                    decode_seq = seq;
                    live_stream_cfg = None;
                    crossfade_next = None;
                    decoded_source_frames_a = 0;
                    prewarmed_next_uri = None;
                    wsola.set_speed(f32::from_bits(
                        shared.playback_speed_bits.load(Ordering::Acquire),
                    ));
                    wsola.reset();
                    ready_frames.clear();
                    pending_idx = 0;

                    if uri.starts_with("gdrive://") {
                        shared.cloud_buffering.store(true, Ordering::Release);
                    }
                    drop(decoder.take());
                    drop(resampler.take());
                    let cloud_cancel = shared.next_cloud_cancel();
                    let open_res = OpenedDecoder::open_with_resolver(
                        &uri,
                        cloud_resolver.as_ref(),
                        Arc::clone(&shared.cloud_buffering),
                        cloud_cancel,
                    );
                    shared.cloud_buffering.store(false, Ordering::Release);

                    match open_res {
                        Ok(dec) => {
                            shared.update_source_meta(
                                Some(dec.codec_name.clone()),
                                dec.sample_rate,
                                dec.bit_depth.unwrap_or(0),
                                dec._channels as u32,
                            );
                            shared.clear_and_set_track_meta(seq, uri, dec.duration_ms);
                            let excl = shared.exclusive_mode.load(Ordering::Acquire);
                            if output.is_none() {
                                let built = build_output(
                                    selected_device.as_deref(),
                                    dec.sample_rate,
                                    excl,
                                    Arc::clone(&shared),
                                )
                                .or_else(|e| {
                                    if excl {
                                        build_output(
                                            selected_device.as_deref(),
                                            dec.sample_rate,
                                            false,
                                            Arc::clone(&shared),
                                        )
                                    } else {
                                        Err(e)
                                    }
                                });
                                match built {
                                    Ok(o) => output = Some(o),
                                    Err(e) => {
                                        eprintln!("Audio output init error: {e}");
                                        shared.set_status(PlaybackStatus::Stopped);
                                        continue;
                                    }
                                }
                            } else if excl
                                && output.as_ref().map(|o| o.sample_rate) != Some(dec.sample_rate)
                            {
                                // Follow Track: switch exclusive DAC sample rate to match source track
                                drop(output.take());
                                let built = build_output(
                                    selected_device.as_deref(),
                                    dec.sample_rate,
                                    true,
                                    Arc::clone(&shared),
                                )
                                .or_else(|_| {
                                    build_output(
                                        selected_device.as_deref(),
                                        dec.sample_rate,
                                        false,
                                        Arc::clone(&shared),
                                    )
                                });
                                if let Ok(new_out) = built {
                                    output = Some(new_out);
                                }
                            }
                            let out_sr = output.as_ref().map(|o| o.sample_rate).unwrap_or(48_000);
                            resampler = if dec.sample_rate != out_sr {
                                ResamplerState::new(dec.sample_rate, out_sr).ok()
                            } else {
                                None
                            };
                            decoder = Some(dec);
                        }
                        Err(e) => {
                            eprintln!("Audio open error: {e}");
                            decoder = None;
                            shared.set_status(PlaybackStatus::Stopped);
                        }
                    }
                }
                EngineCommand::PlayLiveStream {
                    url,
                    user_agent,
                    gen_id,
                    seq,
                } => {
                    active_gen = gen_id;
                    decode_seq = seq;
                    live_stream_cfg = Some((url.clone(), user_agent.clone()));
                    crossfade_next = None;
                    decoded_source_frames_a = 0;
                    queued_next_uri = None;
                    wsola.set_speed(1.0);
                    wsola.reset();
                    ready_frames.clear();
                    pending_idx = 0;

                    if output.is_none() {
                        let excl = shared.exclusive_mode.load(Ordering::Acquire);
                        match build_output(
                            selected_device.as_deref(),
                            48_000,
                            excl,
                            Arc::clone(&shared),
                        ) {
                            Ok(o) => output = Some(o),
                            Err(e) => {
                                shared.set_live_state("error", Some(format!("Audio output init error: {e}")));
                                shared.set_status(PlaybackStatus::Stopped);
                                live_stream_cfg = None;
                                continue;
                            }
                        }
                    }
                    let out_sr = output.as_ref().map(|o| o.sample_rate).unwrap_or(48_000);
                    match open_live_decoder(&url, &user_agent, out_sr, &shared) {
                        Ok((dec, res)) => {
                            shared.update_source_meta(
                                Some(dec.codec_name.clone()),
                                dec.sample_rate,
                                0,
                                dec._channels as u32,
                            );
                            shared.live_reconnect_attempt.store(0, Ordering::Release);
                            shared.set_live_state("playing", None);
                            resampler = res;
                            decoder = Some(dec);
                        }
                        Err(e) => {
                            decoder = None;
                            resampler = None;
                            live_stream_cfg = None;
                            shared.set_live_state("error", Some(e.to_string()));
                            shared.set_status(PlaybackStatus::Stopped);
                        }
                    }
                }
                EngineCommand::SeekMs { position_ms, gen_id } => {
                    active_gen = gen_id;
                    crossfade_next = None;
                    wsola.reset();
                    ready_frames.clear();
                    pending_idx = 0;
                    if let Some(res) = resampler.as_mut() {
                        res.reset();
                    }
                    if let Some(dec) = decoder.as_mut() {
                        if let Ok(actual_ms) = dec.seek_ms(position_ms) {
                            decoded_source_frames_a =
                                (actual_ms * dec.sample_rate as u64) / 1000;
                            let sr = shared.device_sample_rate.load(Ordering::Acquire).max(1) as u64;
                            shared
                                .played_frames
                                .store((actual_ms * sr) / 1000, Ordering::Release);
                            shared
                                .played_ms_fp
                                .store(actual_ms.saturating_mul(1000), Ordering::Release);
                        }
                    }
                }
            }
        }

        // Hotplug recovery & automatic Windows default device switch tracking
        if shared.device_lost.swap(false, Ordering::AcqRel) {
            thread::sleep(Duration::from_millis(200));
            let excl = shared.exclusive_mode.load(Ordering::Acquire);
            let desired_sr = decoder.as_ref().map(|d| d.sample_rate).unwrap_or(48_000);
            if excl {
                drop(output.take());
            }
            let built = build_output(
                selected_device.as_deref(),
                desired_sr,
                excl,
                Arc::clone(&shared),
            )
            .or_else(|e| {
                if excl {
                    build_output(
                        selected_device.as_deref(),
                        desired_sr,
                        false,
                        Arc::clone(&shared),
                    )
                } else {
                    Err(e)
                }
            });
            if let Ok(new_out) = built {
                let new_rate = new_out.sample_rate;
                output = Some(new_out);
                if let Some(dec) = decoder.as_ref() {
                    resampler = if dec.sample_rate != new_rate {
                        ResamplerState::new(dec.sample_rate, new_rate).ok()
                    } else {
                        None
                    };
                }
            }
        } else if selected_device.is_none()
            && shared.status_enum() == PlaybackStatus::Playing
            && last_device_poll.elapsed() >= Duration::from_millis(1500)
        {
            last_device_poll = Instant::now();
            if let Some(current_name) = output.as_ref().map(|o| o.device_name.as_str()) {
                let host = cpal::default_host();
                if let Some(def_name) = host.default_output_device().and_then(|d| d.name().ok()) {
                    if def_name != current_name {
                        let excl = shared.exclusive_mode.load(Ordering::Acquire);
                        let desired_sr = decoder.as_ref().map(|d| d.sample_rate).unwrap_or(48_000);
                        if excl {
                            drop(output.take());
                        }
                        let built = build_output(None, desired_sr, excl, Arc::clone(&shared))
                            .or_else(|e| {
                                if excl {
                                    build_output(None, desired_sr, false, Arc::clone(&shared))
                                } else {
                                    Err(e)
                                }
                            });
                        if let Ok(new_out) = built {
                            let new_rate = new_out.sample_rate;
                            output = Some(new_out);
                            if let Some(dec) = decoder.as_ref() {
                                resampler = if dec.sample_rate != new_rate {
                                    ResamplerState::new(dec.sample_rate, new_rate).ok()
                                } else {
                                    None
                                };
                            }
                        }
                    }
                }
            }
        }

        let Some(out_pipe) = output.as_mut() else {
            continue;
        };
        let Some(dec) = decoder.as_mut() else {
            continue;
        };

        if shared.status_enum() != PlaybackStatus::Playing || shared.eof_reached.load(Ordering::Acquire) {
            continue;
        }

        if pending_idx < ready_frames.len() {
            let free = out_pipe.producer.slots();
            if free == 0 {
                thread::sleep(Duration::from_millis(4));
                continue;
            }
            let take = (ready_frames.len() - pending_idx).min(free);
            for &(seq, [l, r]) in &ready_frames[pending_idx..pending_idx + take] {
                let _ = out_pipe.producer.push(StereoFrame {
                    gen_id: active_gen,
                    track_seq: seq,
                    l,
                    r,
                });
            }
            pending_idx += take;
            continue;
        }

        if out_pipe.producer.slots() < 2048 {
            thread::sleep(Duration::from_millis(4));
            continue;
        }

        ready_frames.clear();
        pending_idx = 0;
        stage_a.clear();
        wsola_out.clear();

        // Check if equal-power crossfade should start now
        if live_stream_cfg.is_none() {
            if let (Some(next_uri), Some(resolver)) =
                (queued_next_uri.as_ref(), cloud_resolver.as_ref())
            {
                if next_uri.starts_with("gdrive://")
                    && dec.duration_ms > 0
                    && prewarmed_next_uri.as_deref() != Some(next_uri.as_str())
                {
                    let decoded_ms_a =
                        (decoded_source_frames_a * 1000) / dec.sample_rate.max(1) as u64;
                    if dec.duration_ms.saturating_sub(decoded_ms_a) <= 20_000 {
                        prewarmed_next_uri = Some(next_uri.clone());
                        if let Some(prev) = prewarm_cancel.take() {
                            prev.store(true, Ordering::Release);
                        }
                        let cancel = Arc::new(AtomicBool::new(false));
                        prewarm_cancel = Some(Arc::clone(&cancel));
                        let cancel_bg = Arc::clone(&cancel);
                        let resolver_bg = Arc::clone(resolver);
                        let uri_bg = next_uri.clone();
                        let _ = thread::Builder::new()
                            .name("tonedeaf-cloud-prewarm".to_string())
                            .spawn(move || {
                                if let Err(e) =
                                    gdrive_stream::prewarm_cloud_head(&resolver_bg, &uri_bg, cancel_bg)
                                {
                                    eprintln!("Cloud prewarm error for {uri_bg}: {e}");
                                }
                            });
                    }
                }
            }
        }

        let cf_ms = shared.crossfade_ms.load(Ordering::Acquire);
        if live_stream_cfg.is_none()
            && cf_ms > 0
            && crossfade_next.is_none()
            && queued_next_uri.is_some()
            && dec.duration_ms > (cf_ms as u64) * 2
        {
            let decoded_ms_a = (decoded_source_frames_a * 1000) / dec.sample_rate.max(1) as u64;
            if dec.duration_ms.saturating_sub(decoded_ms_a) <= cf_ms as u64 {
                if let Some(next_uri) = queued_next_uri.take() {
                    let next_cancel = shared.next_cloud_cancel();
                    if let Ok(next_dec) = OpenedDecoder::open_with_resolver(
                        &next_uri,
                        cloud_resolver.as_ref(),
                        Arc::clone(&shared.cloud_buffering),
                        next_cancel,
                    ) {
                        let next_seq = shared.next_track_seq.fetch_add(1, Ordering::AcqRel) + 1;
                        shared.push_track_meta(next_seq, next_uri, next_dec.duration_ms);
                        let next_resampler = if next_dec.sample_rate != out_pipe.sample_rate {
                            ResamplerState::new(next_dec.sample_rate, out_pipe.sample_rate).ok()
                        } else {
                            None
                        };
                        let total_cf_frames =
                            ((cf_ms as u64) * out_pipe.sample_rate as u64 / 1000).max(1);
                        crossfade_next = Some(CrossfadeState {
                            next_dec,
                            next_resampler,
                            next_seq,
                            total_frames: total_cf_frames,
                            mixed_frames: 0,
                            handed_off_seq: false,
                            a_eof: false,
                            b_eof: false,
                            b_buf: Vec::with_capacity(4096),
                        });
                    }
                }
            }
        }

        if let Some(mut cf) = crossfade_next.take() {
            match dec.next_stereo_frames(&mut raw_frames) {
                Ok(true) => {
                    decoded_source_frames_a += raw_frames.len() as u64;
                    if let Some(res) = resampler.as_mut() {
                        if res.push_and_process(&raw_frames, &mut stage_a).is_err() {
                            stage_a.extend_from_slice(&raw_frames);
                        }
                    } else {
                        stage_a.extend_from_slice(&raw_frames);
                    }
                }
                Ok(false) | Err(_) => {
                    cf.a_eof = true;
                    if let Some(res) = resampler.as_mut() {
                        let _ = res.flush(&mut stage_a);
                    }
                }
            }

            let target_len = stage_a.len().max(1024);
            while cf.b_buf.len() < target_len && !cf.b_eof {
                match cf.next_dec.next_stereo_frames(&mut raw_frames_b) {
                    Ok(true) => {
                        if let Some(res) = cf.next_resampler.as_mut() {
                            if res.push_and_process(&raw_frames_b, &mut cf.b_buf).is_err() {
                                cf.b_buf.extend_from_slice(&raw_frames_b);
                            }
                        } else {
                            cf.b_buf.extend_from_slice(&raw_frames_b);
                        }
                    }
                    Ok(false) | Err(_) => {
                        cf.b_eof = true;
                        if let Some(res) = cf.next_resampler.as_mut() {
                            let _ = res.flush(&mut cf.b_buf);
                        }
                    }
                }
            }

            let mix_count = if cf.a_eof {
                cf.b_buf.len()
            } else {
                stage_a.len().min(cf.b_buf.len().max(stage_a.len()))
            };

            let mut mixed: Vec<[f32; 2]> = Vec::with_capacity(mix_count);
            let mut seq_marks: Vec<u64> = Vec::with_capacity(mix_count);
            let b_avail = mix_count.min(cf.b_buf.len());
            for i in 0..mix_count {
                let fa = if i < stage_a.len() {
                    stage_a[i]
                } else {
                    [0.0, 0.0]
                };
                let fb = if i < b_avail { cf.b_buf[i] } else { [0.0, 0.0] };
                let t = (cf.mixed_frames as f32 / cf.total_frames as f32).clamp(0.0, 1.0);
                let angle = t * FRAC_PI_2;
                let ga = if cf.a_eof && i >= stage_a.len() {
                    0.0
                } else {
                    angle.cos()
                };
                let gb = angle.sin();
                mixed.push([fa[0] * ga + fb[0] * gb, fa[1] * ga + fb[1] * gb]);
                if t >= 0.5 || cf.a_eof {
                    cf.handed_off_seq = true;
                }
                seq_marks.push(if cf.handed_off_seq {
                    cf.next_seq
                } else {
                    decode_seq
                });
                cf.mixed_frames += 1;
            }
            cf.b_buf.drain(..b_avail);

            wsola.process(&mixed, &mut wsola_out);
            let final_seq = if cf.handed_off_seq {
                cf.next_seq
            } else {
                decode_seq
            };
            if wsola.is_passthrough() {
                for (f, s) in wsola_out.iter().zip(seq_marks.iter()) {
                    ready_frames.push((*s, *f));
                }
            } else {
                ready_frames.extend(wsola_out.iter().map(|&f| (final_seq, f)));
            }

            if cf.a_eof || cf.mixed_frames >= cf.total_frames {
                // Promote Track B to active decoder
                decode_seq = cf.next_seq;
                decoded_source_frames_a = 0;
                shared.update_source_meta(
                    Some(cf.next_dec.codec_name.clone()),
                    cf.next_dec.sample_rate,
                    cf.next_dec.bit_depth.unwrap_or(0),
                    cf.next_dec._channels as u32,
                );
                resampler = cf.next_resampler;
                decoder = Some(cf.next_dec);
                if !cf.b_buf.is_empty() {
                    wsola_out.clear();
                    wsola.process(&cf.b_buf, &mut wsola_out);
                    ready_frames.extend(wsola_out.iter().map(|&f| (decode_seq, f)));
                }
            } else {
                crossfade_next = Some(cf);
            }
            continue;
        }

        match dec.next_stereo_frames(&mut raw_frames) {
            Ok(true) => {
                decoded_source_frames_a += raw_frames.len() as u64;
                if let Some(res) = resampler.as_mut() {
                    if res.push_and_process(&raw_frames, &mut stage_a).is_err() {
                        stage_a.extend_from_slice(&raw_frames);
                    }
                } else {
                    stage_a.extend_from_slice(&raw_frames);
                }
                wsola.process(&stage_a, &mut wsola_out);
                ready_frames.extend(wsola_out.iter().map(|&f| (decode_seq, f)));
            }
            Ok(false) => {
                if let Some((live_url, live_ua)) = live_stream_cfg.clone() {
                    // Never splice new bytes into old decoder state: drop decoder + resampler cleanly.
                    decoder = None;
                    resampler = None;
                    shared.cancel_live_reader();

                    let mut reconnected = false;
                    let mut aborted_by_cmd = false;
                    let mut last_err = "Live stream disconnected".to_string();
                    let backoffs = [1u64, 2, 4, 8, 10];
                    for (idx, secs) in backoffs.iter().enumerate() {
                        let attempt = (idx + 1) as u32;
                        shared.live_reconnect_attempt.store(attempt, Ordering::Release);
                        shared.set_live_state(
                            "reconnecting",
                            Some(format!("Reconnecting ({attempt}/{})...", stream::MAX_RECONNECT_ATTEMPTS)),
                        );
                        let steps = (*secs * 10) as usize;
                        for _ in 0..steps {
                            if !shared.live_mode.load(Ordering::Acquire) {
                                aborted_by_cmd = true;
                                break;
                            }
                            thread::sleep(Duration::from_millis(100));
                        }
                        if aborted_by_cmd || !shared.live_mode.load(Ordering::Acquire) {
                            aborted_by_cmd = true;
                            break;
                        }
                        match open_live_decoder(&live_url, &live_ua, out_pipe.sample_rate, &shared) {
                            Ok((new_dec, new_res)) => {
                                decoder = Some(new_dec);
                                resampler = new_res;
                                shared.live_reconnect_attempt.store(0, Ordering::Release);
                                shared.set_live_state("playing", None);
                                reconnected = true;
                                break;
                            }
                            Err(e) => {
                                last_err = e.to_string();
                                if last_err.contains("Unsupported stream (HLS)") {
                                    break;
                                }
                            }
                        }
                    }
                    if !aborted_by_cmd && !reconnected {
                        live_stream_cfg = None;
                        shared.set_live_state("error", Some(last_err));
                        shared.set_status(PlaybackStatus::Stopped);
                    }
                    continue;
                }

                // Flush trailing resampled frames of Track A before gapless handoff
                if let Some(res) = resampler.as_mut() {
                    let _ = res.flush(&mut stage_a);
                }
                if !stage_a.is_empty() {
                    wsola.process(&stage_a, &mut wsola_out);
                    ready_frames.extend(wsola_out.iter().map(|&f| (decode_seq, f)));
                }

                // Attempt sample-accurate gapless handoff into queued_next_uri
                if let Some(next_uri) = queued_next_uri.take() {
                    let next_cancel = shared.next_cloud_cancel();
                    match OpenedDecoder::open_with_resolver(
                        &next_uri,
                        cloud_resolver.as_ref(),
                        Arc::clone(&shared.cloud_buffering),
                        next_cancel,
                    ) {
                        Ok(next_dec) => {
                            let next_seq =
                                shared.next_track_seq.fetch_add(1, Ordering::AcqRel) + 1;
                            decode_seq = next_seq;
                            decoded_source_frames_a = 0;
                            shared.update_source_meta(
                                Some(next_dec.codec_name.clone()),
                                next_dec.sample_rate,
                                next_dec.bit_depth.unwrap_or(0),
                                next_dec._channels as u32,
                            );
                            shared.push_track_meta(next_seq, next_uri, next_dec.duration_ms);
                            resampler = if next_dec.sample_rate != out_pipe.sample_rate {
                                ResamplerState::new(next_dec.sample_rate, out_pipe.sample_rate).ok()
                            } else {
                                None
                            };
                            decoder = Some(next_dec);
                            continue;
                        }
                        Err(e) => {
                            eprintln!("Gapless pre-open error: {e}");
                        }
                    }
                }

                shared.eof_reached.store(true, Ordering::Release);
            }
            Err(e) => {
                if let Some((live_url, live_ua)) = live_stream_cfg.clone() {
                    decoder = None;
                    resampler = None;
                    shared.cancel_live_reader();

                    let mut reconnected = false;
                    let mut aborted_by_cmd = false;
                    let mut last_err = format!("Live decode error: {e}");
                    let backoffs = [1u64, 2, 4, 8, 10];
                    for (idx, secs) in backoffs.iter().enumerate() {
                        let attempt = (idx + 1) as u32;
                        shared.live_reconnect_attempt.store(attempt, Ordering::Release);
                        shared.set_live_state(
                            "reconnecting",
                            Some(format!("Reconnecting ({attempt}/{})...", stream::MAX_RECONNECT_ATTEMPTS)),
                        );
                        let steps = (*secs * 10) as usize;
                        for _ in 0..steps {
                            if !shared.live_mode.load(Ordering::Acquire) {
                                aborted_by_cmd = true;
                                break;
                            }
                            thread::sleep(Duration::from_millis(100));
                        }
                        if aborted_by_cmd || !shared.live_mode.load(Ordering::Acquire) {
                            aborted_by_cmd = true;
                            break;
                        }
                        match open_live_decoder(&live_url, &live_ua, out_pipe.sample_rate, &shared) {
                            Ok((new_dec, new_res)) => {
                                decoder = Some(new_dec);
                                resampler = new_res;
                                shared.live_reconnect_attempt.store(0, Ordering::Release);
                                shared.set_live_state("playing", None);
                                reconnected = true;
                                break;
                            }
                            Err(err) => {
                                last_err = err.to_string();
                                if last_err.contains("Unsupported stream (HLS)") {
                                    break;
                                }
                            }
                        }
                    }
                    if !aborted_by_cmd && !reconnected {
                        live_stream_cfg = None;
                        shared.set_live_state("error", Some(last_err));
                        shared.set_status(PlaybackStatus::Stopped);
                    }
                    continue;
                }
                eprintln!("Decode error: {e}");
                shared.eof_reached.store(true, Ordering::Release);
            }
        }
    }
}

/// Computes `band_count` logarithmically spaced magnitude bins (0.0..=1.0) from a
/// time-domain mono buffer of length `SPECTRUM_FFT_SIZE`.
fn compute_spectrum_bands(samples: &[f32; SPECTRUM_FFT_SIZE], sample_rate: f32, band_count: usize) -> Vec<f32> {
    let n = SPECTRUM_FFT_SIZE;
    let mut re = [0.0f32; SPECTRUM_FFT_SIZE];
    let mut im = [0.0f32; SPECTRUM_FFT_SIZE];
    for i in 0..n {
        let hann = 0.5 * (1.0 - ((2.0 * PI * i as f32) / (n - 1) as f32).cos());
        re[i] = samples[i] * hann;
    }

    // In-place radix-2 Cooley-Tukey bit-reversal permutation.
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle = -2.0 * PI / len as f32;
        let wlen_re = angle.cos();
        let wlen_im = angle.sin();
        let mut start = 0usize;
        while start < n {
            let mut w_re = 1.0f32;
            let mut w_im = 0.0f32;
            for k in 0..half {
                let u_re = re[start + k];
                let u_im = im[start + k];
                let v_re = re[start + k + half] * w_re - im[start + k + half] * w_im;
                let v_im = re[start + k + half] * w_im + im[start + k + half] * w_re;
                re[start + k] = u_re + v_re;
                im[start + k] = u_im + v_im;
                re[start + k + half] = u_re - v_re;
                im[start + k + half] = u_im - v_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
            }
            start += len;
        }
        len <<= 1;
    }

    let half_n = n / 2;
    let inv_norm = 4.0 / n as f32; // compensates for Hann window coherent gain (~0.5)
    let mut mags = [0.0f32; SPECTRUM_FFT_SIZE / 2];
    for k in 0..half_n {
        mags[k] = (re[k] * re[k] + im[k] * im[k]).sqrt() * inv_norm;
    }

    let min_hz = 35.0f32;
    let max_hz = (sample_rate * 0.45).min(16_000.0).max(min_hz + 100.0);
    let log_ratio = (max_hz / min_hz).ln();
    let hz_per_bin = sample_rate / n as f32;

    let mut out = Vec::with_capacity(band_count);
    for b in 0..band_count {
        let f0 = min_hz * (log_ratio * b as f32 / band_count as f32).exp();
        let f1 = min_hz * (log_ratio * (b + 1) as f32 / band_count as f32).exp();
        let bin0 = ((f0 / hz_per_bin).floor() as usize).clamp(1, half_n - 1);
        let bin1 = ((f1 / hz_per_bin).ceil() as usize).clamp(bin0 + 1, half_n);

        let mut peak = 0.0f32;
        for &m in &mags[bin0..bin1] {
            if m > peak {
                peak = m;
            }
        }
        let db = 20.0 * peak.max(1e-5).log10();
        let norm = ((db + 65.0) / 65.0).clamp(0.0, 1.0);
        out.push(norm);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::UNIX_EPOCH;

    fn write_test_wav(path: &std::path::Path, sample_rate: u32, seconds: u32) {
        let total_samples = sample_rate * seconds;
        let data_bytes = total_samples * 2 * 2;
        let mut f = std::fs::File::create(path).unwrap();
        f.write_all(b"RIFF").unwrap();
        f.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
        f.write_all(b"WAVEfmt ").unwrap();
        f.write_all(&16u32.to_le_bytes()).unwrap();
        f.write_all(&1u16.to_le_bytes()).unwrap();
        f.write_all(&2u16.to_le_bytes()).unwrap();
        f.write_all(&sample_rate.to_le_bytes()).unwrap();
        f.write_all(&(sample_rate * 4).to_le_bytes()).unwrap();
        f.write_all(&4u16.to_le_bytes()).unwrap();
        f.write_all(&16u16.to_le_bytes()).unwrap();
        f.write_all(b"data").unwrap();
        f.write_all(&data_bytes.to_le_bytes()).unwrap();

        let mut buf = Vec::with_capacity(data_bytes as usize);
        for i in 0..total_samples {
            let t = i as f32 / sample_rate as f32;
            let val = ((t * 440.0 * std::f32::consts::TAU).sin() * 8000.0) as i16;
            buf.extend_from_slice(&val.to_le_bytes());
            buf.extend_from_slice(&val.to_le_bytes());
        }
        f.write_all(&buf).unwrap();
    }

    #[test]
    fn decode_and_seek_wav_and_resample_flush() {
        let dir = std::env::temp_dir().join(format!(
            "tonedeaf_audio_test_{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let wav_path = dir.join("sine.wav");
        write_test_wav(&wav_path, 44_100, 2);

        let mut dec = OpenedDecoder::open(wav_path.to_str().unwrap()).unwrap();
        assert_eq!(dec.sample_rate, 44_100);
        assert_eq!(dec.duration_ms, 2000);

        let mut frames = Vec::new();
        assert!(dec.next_stereo_frames(&mut frames).unwrap());
        assert!(!frames.is_empty());

        let actual_ms = dec.seek_ms(1000).unwrap();
        assert!((900..=1100).contains(&actual_ms));

        let mut resampler = ResamplerState::new(44_100, 48_000).unwrap();
        let mut resampled = Vec::new();
        let chunk = vec![[0.25f32, -0.25f32]; 1500];
        resampler.push_and_process(&chunk, &mut resampled).unwrap();
        resampler.flush(&mut resampled).unwrap();
        assert!(!resampled.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ring_buffer_gapless_transition_and_generation_discard() {
        let shared = Arc::new(SharedAudioState {
            status: AtomicU8::new(1),
            generation: AtomicU64::new(5),
            next_track_seq: AtomicU64::new(1),
            playing_track_seq: AtomicU64::new(1),
            gapless_transitions: AtomicU64::new(0),
            played_frames: AtomicU64::new(0),
            played_ms_fp: AtomicU64::new(0),
            device_sample_rate: AtomicU32::new(48_000),
            volume_bits: AtomicU32::new(1.0f32.to_bits()),
            volume_curve_exp: AtomicBool::new(false),
            playback_speed_bits: AtomicU32::new(1.0f32.to_bits()),
            crossfade_ms: AtomicU32::new(0),
            active_rg_bits: AtomicU32::new(1.0f32.to_bits()),
            next_rg_bits: AtomicU32::new(1.0f32.to_bits()),
            eq_enabled: AtomicBool::new(false),
            eq_generation: AtomicU64::new(1),
            eq_gains_bits: std::array::from_fn(|_| AtomicU32::new(0.0f32.to_bits())),
            eq_mode_parametric: AtomicBool::new(false),
            eq_preamp_bits: AtomicU32::new(0.0f32.to_bits()),
            eq_parametric_bands: Mutex::new(Vec::new()),
            source_codec: Mutex::new(None),
            source_sample_rate: AtomicU32::new(0),
            source_bit_depth: AtomicU32::new(0),
            source_channels: AtomicU32::new(0),
            output_device_name: Mutex::new("Default Device".to_string()),
            output_sample_format: Mutex::new("32-bit Float".to_string()),
            output_bit_depth: AtomicU32::new(32),
            output_mode: Mutex::new("WASAPI Shared".to_string()),
            exclusive_mode: AtomicBool::new(false),
            limiter_active: AtomicBool::new(false),
            eof_reached: AtomicBool::new(false),
            device_lost: AtomicBool::new(false),
            track_meta_queue: Mutex::new(VecDeque::new()),
            live_mode: AtomicBool::new(false),
            live_underrun: AtomicBool::new(false),
            live_bytes_read: Arc::new(AtomicU64::new(0)),
            live_reconnect_attempt: AtomicU32::new(0),
            live_state: Mutex::new("idle".to_string()),
            live_stream_title: Arc::new(Mutex::new(None)),
            live_error: Mutex::new(None),
            live_host: Mutex::new(None),
            live_cancel: Mutex::new(None),
            cloud_buffering: Arc::new(AtomicBool::new(false)),
            cloud_cancel: Mutex::new(None),
            spectrum_samples: Box::new(std::array::from_fn(|_| AtomicU32::new(0.0f32.to_bits()))),
            spectrum_write_idx: AtomicUsize::new(0),
        });

        let (mut prod, mut cons) = rtrb::RingBuffer::<StereoFrame>::new(32);
        // Stale frame from old generation 4 must be discarded
        prod.push(StereoFrame { gen_id: 4, track_seq: 1, l: 0.9, r: 0.9 }).unwrap();
        // Two frames of track_seq 1, then two frames of track_seq 2 (gapless)
        prod.push(StereoFrame { gen_id: 5, track_seq: 1, l: 0.1, r: 0.1 }).unwrap();
        prod.push(StereoFrame { gen_id: 5, track_seq: 1, l: 0.2, r: 0.2 }).unwrap();
        prod.push(StereoFrame { gen_id: 5, track_seq: 2, l: 0.3, r: 0.3 }).unwrap();
        prod.push(StereoFrame { gen_id: 5, track_seq: 2, l: 0.4, r: 0.4 }).unwrap();

        let mut out = vec![0.0f32; 8];
        let mut gain = 1.0f32;
        let mut rg = 1.0f32;
        let mut last_gen = 5u64;
        let mut cb_seq = 1u64;
        let mut eq = StereoEqualizer::new(48_000);
        let mut last_eq_gen = 1u64;
        let mut live_rebuffering = false;
        fill_output_f32(
            &mut out,
            2,
            &mut cons,
            &shared,
            0.1,
            &mut gain,
            &mut rg,
            &mut last_gen,
            &mut cb_seq,
            &mut eq,
            &mut last_eq_gen,
            &mut live_rebuffering,
            0,
        );

        assert_eq!(cb_seq, 2);
        assert_eq!(shared.gapless_transitions.load(Ordering::Acquire), 1);
        assert_eq!(shared.playing_track_seq.load(Ordering::Acquire), 2);
        assert_eq!(shared.played_frames.load(Ordering::Acquire), 2);
        assert!((out[0] - 0.1).abs() < 1e-5);
        assert!((out[4] - 0.3).abs() < 1e-5);
    }

    #[test]
    fn spectrum_fft_detects_1khz_sine_peak() {
        let sr = 48_000.0f32;
        let freq = 1_000.0f32;
        let mut samples = [0.0f32; SPECTRUM_FFT_SIZE];
        for (i, s) in samples.iter_mut().enumerate() {
            *s = (2.0 * PI * freq * i as f32 / sr).sin() * 0.8;
        }
        let bands = compute_spectrum_bands(&samples, sr, 32);
        assert_eq!(bands.len(), 32);
        let (peak_idx, &peak_val) = bands
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .unwrap();
        assert!(peak_val > 0.6, "expected strong 1kHz peak, got {peak_val}");
        assert!(
            (14..=22).contains(&peak_idx),
            "expected 1kHz peak in mid band (14..=22), got {peak_idx}"
        );
        assert!(bands[0] < 0.25, "expected low DC/sub-bass band, got {}", bands[0]);
        assert!(bands[31] < 0.25, "expected low high-freq band, got {}", bands[31]);
    }
}
