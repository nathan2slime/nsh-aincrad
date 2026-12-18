use super::{DetectionError, MediaSession, PlaybackState, nonempty};
use mpris::{PlaybackStatus, PlayerFinder};

pub(super) fn sessions() -> Result<Vec<MediaSession>, DetectionError> {
    let finder =
        PlayerFinder::new().map_err(|e| DetectionError::new("connect to MPRIS", None, e))?;
    let players = finder
        .find_all()
        .map_err(|e| DetectionError::new("enumerate MPRIS players", None, e))?;
    players
        .into_iter()
        .map(|player| {
            let id = player.bus_name();
            let state = match player
                .get_playback_status()
                .map_err(|e| DetectionError::new("read playback state", Some(id), e))?
            {
                PlaybackStatus::Playing => PlaybackState::Playing,
                PlaybackStatus::Paused => PlaybackState::Paused,
                PlaybackStatus::Stopped => PlaybackState::Stopped,
            };
            let metadata = player
                .get_metadata()
                .map_err(|e| DetectionError::new("read metadata", Some(id), e))?;
            Ok(MediaSession {
                source_id: id.to_owned(),
                source_name: nonempty(player.identity()),
                state,
                title: metadata.title().and_then(nonempty),
                artists: metadata
                    .artists()
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(nonempty)
                    .collect(),
                album: metadata.album_name().and_then(nonempty),
            })
        })
        .collect()
}
