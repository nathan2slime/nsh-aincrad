//! Blocking snapshots of desktop media sessions. No audio capture is performed.

use crate::media::{DetectionError, MediaSession, PlaybackState};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod vlc;
#[cfg(windows)]
mod windows_sessions;

fn nonempty(value: &str) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value.to_owned())
    }
}

/// Enumerates sessions, including paused and stopped ones. An empty vector means
/// no sessions were found. If any session cannot be read, the whole snapshot
/// fails rather than silently returning incomplete information. Sessions can
/// disappear or change between individual platform calls.
///
/// This function blocks; call it on a worker thread in asynchronous or UI code.
#[cfg(target_os = "linux")]
pub fn sessions() -> Result<Vec<MediaSession>, DetectionError> {
    linux::sessions()
}

#[cfg(target_os = "windows")]
pub fn sessions() -> Result<Vec<MediaSession>, DetectionError> {
    windows_sessions::sessions()
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn sessions() -> Result<Vec<MediaSession>, DetectionError> {
    Err(DetectionError::new(
        "enumerate media sessions",
        None,
        "unsupported operating system",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    #[ignore = "requires a media file open in VLC on Windows"]
    fn detects_open_vlc_media() {
        let snapshot = sessions().unwrap();
        let vlc = snapshot
            .iter()
            .find(|s| s.source_id.to_ascii_lowercase().contains("vlc"));
        let vlc = vlc.expect("VLC missing from the Windows snapshot");
        assert!(vlc.title.as_ref().is_some_and(|title| !title.is_empty()));
        println!("VLC: {:?}, title present", vlc.state);
    }

    #[test]
    fn empty_metadata_is_absent() {
        assert_eq!(nonempty(""), None);
        assert_eq!(nonempty("song"), Some("song".to_owned()));
    }
}
