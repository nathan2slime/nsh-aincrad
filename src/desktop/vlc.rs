//! VLC 3 on Windows can play a file without publishing a system media session.

use super::{MediaSession, PlaybackState};
use windows::{
    Win32::{
        Foundation::{BOOL, HWND, LPARAM},
        Media::Audio::{
            AudioSessionStateActive as ACTIVE, AudioSessionStateInactive as INACTIVE,
            DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
            MMDeviceEnumerator, eRender,
        },
        System::{
            Com::{CLSCTX_ALL, CoCreateInstance},
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
        },
    },
    core::{Interface, Owned},
};

fn media_title(caption: &str) -> Option<&str> {
    let (title, player) = caption.rsplit_once(" - ")?;
    // The player suffix is localized. Keep dashes inside the media name.
    let title = title.trim();
    (!title.is_empty()
        && player
            .split_whitespace()
            .any(|s| s.eq_ignore_ascii_case("vlc")))
    .then_some(title)
}

struct VlcWindow {
    pid: u32,
    title: Option<String>,
}

unsafe extern "system" fn visit_window(hwnd: HWND, param: LPARAM) -> BOOL {
    // EnumWindows is synchronous and passes back the vector borrowed by supplement.
    let players = unsafe { &mut *(param.0 as *mut Vec<VlcWindow>) };
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if let Some(player) = players
        .iter_mut()
        .find(|p| p.pid == pid && p.title.is_none())
        && unsafe { IsWindowVisible(hwnd) }.as_bool()
    {
        let mut text = [0u16; 2048];
        let len = unsafe { GetWindowTextW(hwnd, &mut text) } as usize;
        player.title = media_title(&String::from_utf16_lossy(&text[..len])).map(str::to_owned);
    }
    BOOL(1)
}

// A paused player usually keeps an inactive audio stream. Without a matching
// stream (e.g. video without an audio track), a window alone cannot prove playback.
fn playback_state(pid: u32) -> windows::core::Result<PlaybackState> {
    let mut state = PlaybackState::Unknown;
    // Called on the initialized snapshot worker; COM objects stay on this thread.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let outputs = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for index in 0..outputs.GetCount()? {
            let Ok(streams) = outputs
                .Item(index)
                .and_then(|output| output.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None))
                .and_then(|manager| manager.GetSessionEnumerator())
            else {
                continue;
            };
            for i in 0..streams.GetCount().unwrap_or_default() {
                let Ok(stream) = streams
                    .GetSession(i)
                    .and_then(|s| s.cast::<IAudioSessionControl2>())
                else {
                    continue;
                };
                if stream.GetProcessId().ok() != Some(pid) {
                    continue;
                }
                match stream.GetState() {
                    Ok(ACTIVE) => return Ok(PlaybackState::Playing),
                    Ok(INACTIVE) => state = PlaybackState::Paused,
                    _ => {}
                }
            }
        }
    }
    Ok(state)
}

pub(super) fn supplement(sessions: &mut Vec<MediaSession>) {
    if sessions.iter().any(|session| {
        session
            .source_id
            .split(['\\', '/', '.', '!'])
            .any(|s| s.eq_ignore_ascii_case("vlc"))
    }) {
        return;
    }

    // Only read captions from vlc.exe. A browser tab can also end in "VLC".
    let mut players = Vec::new();
    unsafe {
        let Ok(handle) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return;
        };
        let snapshot = Owned::new(handle);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = Process32FirstW(*snapshot, &mut entry);
        while found.is_ok() {
            let name = entry
                .szExeFile
                .split(|&c| c == 0)
                .next()
                .unwrap_or_default();
            if name.len() == "vlc.exe".len()
                && String::from_utf16_lossy(name).eq_ignore_ascii_case("vlc.exe")
            {
                players.push(VlcWindow {
                    pid: entry.th32ProcessID,
                    title: None,
                });
            }
            found = Process32NextW(*snapshot, &mut entry);
        }
        if players.is_empty() {
            return;
        }
        let param = LPARAM(std::ptr::from_mut(&mut players) as isize);
        if EnumWindows(Some(visit_window), param).is_err() {
            return;
        }
    }
    for player in players {
        if let Some(title) = player.title {
            sessions.push(MediaSession {
                source_id: format!("vlc.exe:{}", player.pid),
                source_name: Some("VLC media player".into()),
                state: playback_state(player.pid).unwrap_or(PlaybackState::Unknown),
                title: Some(title),
                artists: Vec::new(),
                album: None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_episode_and_strips_only_the_player_suffix() {
        assert_eq!(
            media_title("Show - 00 [1080p].mkv - VLC media player"),
            Some("Show - 00 [1080p].mkv")
        );
        assert_eq!(media_title("Song - Reprodutor de midias VLC"), Some("Song"));
        assert_eq!(media_title("VLC media player"), None);
        assert_eq!(media_title(" - VLC media player"), None);
        assert_eq!(media_title("VLC - Preferences"), None);
    }
}
