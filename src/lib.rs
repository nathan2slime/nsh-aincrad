use nsh_core::prelude::*;
use serde_json::json;

#[cfg(target_os = "android")]
mod android;
#[cfg(any(target_os = "android", test))]
#[path = "android/sessions.rs"]
mod android_sessions;
#[cfg(not(target_os = "android"))]
mod desktop;
mod media;

#[native_module("nsh-aincrad/native")]
fn native(registry: &mut Registry) {
    registry.module::<MediaDetection>();
}

#[module]
pub struct MediaDetection;

async fn background_monitor(method: &'static str, interval: Option<String>) -> String {
    let (sender, receiver) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        #[cfg(all(target_os = "android", feature = "android-background-monitor"))]
        let result = (|| -> Result<String, String> {
            let interval = interval
                .map(|value| {
                    value
                        .parse::<i64>()
                        .map_err(|_| "Invalid intervalMs".to_owned())
                })
                .transpose()?;
            if interval.is_some_and(|value| value < 1000) {
                return Err("intervalMs must be at least 1000".into());
            }
            android::background_monitor(method, interval).map_err(|error| error.to_string())
        })();
        #[cfg(all(target_os = "android", not(feature = "android-background-monitor")))]
        let result: Result<String, String> = {
            let _ = (method, interval);
            Err("Android background monitor is disabled; enable the android-background-monitor Cargo feature".into())
        };
        #[cfg(not(target_os = "android"))]
        let result: Result<String, String> = {
            let _ = (method, interval);
            Err("Background monitor is only available on Android".into())
        };
        let _ = sender.send(result.unwrap_or_else(|error| json!({ "error": error }).to_string()));
    });
    receiver
        .await
        .unwrap_or_else(|_| json!({ "error": "Background monitor worker failed" }).to_string())
}

#[module]
impl MediaDetection {
    pub async fn start_background_monitor(interval_ms: String) -> String {
        background_monitor("start", Some(interval_ms)).await
    }

    pub async fn stop_background_monitor() -> String {
        background_monitor("stop", None).await
    }

    pub async fn get_background_monitor_status() -> String {
        background_monitor("status", None).await
    }

    pub async fn drain_background_monitor_events() -> String {
        background_monitor("drain", None).await
    }

    pub async fn snapshot() -> String {
        let (sender, receiver) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            #[cfg(target_os = "android")]
            let sessions = android::sessions();
            #[cfg(not(target_os = "android"))]
            let sessions = desktop::sessions();
            let result = match sessions {
                Ok(sessions) => {
                    let sessions: Vec<_> = sessions
                        .into_iter()
                        .map(|session| {
                            json!({
                                "sourceId": session.source_id,
                                "sourceName": session.source_name,
                                "state": match session.state {
                                    media::PlaybackState::Playing => "playing",
                                    media::PlaybackState::Paused => "paused",
                                    media::PlaybackState::Stopped => "stopped",
                                    media::PlaybackState::Changing => "changing",
                                    media::PlaybackState::Unknown => "unknown",
                                },
                                "title": session.title,
                                "artists": session.artists,
                                "album": session.album,
                            })
                        })
                        .collect();
                    json!({ "sessions": sessions })
                }
                Err(error) => json!({ "error": error.to_string() }),
            };
            let _ = sender.send(result.to_string());
        });
        receiver
            .await
            .unwrap_or_else(|_| json!({ "error": "Media detection worker failed" }).to_string())
    }

    pub async fn notification_access() -> String {
        #[cfg(target_os = "android")]
        let result = android::has_access()
            .map(|access| json!({ "access": access }))
            .map_err(|error| error.to_string());
        #[cfg(not(target_os = "android"))]
        let result: Result<serde_json::Value, String> =
            Err("Notification access is only available on Android".into());
        match result {
            Ok(value) => value.to_string(),
            Err(error) => json!({ "error": error }).to_string(),
        }
    }

    pub async fn open_notification_settings() -> String {
        #[cfg(target_os = "android")]
        let result = android::open_settings().map_err(|error| error.to_string());
        #[cfg(not(target_os = "android"))]
        let result: Result<(), String> =
            Err("Notification settings are only available on Android".into());
        match result {
            Ok(()) => json!({ "ok": true }).to_string(),
            Err(error) => json!({ "error": error }).to_string(),
        }
    }
}
