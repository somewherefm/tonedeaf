use crate::gdrive_stream::{complete_cache_path, CloudMediaResolver, RangeCachedMediaSource};
use opus_decoder::OpusDecoder;
use std::fs::File;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use symphonia::core::audio::{AudioBufferRef, SampleBuffer, SignalSpec};
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_OPUS};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;
use tonedeaf_core::traits::CoreError;

enum CodecBackend {
    Symphonia(Box<dyn Decoder>),
    Opus {
        decoder: OpusDecoder,
        channels: usize,
        pre_skip_remaining: usize,
        pre_skip_total: usize,
        scratch: Vec<f32>,
    },
}

pub struct OpenedDecoder {
    format: Box<dyn FormatReader>,
    track_id: u32,
    codec: CodecBackend,
    pub sample_rate: u32,
    pub _channels: usize,
    pub bit_depth: Option<u32>,
    pub codec_name: String,
    pub duration_ms: u64,
    sample_buf: Option<SampleBuffer<f32>>,
    sample_spec: Option<SignalSpec>,
}

fn friendly_codec_name(codec: symphonia::core::codecs::CodecType) -> String {
    use symphonia::core::codecs::*;
    match codec {
        CODEC_TYPE_FLAC => "FLAC".into(),
        CODEC_TYPE_ALAC => "ALAC".into(),
        CODEC_TYPE_MP3 => "MP3".into(),
        CODEC_TYPE_AAC => "AAC".into(),
        CODEC_TYPE_VORBIS => "Vorbis".into(),
        CODEC_TYPE_OPUS => "Opus".into(),
        CODEC_TYPE_PCM_S16LE
        | CODEC_TYPE_PCM_S16BE
        | CODEC_TYPE_PCM_S24LE
        | CODEC_TYPE_PCM_S24BE
        | CODEC_TYPE_PCM_S32LE
        | CODEC_TYPE_PCM_S32BE
        | CODEC_TYPE_PCM_F32LE
        | CODEC_TYPE_PCM_F32BE
        | CODEC_TYPE_PCM_U8 => "WAV / PCM".into(),
        _ => "Audio".into(),
    }
}

pub fn uri_to_local_path(uri: &str) -> &str {
    if let Some(rest) = uri.strip_prefix("file:///") {
        // Handle Windows file:///C:/... -> C:/...
        if rest.as_bytes().get(1) == Some(&b':') {
            return rest;
        }
    }
    uri.strip_prefix("file://").unwrap_or(uri)
}

fn parse_opus_pre_skip(extra: Option<&[u8]>) -> usize {
    let Some(bytes) = extra else {
        return 0;
    };
    // OpusHead layout: "OpusHead"(8) + version(1) + channels(1) + pre_skip(2 LE)
    if bytes.len() >= 12 && &bytes[0..8] == b"OpusHead" {
        u16::from_le_bytes([bytes[10], bytes[11]]) as usize
    } else {
        0
    }
}

impl OpenedDecoder {
    pub fn open(uri: &str) -> Result<Self, CoreError> {
        let local_path = uri_to_local_path(uri);
        let path = Path::new(local_path);
        let file = File::open(path)
            .map_err(|e| CoreError::Audio(format!("failed to open '{local_path}': {e}")))?;

        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        Self::open_from_mss(mss, hint, true, local_path)
    }

    pub fn open_with_resolver(
        uri: &str,
        resolver: Option<&Arc<dyn CloudMediaResolver>>,
        buffering_flag: Arc<AtomicBool>,
        cancel: Arc<AtomicBool>,
    ) -> Result<Self, CoreError> {
        if !uri.starts_with("gdrive://") {
            return Self::open(uri);
        }

        let resolver = resolver.ok_or_else(|| {
            CoreError::Audio("Google Drive cloud resolver is not configured".to_string())
        })?;
        let spec = resolver.resolve(uri)?;
        let complete_path = complete_cache_path(&spec.cache_dir, &spec.remote_id, &spec.extension);
        if complete_path.exists() {
            let size_ok = complete_path
                .metadata()
                .map(|m| spec.file_size == 0 || m.len() == spec.file_size)
                .unwrap_or(false);
            if size_ok {
                let file = File::open(&complete_path).map_err(|e| {
                    CoreError::Audio(format!(
                        "failed to open cached cloud file '{}': {e}",
                        complete_path.display()
                    ))
                })?;
                let mss = MediaSourceStream::new(Box::new(file), Default::default());
                let mut hint = Hint::new();
                if !spec.extension.is_empty() {
                    hint.with_extension(&spec.extension);
                }
                let label = complete_path.to_string_lossy().to_string();
                return Self::open_from_mss(mss, hint, true, &label);
            }
        }

        let source = RangeCachedMediaSource::open(
            spec.clone(),
            Arc::clone(resolver),
            buffering_flag,
            cancel,
        )?;
        let mss = MediaSourceStream::new(Box::new(source), Default::default());
        let mut hint = Hint::new();
        if !spec.extension.is_empty() {
            hint.with_extension(&spec.extension);
        }
        Self::open_from_mss(mss, hint, true, uri)
    }

