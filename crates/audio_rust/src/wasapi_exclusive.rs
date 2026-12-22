#![cfg(windows)]

use crate::dsp::StereoEqualizer;
use crate::{fill_output_f32, SharedAudioState, StereoFrame};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};
use tonedeaf_core::traits::CoreError;
use windows::core::GUID;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioClient, IAudioRenderClient, IMMDevice, IMMDeviceEnumerator,
    MMDeviceEnumerator, AUDCLNT_SHAREMODE_EXCLUSIVE, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    DEVICE_STATE_ACTIVE, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};

const AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED_HR: i32 = 0x8889_0019_u32 as i32;
const AUDCLNT_E_DEVICE_INVALIDATED_HR: i32 = 0x8889_0004_u32 as i32;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;
const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: GUID =
    GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
const KSDATAFORMAT_SUBTYPE_PCM: GUID =
    GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);

#[derive(Clone, Copy)]
enum ExclusiveSampleFormat {
    F32,
    I32,
    I24In32,
    I16,
}

impl ExclusiveSampleFormat {
    fn label(self) -> &'static str {
        match self {
            Self::F32 => "32-bit Float",
            Self::I32 => "32-bit Int",
            Self::I24In32 => "24-bit Int",
            Self::I16 => "16-bit Int",
        }
    }

    fn bits(self) -> (u16, u16) {
        match self {
            Self::F32 => (32, 32),
            Self::I32 => (32, 32),
            Self::I24In32 => (32, 24),
            Self::I16 => (16, 16),
        }
    }

    fn valid_bits(self) -> u32 {
        self.bits().1 as u32
    }

    fn subformat(self) -> GUID {
        match self {
            Self::F32 => KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
            Self::I32 | Self::I24In32 | Self::I16 => KSDATAFORMAT_SUBTYPE_PCM,
        }
    }
}

struct OwnedEvent(usize);

// SAFETY: Win32 event HANDLEs can be signaled and closed from any thread.
// Sharing via Arc ensures CloseHandle runs once after all users drop.
unsafe impl Send for OwnedEvent {}
unsafe impl Sync for OwnedEvent {}

impl OwnedEvent {
    fn from_handle(h: HANDLE) -> Self {
        Self(h.0 as usize)
    }

    fn raw(&self) -> HANDLE {
        HANDLE(self.0 as *mut _)
    }

    fn signal(&self) {
        if self.0 != 0 {
            unsafe {
                let _ = SetEvent(HANDLE(self.0 as *mut _));
            }
        }
    }
}

impl Drop for OwnedEvent {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                let _ = CloseHandle(HANDLE(self.0 as *mut _));
            }
        }
    }
}

pub struct WasapiExclusiveOutput {
    stop: Arc<AtomicBool>,
    wake_event: Arc<OwnedEvent>,
    handle: Option<JoinHandle<()>>,
    pub device_name: String,
    pub sample_rate: u32,
    #[allow(dead_code)]
    pub sample_format_label: String,
    pub producer: rtrb::Producer<StereoFrame>,
}

impl Drop for WasapiExclusiveOutput {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.wake_event.signal();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

struct OpenedExclusiveMeta {
    producer: rtrb::Producer<StereoFrame>,
    device_name: String,
    sample_rate: u32,
    format_label: String,
    wake_event: Arc<OwnedEvent>,
}

fn make_waveformat(sample_rate: u32, fmt: ExclusiveSampleFormat) -> WAVEFORMATEXTENSIBLE {
    let channels: u16 = 2;
    let (container_bits, valid_bits) = fmt.bits();
    let block_align = channels * (container_bits / 8);
    let avg_bytes_per_sec = sample_rate * block_align as u32;
    let cb_size = (std::mem::size_of::<WAVEFORMATEXTENSIBLE>()
        - std::mem::size_of::<WAVEFORMATEX>()) as u16;

    WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_EXTENSIBLE,
            nChannels: channels,
            nSamplesPerSec: sample_rate,
            nAvgBytesPerSec: avg_bytes_per_sec,
            nBlockAlign: block_align,
            wBitsPerSample: container_bits,
            cbSize: cb_size,
        },
        Samples: windows::Win32::Media::Audio::WAVEFORMATEXTENSIBLE_0 {
            wValidBitsPerSample: valid_bits,
        },
        dwChannelMask: 0x3, // SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT
        SubFormat: fmt.subformat(),
    }
}

