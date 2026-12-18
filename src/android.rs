//! Android snapshots. Requires the accompanying Java service and manifest entry.
//! Call only after NSH has initialized ndk-context, on a worker thread.

use crate::media::{DetectionError, MediaSession};

mod jni;

#[cfg(feature = "android-background-monitor")]
pub fn background_monitor(method: &str, interval: Option<i64>) -> Result<String, DetectionError> {
    jni::call(
        "com.asuna.mediadetection.MediaMonitorService",
        method,
        interval,
    )
}

pub fn sessions() -> Result<Vec<MediaSession>, DetectionError> {
    let raw = jni::call(
        "com.asuna.mediadetection.MediaDetectionService",
        "snapshot",
        None,
    )?;
    crate::android_sessions::parse(&raw)
        .map_err(|e| DetectionError::new("read Android media sessions", None, e))
}

/// Whether this exact notification listener is enabled by the user.
pub fn has_access() -> Result<bool, DetectionError> {
    match jni::call(
        "com.asuna.mediadetection.MediaDetectionService",
        "hasAccess",
        None,
    )?
    .as_str()
    {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(DetectionError::new(
            "check notification access",
            None,
            "invalid response",
        )),
    }
}

/// Opens the system notification-listener settings; this does not grant access.
pub fn open_settings() -> Result<(), DetectionError> {
    let result = jni::call(
        "com.asuna.mediadetection.MediaDetectionService",
        "openSettings",
        None,
    )?;
    if result == "ok" {
        Ok(())
    } else {
        Err(DetectionError::new(
            "open notification settings",
            None,
            result,
        ))
    }
}
