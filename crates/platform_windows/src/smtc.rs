use std::io::Cursor;
use std::path::Path;
use std::sync::mpsc::{self, Sender};
use std::thread;
use tonedeaf_core::traits::{CoreError, MediaMetadataSnapshot, PlaybackStatus};
use tonedeaf_core::MediaSessionBridge;
use windows::core::{factory, HSTRING};
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
    SystemMediaTransportControlsTimelineProperties,
};
use windows::Storage::Streams::{
    DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::{
    ISystemMediaTransportControlsInterop, RoInitialize, RO_INIT_MULTITHREADED,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaControlAction {
    Play,
    Pause,
    TogglePlayPause,
    Next,
    Previous,
    Stop,
}

enum SmtcCommand {
    UpdateMetadata(MediaMetadataSnapshot),
    SetStatus(PlaybackStatus),
    UpdateTimeline { position_ms: u64, duration_ms: u64 },
    Shutdown,
}

/// Windows 11 System Media Transport Controls (SMTC) integration on a dedicated WinRT MTA worker.
pub struct WindowsSmtcBridge {
    tx: Option<Sender<SmtcCommand>>,
}

impl Default for WindowsSmtcBridge {
    fn default() -> Self {
        Self { tx: None }
    }
}

impl WindowsSmtcBridge {
    pub fn attach<F>(hwnd_raw: isize, on_action: F) -> Self
    where
        F: Fn(MediaControlAction) + Send + Sync + 'static,
    {
        let (tx, rx) = mpsc::channel();
        let spawn_res = thread::Builder::new()
            .name("tonedeaf-windows-smtc".into())
            .spawn(move || smtc_worker(hwnd_raw, rx, on_action));

        match spawn_res {
            Ok(_) => Self { tx: Some(tx) },
            Err(err) => {
                eprintln!("Failed to spawn SMTC thread: {err}");
                Self { tx: None }
            }
        }
    }
}

impl Drop for WindowsSmtcBridge {
    fn drop(&mut self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(SmtcCommand::Shutdown);
        }
    }
}

impl MediaSessionBridge for WindowsSmtcBridge {
    fn update_metadata(&self, metadata: &MediaMetadataSnapshot) -> Result<(), CoreError> {
        if let Some(tx) = &self.tx {
            let _ = tx.send(SmtcCommand::UpdateMetadata(metadata.clone()));
        }
        Ok(())
    }

    fn set_playback_status(&self, status: PlaybackStatus) -> Result<(), CoreError> {
        if let Some(tx) = &self.tx {
            let _ = tx.send(SmtcCommand::SetStatus(status));
        }
        Ok(())
    }

    fn update_timeline(&self, position_ms: u64, duration_ms: u64) -> Result<(), CoreError> {
        if let Some(tx) = &self.tx {
            let _ = tx.send(SmtcCommand::UpdateTimeline {
                position_ms,
                duration_ms,
            });
        }
        Ok(())
    }
}

fn load_thumbnail_stream(cover_path: &str) -> Option<RandomAccessStreamReference> {
    let path = Path::new(cover_path);
    if !path.is_file() {
        return None;
    }
    let img = image::open(path).ok()?;
    let mut png_bytes = Vec::new();
    img.write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
        .ok()?;

    let stream = InMemoryRandomAccessStream::new().ok()?;
    let out_stream = stream.GetOutputStreamAt(0).ok()?;
    let writer = DataWriter::CreateDataWriter(&out_stream).ok()?;
    writer.WriteBytes(&png_bytes).ok()?;
    writer.StoreAsync().ok()?.join().ok()?;
    writer.FlushAsync().ok()?.join().ok()?;
    RandomAccessStreamReference::CreateFromStream(&stream).ok()
}

fn smtc_worker<F>(hwnd_raw: isize, rx: mpsc::Receiver<SmtcCommand>, on_action: F)
where
    F: Fn(MediaControlAction) + Send + Sync + 'static,
{
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }

    let interop = match factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()
    {
        Ok(i) => i,
        Err(err) => {
            eprintln!("SMTC interop factory unavailable: {err}");
            return;
        }
    };

    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    let smtc: SystemMediaTransportControls = match unsafe { interop.GetForWindow(hwnd) } {
        Ok(s) => s,
        Err(err) => {
            eprintln!("SMTC GetForWindow failed: {err}");
            return;
        }
    };

    let _ = smtc.SetIsEnabled(true);
    let _ = smtc.SetIsPlayEnabled(true);
    let _ = smtc.SetIsPauseEnabled(true);
    let _ = smtc.SetIsNextEnabled(true);
    let _ = smtc.SetIsPreviousEnabled(true);
    let _ = smtc.SetIsStopEnabled(true);
    let _ = smtc.SetPlaybackStatus(MediaPlaybackStatus::Stopped);

    let handler = TypedEventHandler::<
        SystemMediaTransportControls,
        SystemMediaTransportControlsButtonPressedEventArgs,
    >::new(move |_, args| {
        if let Some(args) = args.as_ref() {
            if let Ok(btn) = args.Button() {
                let action = match btn {
                    SystemMediaTransportControlsButton::Play => Some(MediaControlAction::Play),
                    SystemMediaTransportControlsButton::Pause => Some(MediaControlAction::Pause),
                    SystemMediaTransportControlsButton::Next => Some(MediaControlAction::Next),
                    SystemMediaTransportControlsButton::Previous => {
                        Some(MediaControlAction::Previous)
                    }
                    SystemMediaTransportControlsButton::Stop => Some(MediaControlAction::Stop),
                    _ => None,
                };
                if let Some(act) = action {
                    on_action(act);
                }
            }
        }
        Ok(())
    });

    let token = smtc.ButtonPressed(&handler).ok();

    while let Ok(cmd) = rx.recv() {
        match cmd {
            SmtcCommand::Shutdown => break,
            SmtcCommand::SetStatus(status) => {
                let win_status = match status {
                    PlaybackStatus::Playing => MediaPlaybackStatus::Playing,
                    PlaybackStatus::Paused => MediaPlaybackStatus::Paused,
                    PlaybackStatus::Stopped => MediaPlaybackStatus::Stopped,
                };
                let _ = smtc.SetPlaybackStatus(win_status);
            }
            SmtcCommand::UpdateMetadata(meta) => {
                if let Ok(updater) = smtc.DisplayUpdater() {
                    let _ = updater.SetType(MediaPlaybackType::Music);
                    if let Ok(music) = updater.MusicProperties() {
                        let _ = music.SetTitle(&HSTRING::from(meta.title.as_str()));
                        let _ = music.SetArtist(&HSTRING::from(meta.artist.as_str()));
                        let _ = music.SetAlbumTitle(&HSTRING::from(meta.album.as_str()));
                    }
                    if let Some(cover_path) = meta.cover_uri.as_deref() {
                        if let Some(thumb) = load_thumbnail_stream(cover_path) {
                            let _ = updater.SetThumbnail(&thumb);
                        }
                    } else {
                        let _ = updater.SetThumbnail(None);
                    }
                    let _ = updater.Update();
                }
            }
            SmtcCommand::UpdateTimeline {
                position_ms,
                duration_ms,
            } => {
                if let Ok(timeline) = SystemMediaTransportControlsTimelineProperties::new() {
                    let _ = timeline.SetStartTime(TimeSpan { Duration: 0 });
                    let _ = timeline.SetMinSeekTime(TimeSpan { Duration: 0 });
                    let end_100ns = (duration_ms as i64).saturating_mul(10_000);
                    let pos_100ns = (position_ms as i64)
                        .saturating_mul(10_000)
                        .min(end_100ns.max(0));
                    let _ = timeline.SetEndTime(TimeSpan { Duration: end_100ns });
                    let _ = timeline.SetMaxSeekTime(TimeSpan { Duration: end_100ns });
                    let _ = timeline.SetPosition(TimeSpan { Duration: pos_100ns });
                    let _ = smtc.UpdateTimelineProperties(&timeline);
                }
            }
        }
    }

    if let Some(tok) = token {
        let _ = smtc.RemoveButtonPressed(tok);
    }
}