    pub fn open_stream(
        source: Box<dyn symphonia::core::io::MediaSource>,
        hint_ext: Option<&str>,
    ) -> Result<Self, CoreError> {
        let mss = MediaSourceStream::new(source, Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = hint_ext {
            hint.with_extension(ext);
        }
        Self::open_from_mss(mss, hint, false, "live-stream")
    }

    fn open_from_mss(
        mss: MediaSourceStream,
        hint: Hint,
        enable_gapless: bool,
        label: &str,
    ) -> Result<Self, CoreError> {
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|e| CoreError::Audio(format!("failed to probe '{label}': {e}")))?;

        let format = probed.format;
        let track = format
            .default_track()
            .or_else(|| {
                format
                    .tracks()
                    .iter()
                    .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
            })
            .ok_or_else(|| CoreError::Audio("no playable audio track found".into()))?;

        let track_id = track.id;
        let params = track.codec_params.clone();
        let channels = params.channels.map(|c| c.count()).unwrap_or(2).max(1);
        let sample_rate = params.sample_rate.unwrap_or(48_000);
        let bit_depth = params.bits_per_sample;
        let codec_name = friendly_codec_name(params.codec);

        let duration_ms = match (params.n_frames, params.sample_rate) {
            (Some(frames), Some(sr)) if sr > 0 => (frames * 1000) / sr as u64,
            _ => 0,
        };

        let codec = if params.codec == CODEC_TYPE_OPUS {
            let opus_ch = channels.min(2);
            let pre_skip = parse_opus_pre_skip(params.extra_data.as_deref());
            let decoder = OpusDecoder::new(48_000, opus_ch)
                .map_err(|e| CoreError::Audio(format!("opus init failed: {e:?}")))?;
            CodecBackend::Opus {
                decoder,
                channels: opus_ch,
                pre_skip_remaining: pre_skip,
                pre_skip_total: pre_skip,
                scratch: vec![0.0f32; OpusDecoder::MAX_FRAME_SIZE_48K * opus_ch],
            }
        } else {
            let decoder = symphonia::default::get_codecs()
                .make(&params, &DecoderOptions::default())
                .map_err(|e| CoreError::Audio(format!("unsupported codec: {e}")))?;
            CodecBackend::Symphonia(decoder)
        };

        let effective_sr = if matches!(codec, CodecBackend::Opus { .. }) {
            48_000
        } else {
            sample_rate
        };

        Ok(Self {
            format,
            track_id,
            codec,
            sample_rate: effective_sr,
            _channels: channels,
            bit_depth,
            codec_name,
            duration_ms,
            sample_buf: None,
            sample_spec: None,
        })
    }

    pub fn seek_ms(&mut self, position_ms: u64) -> Result<u64, CoreError> {
        let clamped_ms = if self.duration_ms > 0 {
            position_ms.min(self.duration_ms)
        } else {
            position_ms
        };
        let seconds = clamped_ms / 1000;
        let frac = (clamped_ms % 1000) as f64 / 1000.0;

        let seeked = self
            .format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: Time::new(seconds, frac),
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|e| CoreError::Audio(format!("seek failed: {e}")))?;

