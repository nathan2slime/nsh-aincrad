//! Shared session model for native backends.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Playing,
    Paused,
    Stopped,
    Changing,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaSession {
    /// Platform session ID, or vlc.exe:<pid> for legacy VLC.
    pub source_id: String,
    /// Human-readable player identity, when available.
    pub source_name: Option<String>,
    pub state: PlaybackState,
    pub title: Option<String>,
    pub artists: Vec<String>,
    pub album: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectionError {
    pub operation: &'static str,
    pub source_id: Option<String>,
    pub detail: String,
}

impl DetectionError {
    pub fn new(operation: &'static str, source_id: Option<&str>, error: impl fmt::Display) -> Self {
        Self {
            operation,
            source_id: source_id.map(str::to_owned),
            detail: error.to_string(),
        }
    }
}

impl fmt::Display for DetectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.operation)?;
        if let Some(source) = &self.source_id {
            write!(f, " ({source})")?;
        }
        write!(f, ": {}", self.detail)
    }
}

impl std::error::Error for DetectionError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_includes_operation_and_source() {
        let error = DetectionError::new("read metadata", Some("player"), "disconnected");
        assert_eq!(error.to_string(), "read metadata (player): disconnected");
    }
}
