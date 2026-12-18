use crate::media::{MediaSession, PlaybackState};

pub(crate) fn parse(raw: &str) -> Result<Vec<MediaSession>, Box<dyn std::error::Error>> {
    let value: serde_json::Value = serde_json::from_str(raw)?;
    if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
        return Err(error.to_owned().into());
    }
    let entries = value
        .get("sessions")
        .and_then(|v| v.as_array())
        .ok_or("missing sessions")?;
    entries
        .iter()
        .map(|entry| {
            let string = |key: &str| entry.get(key).and_then(|v| v.as_str()).map(str::to_owned);
            Ok(MediaSession {
                source_id: string("sourceId").ok_or("missing sourceId")?,
                source_name: string("sourceName"),
                state: match string("state").as_deref() {
                    Some("playing") => PlaybackState::Playing,
                    Some("paused") => PlaybackState::Paused,
                    Some("stopped") => PlaybackState::Stopped,
                    Some("changing") => PlaybackState::Changing,
                    _ => PlaybackState::Unknown,
                },
                title: string("title"),
                artists: entry
                    .get("artists")
                    .and_then(|v| v.as_array())
                    .ok_or("missing artists")?
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect(),
                album: string("album"),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multiple_sessions_from_one_package() {
        let raw = r#"{"sessions":[{"sourceId":"player:1","state":"playing","artists":[]},
            {"sourceId":"player:2","state":"paused","artists":[]}]}"#;
        let entries = parse(raw).unwrap();
        assert_eq!(entries.len(), 2);
        assert_ne!(entries[0].source_id, entries[1].source_id);
    }

    #[test]
    fn reports_backend_and_malformed_responses() {
        assert!(parse(r#"{"error":"listener not enabled"}"#).is_err());
        assert!(parse(r#"{"sessions":[{"sourceId":"player:1"}]}"#).is_err());
    }
}