        match &mut self.codec {
            CodecBackend::Symphonia(dec) => dec.reset(),
            CodecBackend::Opus {
                decoder,
                channels,
                pre_skip_remaining,
                pre_skip_total,
                ..
            } => {
                *decoder = OpusDecoder::new(48_000, *channels)
                    .map_err(|e| CoreError::Audio(format!("opus reset failed: {e:?}")))?;
                *pre_skip_remaining = if seeked.actual_ts == 0 {
                    *pre_skip_total
                } else {
                    0
                };
            }
        }

        let actual_ms = if self.sample_rate > 0 {
            (seeked.actual_ts * 1000) / self.sample_rate as u64
        } else {
            clamped_ms
        };
        Ok(actual_ms)
    }

    /// Decodes the next packet into interleaved stereo `[f32; 2]` frames.
    /// Returns `Ok(false)` on EOF.
    pub fn next_stereo_frames(&mut self, out: &mut Vec<[f32; 2]>) -> Result<bool, CoreError> {
        out.clear();
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(SymphoniaError::IoError(err))
                    if err.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    return Ok(false);
                }
                Err(SymphoniaError::ResetRequired) => {
                    if let CodecBackend::Symphonia(dec) = &mut self.codec {
                        dec.reset();
                    }
                    continue;
                }
                Err(err) => return Err(CoreError::Audio(format!("demux error: {err}"))),
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            match &mut self.codec {
                CodecBackend::Opus {
                    decoder,
                    channels,
                    pre_skip_remaining,
                    scratch,
                    ..
                } => {
                    let samples_per_ch = match decoder.decode_float(&packet.data, scratch, false) {
                        Ok(n) => n,
                        Err(_) => continue,
                    };
                    let skip = (*pre_skip_remaining).min(samples_per_ch);
                    *pre_skip_remaining -= skip;

                    for frame_idx in skip..samples_per_ch {
                        let base = frame_idx * *channels;
                        if *channels == 1 {
                            let s = scratch[base];
                            out.push([s, s]);
                        } else {
                            out.push([scratch[base], scratch[base + 1]]);
                        }
                    }
                    if !out.is_empty() {
                        return Ok(true);
                    }
                }
                CodecBackend::Symphonia(dec) => match dec.decode(&packet) {
                    Ok(audio_buf) => {
                        Self::convert_audio_buf(&mut self.sample_buf, &mut self.sample_spec, audio_buf, out);
                        if !out.is_empty() {
                            return Ok(true);
                        }
                    }
                    Err(SymphoniaError::DecodeError(_)) => continue,
                    Err(SymphoniaError::IoError(_)) => continue,
                    Err(err) => return Err(CoreError::Audio(format!("decode error: {err}"))),
                },
            }
        }
    }

    fn convert_audio_buf(
        sample_buf_slot: &mut Option<SampleBuffer<f32>>,
        sample_spec_slot: &mut Option<SignalSpec>,
        audio_buf: AudioBufferRef<'_>,
        out: &mut Vec<[f32; 2]>,
    ) {
        let spec = *audio_buf.spec();
        let channels = spec.channels.count().max(1);
        let capacity = audio_buf.capacity() as u64;

        let needs_new = match (sample_buf_slot.as_ref(), sample_spec_slot.as_ref()) {
            (Some(buf), Some(prev_spec)) => {
                buf.capacity() < capacity as usize || prev_spec.channels != spec.channels
            }
            _ => true,
        };
        if needs_new {
            *sample_buf_slot = Some(SampleBuffer::<f32>::new(capacity, spec));
            *sample_spec_slot = Some(spec);
        }

        let buf = sample_buf_slot.as_mut().expect("sample buffer initialized");
        buf.copy_interleaved_ref(audio_buf);
        let samples = buf.samples();

        for frame in samples.chunks_exact(channels) {
            let stereo = match channels {
                1 => [frame[0], frame[0]],
                2 => [frame[0], frame[1]],
                // Standard surround-to-stereo downmix (FL, FR, FC, LFE, BL, BR...)
                _ => {
                    let fl = frame[0];
                    let fr = frame[1];
                    let fc = frame.get(2).copied().unwrap_or(0.0) * 0.707;
                    let bl = frame.get(4).copied().unwrap_or(0.0) * 0.5;
                    let br = frame.get(5).copied().unwrap_or(0.0) * 0.5;
                    [fl + fc + bl, fr + fc + br]
                }
            };
            out.push(stereo);
        }
    }
}
