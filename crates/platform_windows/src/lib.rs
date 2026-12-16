pub mod smtc;
pub mod taskbar;

pub use smtc::{MediaControlAction, WindowsSmtcBridge};
pub use taskbar::WindowsTaskbarBridge;

use tonedeaf_core::traits::CoreError;
use tonedeaf_core::StorageScanner;
use walkdir::WalkDir;

#[derive(Default)]
pub struct WindowsStorageScanner;

impl StorageScanner for WindowsStorageScanner {
    fn scan_roots(&self, roots: &[String]) -> Result<Vec<String>, CoreError> {
        let mut files = Vec::new();
        for root in roots {
            for entry in WalkDir::new(root).into_iter().filter_map(Result::ok) {
                if entry.file_type().is_file() && is_supported_audio(entry.path()) {
                    files.push(entry.path().to_string_lossy().into_owned());
                }
            }
        }
        Ok(files)
    }
}

fn is_supported_audio(path: &std::path::Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("mp3" | "flac" | "m4a" | "aac" | "wav" | "opus" | "alac")
    )
}
