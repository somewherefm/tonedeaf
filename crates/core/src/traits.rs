use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("audio error: {0}")]
    Audio(String),
    #[error("storage error: {0}")]
    Storage(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackSummary {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub cover_hash: Option<String>,
    pub is_favourite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaMetadataSnapshot {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub cover_uri: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackStatus {
    Stopped,
    Playing,
    Paused,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackStateSnapshot {
    pub status: PlaybackStatus,
    pub current_uri: Option<String>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveStreamSnapshot {
    pub active: bool,
    pub state: String,
    pub stream_title: Option<String>,
    pub error: Option<String>,
    pub reconnect_attempt: u32,
    pub bytes_read: u64,
    pub host: Option<String>,
}

impl Default for LiveStreamSnapshot {
    fn default() -> Self {
        Self {
            active: false,
            state: "idle".to_string(),
            stream_title: None,
            error: None,
            reconnect_attempt: 0,
            bytes_read: 0,
            host: None,
        }
    }
}

/// Player-level, URI-based audio playback interface.
/// Desktop uses Rust-first Symphonia + audiopus + rubato + biquad + CPAL.
/// Future Android delegates queue, gapless, and decoding to Media3 ExoPlayer (`content://` URIs).
pub trait AudioBackend: Send + Sync {
    fn play_uri(&self, uri: &str) -> Result<(), CoreError>;
    fn queue_next_uri(&self, uri: Option<&str>) -> Result<(), CoreError>;
    fn pause(&self) -> Result<(), CoreError>;
    fn resume(&self) -> Result<(), CoreError>;
    fn stop(&self) -> Result<(), CoreError>;
    fn seek_ms(&self, position_ms: u64) -> Result<(), CoreError>;
    fn set_volume(&self, volume: f32) -> Result<(), CoreError>;
    fn set_replaygain_db(&self, gain_db: f32, peak: Option<f32>) -> Result<(), CoreError>;
    fn set_next_replaygain_db(&self, _gain_db: f32, _peak: Option<f32>) -> Result<(), CoreError> {
        Ok(())
    }
    fn set_eq_enabled(&self, _enabled: bool) -> Result<(), CoreError> {
        Ok(())
    }
    fn set_eq_bands(&self, gains_db: &[f32; 10]) -> Result<(), CoreError>;
    fn set_volume_curve_exponential(&self, _enabled: bool) -> Result<(), CoreError> {
        Ok(())
    }
    fn set_playback_speed(&self, _speed: f32) -> Result<(), CoreError> {
        Ok(())
    }
    fn set_crossfade_ms(&self, _ms: u32) -> Result<(), CoreError> {
        Ok(())
    }
    fn list_output_devices(&self) -> Result<Vec<AudioDeviceInfo>, CoreError>;
    fn select_output_device(&self, device_id: Option<&str>) -> Result<(), CoreError>;
    fn state(&self) -> PlaybackStateSnapshot;
    fn gapless_transition_count(&self) -> u64 {
        0
    }
    fn play_live_stream(&self, _url: &str, _user_agent: &str) -> Result<(), CoreError> {
        Err(CoreError::Audio(
            "live streaming not supported by backend".into(),
        ))
    }
    fn live_stream_state(&self) -> LiveStreamSnapshot {
        LiveStreamSnapshot::default()
    }

    fn is_buffering(&self) -> bool {
        false
    }
}

/// Platform-agnostic local storage scanner.
/// Desktop uses walkdir over local paths; future Android will query MediaStore / SAF.
pub trait StorageScanner: Send + Sync {
    fn scan_roots(&self, roots: &[String]) -> Result<Vec<String>, CoreError>;
}

/// Platform-agnostic OS media controls integration.
/// Desktop uses Windows SMTC; future Android will use MediaSession.
pub trait MediaSessionBridge: Send + Sync {
    fn update_metadata(&self, metadata: &MediaMetadataSnapshot) -> Result<(), CoreError>;
    fn set_playback_status(&self, status: PlaybackStatus) -> Result<(), CoreError>;
    fn update_timeline(&self, position_ms: u64, duration_ms: u64) -> Result<(), CoreError>;
}