unsafe fn device_friendly_name(device: &IMMDevice) -> String {
    let Ok(store) = device.OpenPropertyStore(STGM_READ) else {
        return "Default Device".to_string();
    };
    let Ok(prop) = store.GetValue(&PKEY_Device_FriendlyName) else {
        return "Default Device".to_string();
    };
    if let Ok(pwstr) = PropVariantToStringAlloc(&prop) {
        let s = pwstr.to_string().unwrap_or_else(|_| "Default Device".into());
        CoTaskMemFree(Some(pwstr.as_ptr() as *const _));
        return s;
    }
    "Default Device".to_string()
}

unsafe fn find_render_device(target_name: Option<&str>) -> Result<(IMMDevice, String), CoreError> {
    let enumerator: IMMDeviceEnumerator =
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| CoreError::Audio(format!("IMMDeviceEnumerator failed: {e}")))?;

    if let Some(target) = target_name {
        if let Ok(collection) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) {
            if let Ok(count) = collection.GetCount() {
                for i in 0..count {
                    if let Ok(dev) = collection.Item(i) {
                        let name = device_friendly_name(&dev);
                        if name == target {
                            return Ok((dev, name));
                        }
                    }
                }
            }
        }
    }

    let dev = enumerator
        .GetDefaultAudioEndpoint(eRender, eConsole)
        .map_err(|e| CoreError::Audio(format!("GetDefaultAudioEndpoint failed: {e}")))?;
    let name = device_friendly_name(&dev);
    Ok((dev, name))
}

unsafe fn negotiate_format(
    audio_client: &IAudioClient,
    desired_sr: u32,
) -> Result<(WAVEFORMATEXTENSIBLE, u32, ExclusiveSampleFormat), CoreError> {
    let mut rates = Vec::with_capacity(3);
    for r in [desired_sr, 48_000, 44_100] {
        if r >= 8_000 && !rates.contains(&r) {
            rates.push(r);
        }
    }
    let formats = [
        ExclusiveSampleFormat::F32,
        ExclusiveSampleFormat::I32,
        ExclusiveSampleFormat::I24In32,
        ExclusiveSampleFormat::I16,
    ];

    for sr in rates {
        for fmt in formats {
            let wf = make_waveformat(sr, fmt);
            let hr = audio_client.IsFormatSupported(
                AUDCLNT_SHAREMODE_EXCLUSIVE,
                &wf.Format as *const WAVEFORMATEX,
                None,
            );
            if hr.is_ok() {
                return Ok((wf, sr, fmt));
            }
        }
    }

    Err(CoreError::Audio(
        "No supported WASAPI Exclusive stereo format found on this device.".into(),
    ))
}

