use super::{DetectionError, MediaSession, PlaybackState, nonempty, vlc};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

pub(super) fn sessions() -> Result<Vec<MediaSession>, DetectionError> {
    // Each snapshot runs on a fresh worker. Both WinRT and Core Audio need COM.
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { RoUninitialize() };
        }
    }
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }
        .map_err(|e| DetectionError::new("initialize Windows Runtime", None, e))?;
    let _apartment = Apartment;

    let manager = Manager::RequestAsync()
        .and_then(|op| op.get())
        .map_err(|e| DetectionError::new("request media session manager", None, e))?;
    let sessions = manager
        .GetSessions()
        .map_err(|e| DetectionError::new("enumerate media sessions", None, e))?;
    let count = sessions
        .Size()
        .map_err(|e| DetectionError::new("count media sessions", None, e))?;
    let mut result = Vec::with_capacity(count as usize);
    for index in 0..count {
        let session = sessions
            .GetAt(index)
            .map_err(|e| DetectionError::new("read media session", None, e))?;
        let id = session
            .SourceAppUserModelId()
            .map_err(|e| DetectionError::new("read source ID", None, e))?
            .to_string_lossy();
        let status = session
            .GetPlaybackInfo()
            .and_then(|info| info.PlaybackStatus())
            .map_err(|e| DetectionError::new("read playback state", Some(&id), e))?;
        let state = match status {
            Status::Playing => PlaybackState::Playing,
            Status::Paused => PlaybackState::Paused,
            Status::Stopped | Status::Closed => PlaybackState::Stopped,
            Status::Changing => PlaybackState::Changing,
            _ => PlaybackState::Unknown,
        };
        let properties = session
            .TryGetMediaPropertiesAsync()
            .and_then(|op| op.get())
            .map_err(|e| DetectionError::new("read metadata", Some(&id), e))?;
        let title = properties
            .Title()
            .map_err(|e| DetectionError::new("read title", Some(&id), e))?
            .to_string_lossy();
        let artist = properties
            .Artist()
            .map_err(|e| DetectionError::new("read artist", Some(&id), e))?
            .to_string_lossy();
        let album = properties
            .AlbumTitle()
            .map_err(|e| DetectionError::new("read album", Some(&id), e))?
            .to_string_lossy();
        result.push(MediaSession {
            source_id: id,
            source_name: None,
            state,
            title: nonempty(&title),
            artists: nonempty(&artist).into_iter().collect(),
            album: nonempty(&album),
        });
    }
    vlc::supplement(&mut result);
    Ok(result)
}