unsafe fn write_converted(
    dst: *mut u8,
    f32_buf: &[f32],
    fmt: ExclusiveSampleFormat,
) {
    match fmt {
        ExclusiveSampleFormat::F32 => {
            let out = std::slice::from_raw_parts_mut(dst as *mut f32, f32_buf.len());
            for (d, s) in out.iter_mut().zip(f32_buf.iter()) {
                *d = s.clamp(-1.0, 1.0);
            }
        }
        ExclusiveSampleFormat::I32 => {
            let out = std::slice::from_raw_parts_mut(dst as *mut i32, f32_buf.len());
            for (d, s) in out.iter_mut().zip(f32_buf.iter()) {
                *d = (s.clamp(-1.0, 1.0) * i32::MAX as f32) as i32;
            }
        }
        ExclusiveSampleFormat::I24In32 => {
            let out = std::slice::from_raw_parts_mut(dst as *mut i32, f32_buf.len());
            for (d, s) in out.iter_mut().zip(f32_buf.iter()) {
                let sample24 = (s.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
                *d = sample24 << 8;
            }
        }
        ExclusiveSampleFormat::I16 => {
            let out = std::slice::from_raw_parts_mut(dst as *mut i16, f32_buf.len());
            for (d, s) in out.iter_mut().zip(f32_buf.iter()) {
                *d = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
            }
        }
    }
}

pub fn open_wasapi_exclusive(
    device_name: Option<&str>,
    desired_sample_rate: u32,
    shared: Arc<SharedAudioState>,
) -> Result<WasapiExclusiveOutput, CoreError> {
    let target_name = device_name.map(|s| s.to_string());
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = Arc::clone(&stop);
    let (init_tx, init_rx) = mpsc::sync_channel::<Result<OpenedExclusiveMeta, CoreError>>(1);

    let handle = thread::Builder::new()
        .name("tonedeaf-wasapi-exclusive".into())
        .spawn(move || unsafe {
            let com_hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            if com_hr.is_err() {
                let _ = init_tx.send(Err(CoreError::Audio(format!(
                    "CoInitializeEx failed: {com_hr:?}"
                ))));
                return;
            }

            let init_res = (|| -> Result<
                (IAudioClient, IAudioRenderClient, Arc<OwnedEvent>, u32, u32, ExclusiveSampleFormat, String, rtrb::Consumer<StereoFrame>, rtrb::Producer<StereoFrame>),
                CoreError,
            > {
                let (device, actual_name) = find_render_device(target_name.as_deref())?;
                let mut audio_client: IAudioClient = device
                    .Activate(CLSCTX_ALL, None)
                    .map_err(|e| CoreError::Audio(format!("IAudioClient Activate failed: {e}")))?;

                let (wf, sample_rate, sample_fmt) =
                    negotiate_format(&audio_client, desired_sample_rate)?;

                let mut default_period = 0i64;
                let mut min_period = 0i64;
                let _ = audio_client.GetDevicePeriod(Some(&mut default_period), Some(&mut min_period));
                if default_period <= 0 {
                    default_period = 100_000; // 10 ms fallback
                }

                let init_hr = audio_client.Initialize(
                    AUDCLNT_SHAREMODE_EXCLUSIVE,
                    AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                    default_period,
                    default_period,
                    &wf.Format as *const WAVEFORMATEX,
                    None,
                );

                if let Err(err) = init_hr {
                    if err.code().0 == AUDCLNT_E_BUFFER_SIZE_NOT_ALIGNED_HR {
                        let frames = audio_client
                            .GetBufferSize()
                            .map_err(|e| CoreError::Audio(format!("GetBufferSize failed: {e}")))?;
                        let aligned_hns =
                            ((10_000_000.0 * frames as f64 / sample_rate as f64) + 0.5) as i64;
                        drop(audio_client);
                        audio_client = device.Activate(CLSCTX_ALL, None).map_err(|e| {
                            CoreError::Audio(format!("IAudioClient re-Activate failed: {e}"))
                        })?;
                        audio_client
                            .Initialize(
                                AUDCLNT_SHAREMODE_EXCLUSIVE,
                                AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                                aligned_hns,
                                aligned_hns,
                                &wf.Format as *const WAVEFORMATEX,
                                None,
                            )
                            .map_err(|e| {
                                CoreError::Audio(format!(
                                    "WASAPI Exclusive Initialize failed (aligned): {e}"
                                ))
                            })?;
                    } else {
                        return Err(CoreError::Audio(format!(
                            "WASAPI Exclusive Initialize failed: {err}"
                        )));
                    }
                }

                let event = Arc::new(OwnedEvent::from_handle(
                    CreateEventW(None, false, false, None)
                        .map_err(|e| CoreError::Audio(format!("CreateEventW failed: {e}")))?,
                ));
                if let Err(e) = audio_client.SetEventHandle(event.raw()) {
                    return Err(CoreError::Audio(format!("SetEventHandle failed: {e}")));
                }

                let buffer_frames = audio_client
                    .GetBufferSize()
                    .map_err(|e| CoreError::Audio(format!("GetBufferSize failed: {e}")))?;
                let render_client: IAudioRenderClient = audio_client
                    .GetService()
                    .map_err(|e| CoreError::Audio(format!("IAudioRenderClient failed: {e}")))?;

                // Pre-fill silence buffer before Start()
                if let Ok(ptr) = render_client.GetBuffer(buffer_frames) {
                    let total_bytes = (buffer_frames as usize) * (wf.Format.nBlockAlign as usize);
                    std::ptr::write_bytes(ptr, 0, total_bytes);
                    let _ = render_client.ReleaseBuffer(buffer_frames, 0);
                }

                audio_client
                    .Start()
                    .map_err(|e| CoreError::Audio(format!("WASAPI Start failed: {e}")))?;

                let ring_capacity = (sample_rate as usize) * 3;
                let (producer, consumer) = rtrb::RingBuffer::<StereoFrame>::new(ring_capacity);

                Ok((
                    audio_client,
                    render_client,
                    event,
                    buffer_frames,
                    sample_rate,
                    sample_fmt,
                    actual_name,
                    consumer,
                    producer,
                ))
            })();

            let (
                audio_client,
                render_client,
                event,
                buffer_frames,
                sample_rate,
                sample_fmt,
                actual_name,
                mut consumer,
                producer,
            ) = match init_res {
                Ok(v) => v,
                Err(e) => {
                    let _ = init_tx.send(Err(e));
                    CoUninitialize();
                    return;
                }
            };

            let prev_sr = shared
                .device_sample_rate
                .swap(sample_rate, Ordering::AcqRel);
            if prev_sr > 0 && prev_sr != sample_rate {
                let prev_frames = shared.played_frames.load(Ordering::Acquire);
                let scaled = (prev_frames * sample_rate as u64) / prev_sr as u64;
                shared.played_frames.store(scaled, Ordering::Release);
            }
            if let Ok(mut dn) = shared.output_device_name.lock() {
                *dn = actual_name.clone();
            }
            if let Ok(mut fmt_name) = shared.output_sample_format.lock() {
                *fmt_name = sample_fmt.label().to_string();
            }
            shared
                .output_bit_depth
                .store(sample_fmt.valid_bits(), Ordering::Release);
            if let Ok(mut mode_name) = shared.output_mode.lock() {
                *mode_name = "WASAPI Exclusive".to_string();
            }

            let _ = init_tx.send(Ok(OpenedExclusiveMeta {
                producer,
                device_name: actual_name,
                sample_rate,
                format_label: sample_fmt.label().to_string(),
                wake_event: Arc::clone(&event),
            }));

            let rebuffer_min = (sample_rate as usize) / 2;
            let ramp_step = 1.0f32 / ((sample_rate as f32 * 0.020).max(64.0));
            let mut current_gain = 0.0f32;
            let mut current_rg = f32::from_bits(shared.active_rg_bits.load(Ordering::Acquire));
            let mut last_gen = 0u64;
            let mut cb_track_seq = shared.playing_track_seq.load(Ordering::Acquire);
            let mut eq = StereoEqualizer::new(sample_rate);
            let mut last_eq_gen = 0u64;
            let mut live_rebuffering = false;
            let mut f32_buf = vec![0.0f32; (buffer_frames as usize) * 2];

            while !stop_thread.load(Ordering::Acquire) {
                let wait = WaitForSingleObject(event.raw(), 200);
                if stop_thread.load(Ordering::Acquire) {
                    break;
                }
                if wait != WAIT_OBJECT_0 {
                    continue;
                }
                match render_client.GetBuffer(buffer_frames) {
                    Ok(ptr) => {
                        fill_output_f32(
                            &mut f32_buf,
                            2,
                            &mut consumer,
                            &shared,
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
                        write_converted(ptr, &f32_buf, sample_fmt);
                        if let Err(err) = render_client.ReleaseBuffer(buffer_frames, 0) {
                            if err.code().0 == AUDCLNT_E_DEVICE_INVALIDATED_HR {
                                shared.device_lost.store(true, Ordering::Release);
                                break;
                            }
                        }
                    }
                    Err(err) => {
                        if err.code().0 == AUDCLNT_E_DEVICE_INVALIDATED_HR {
                            shared.device_lost.store(true, Ordering::Release);
                            break;
                        }
                    }
                }
            }

            let _ = audio_client.Stop();
            drop(render_client);
            drop(audio_client);
            drop(event);
            CoUninitialize();
        })
        .map_err(|e| CoreError::Audio(format!("failed to spawn WASAPI exclusive thread: {e}")))?;

    let meta = init_rx
        .recv()
        .map_err(|_| CoreError::Audio("WASAPI exclusive thread exited during init.".into()))??;

    Ok(WasapiExclusiveOutput {
        stop,
        wake_event: meta.wake_event,
        handle: Some(handle),
        device_name: meta.device_name,
        sample_rate: meta.sample_rate,
        sample_format_label: meta.format_label,
        producer: meta.producer,
    })
}
