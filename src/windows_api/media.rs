use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

use crate::state::{friendly_app_name, MediaInfo, MediaPlaybackState, MediaSource};

#[derive(Clone, Copy, Debug)]
pub enum MediaCommand {
    PlayPause(MediaSource),
    Next(MediaSource),
    Previous(MediaSource),
    Seek(MediaSource, u64),
    SetPreferredSource(MediaSource),
    RefreshNow,
}

pub struct MediaBridge {
    pub tx: Sender<MediaCommand>,
    pub rx: Receiver<MediaInfo>,
}

struct TimelineAnchor {
    track_key: String,
    last_raw_secs: u64,
    base_secs: u64,
    playing_since: Option<Instant>,
    seek_hold: Option<(u64, Instant)>,
}

impl Default for TimelineAnchor {
    fn default() -> Self {
        Self {
            track_key: String::new(),
            last_raw_secs: 0,
            base_secs: 0,
            playing_since: None,
            seek_hold: None,
        }
    }
}

pub fn start_media_worker() -> MediaBridge {
    let (cmd_tx, cmd_rx) = mpsc::channel::<MediaCommand>();
    let (info_tx, info_rx) = mpsc::channel::<MediaInfo>();

    thread::spawn(move || {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let mut preferred = MediaSource::Spotify;
        let mut manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
            .ok()
            .and_then(|op| op.get().ok());
        let mut anchor = TimelineAnchor::default();
        let mut pending_cmd: Option<MediaCommand> = None;

        loop {
            if manager.is_none() {
                manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                    .ok()
                    .and_then(|op| op.get().ok());
            }

            let mut drain_cmd = |cmd: MediaCommand| {
                match cmd {
                    MediaCommand::SetPreferredSource(src) => preferred = src,
                    MediaCommand::PlayPause(src) => {
                        if let Some(ref mgr) = manager {
                            if let Some(sess) = pick_session(mgr, src) {
                                let _ = sess.TryTogglePlayPauseAsync();
                            }
                        }
                    }
                    MediaCommand::Next(src) => {
                        if let Some(ref mgr) = manager {
                            if let Some(sess) = pick_session(mgr, src) {
                                let _ = sess.TrySkipNextAsync();
                            }
                        }
                    }
                    MediaCommand::Previous(src) => {
                        if let Some(ref mgr) = manager {
                            if let Some(sess) = pick_session(mgr, src) {
                                let _ = sess.TrySkipPreviousAsync();
                            }
                        }
                    }
                    MediaCommand::Seek(src, secs) => {
                        if let Some(ref mgr) = manager {
                            if let Some(sess) = pick_session(mgr, src) {
                                let start_ticks = sess
                                    .GetTimelineProperties()
                                    .ok()
                                    .and_then(|tl| tl.StartTime().ok())
                                    .map(|t| t.Duration)
                                    .unwrap_or(0);
                                let target_ticks = start_ticks + (secs as i64) * 10_000_000;
                                if let Ok(op) = sess.TryChangePlaybackPositionAsync(target_ticks) {
                                    let _ = op.get();
                                }
                                anchor.base_secs = secs;
                                anchor.last_raw_secs = secs;
                                anchor.seek_hold = Some((secs, Instant::now()));
                                if anchor.playing_since.is_some() {
                                    anchor.playing_since = Some(Instant::now());
                                }
                            }
                        }
                    }
                    MediaCommand::RefreshNow => {}
                }
            };

            if let Some(cmd) = pending_cmd.take() {
                drain_cmd(cmd);
            }
            while let Ok(cmd) = cmd_rx.try_recv() {
                drain_cmd(cmd);
            }

            let info = if let Some(ref mgr) = manager {
                read_media_info(mgr, preferred, &mut anchor)
            } else {
                MediaInfo::default()
            };
            if info_tx.send(info).is_err() {
                break;
            }
            match cmd_rx.recv_timeout(Duration::from_millis(450)) {
                Ok(cmd) => pending_cmd = Some(cmd),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    MediaBridge {
        tx: cmd_tx,
        rx: info_rx,
    }
}

fn is_spotify_id(app_id: &str) -> bool {
    app_id.to_ascii_lowercase().contains("spotify")
}

fn pick_session(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
    preferred: MediaSource,
) -> Option<GlobalSystemMediaTransportControlsSession> {
    let list = mgr.GetSessions().ok()?;
    let count = list.Size().ok()?;
    let mut spotify_sess = None;
    let mut system_sess = None;

    for i in 0..count {
        if let Ok(sess) = list.GetAt(i) {
            let app_id = sess
                .SourceAppUserModelId()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default();
            if is_spotify_id(&app_id) {
                if spotify_sess.is_none() {
                    spotify_sess = Some(sess);
                }
            } else if system_sess.is_none() {
                system_sess = Some(sess);
            }
        }
    }

    match preferred {
        MediaSource::Spotify => spotify_sess.or(system_sess),
        MediaSource::System => system_sess.or(spotify_sess),
    }
}

fn read_media_info(
    mgr: &GlobalSystemMediaTransportControlsSessionManager,
    preferred: MediaSource,
    anchor: &mut TimelineAnchor,
) -> MediaInfo {
    let mut info = MediaInfo {
        source: preferred,
        ..MediaInfo::default()
    };

    let Ok(list) = mgr.GetSessions() else {
        return info;
    };
    let count = list.Size().unwrap_or(0);

    let mut spotify_sess = None;
    let mut system_sess = None;
    for i in 0..count {
        if let Ok(sess) = list.GetAt(i) {
            let app_id = sess
                .SourceAppUserModelId()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default();
            if is_spotify_id(&app_id) {
                info.has_spotify_session = true;
                if spotify_sess.is_none() {
                    spotify_sess = Some((sess, app_id));
                }
            } else {
                info.has_system_session = true;
                if system_sess.is_none() {
                    system_sess = Some((sess, app_id));
                }
            }
        }
    }

    let chosen = match preferred {
        MediaSource::Spotify => spotify_sess.or(system_sess),
        MediaSource::System => system_sess.or(spotify_sess),
    };

    let Some((sess, app_id)) = chosen else {
        info.state = MediaPlaybackState::Idle;
        *anchor = TimelineAnchor::default();
        return info;
    };

    info.source = if is_spotify_id(&app_id) {
        MediaSource::Spotify
    } else {
        MediaSource::System
    };
    info.app_label = if info.source == MediaSource::Spotify {
        "Spotify".to_string()
    } else if app_id.to_ascii_lowercase().ends_with(".exe") {
        friendly_app_name(&app_id)
    } else {
        let short = app_id.split(['.', '!']).next().unwrap_or(&app_id);
        friendly_app_name(short)
    };

    if let Ok(pb) = sess.GetPlaybackInfo() {
        if let Ok(status) = pb.PlaybackStatus() {
            info.state = match status {
                GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing => {
                    MediaPlaybackState::Playing
                }
                GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused => {
                    MediaPlaybackState::Paused
                }
                _ => MediaPlaybackState::Idle,
            };
        }
    }

    if let Ok(op) = sess.TryGetMediaPropertiesAsync() {
        if let Ok(props) = op.get() {
            info.title = props.Title().map(|s| s.to_string_lossy()).unwrap_or_default();
            info.artist = props.Artist().map(|s| s.to_string_lossy()).unwrap_or_default();
        }
    }

    if info.title.is_empty() && info.state != MediaPlaybackState::Idle {
        info.title = "Active Media".to_string();
    }
    if info.title.is_empty() {
        info.state = MediaPlaybackState::Idle;
    }

    let mut raw_pos_100ns = 0i64;
    let mut raw_start_100ns = 0i64;
    let mut raw_end_100ns = 0i64;
    let mut last_updated_100ns = 0i64;

    if let Ok(tl) = sess.GetTimelineProperties() {
        raw_pos_100ns = tl.Position().map(|p| p.Duration).unwrap_or(0);
        raw_start_100ns = tl.StartTime().map(|s| s.Duration).unwrap_or(0);
        raw_end_100ns = tl.EndTime().map(|e| e.Duration).unwrap_or(0);
        last_updated_100ns = tl.LastUpdatedTime().map(|d| d.UniversalTime).unwrap_or(0);
    }

    let span_100ns = (raw_end_100ns - raw_start_100ns).max(0);
    info.duration_secs = (span_100ns / 10_000_000) as u64;

    let raw_rel_100ns = (raw_pos_100ns - raw_start_100ns).max(0);
    let raw_pos_secs = (raw_rel_100ns / 10_000_000) as u64;

    // 1. Try SMTC timestamp extrapolation (Spotify/Chrome push Position snapshots + LastUpdatedTime).
    let mut extrapolated_secs = None;
    if info.state == MediaPlaybackState::Playing && last_updated_100ns > 0 {
        let ft = unsafe { GetSystemTimeAsFileTime() };
        let now_100ns = ((ft.dwHighDateTime as i64) << 32) | (ft.dwLowDateTime as u32 as i64);
        let delta = now_100ns - last_updated_100ns;
        // Sanity window: non-negative and under 12 hours
        if (0..=(12 * 3600 * 10_000_000i64)).contains(&delta) {
            let live_100ns = raw_rel_100ns + delta;
            let live_secs = (live_100ns / 10_000_000) as u64;
            if live_secs > raw_pos_secs || delta > 10_000_000 {
                extrapolated_secs = Some(live_secs);
            }
        }
    }

    // 2. Local clock fallback for players that update Position only on track change / seek or leave LastUpdatedTime unset.
    let key = format!("{}|{}|{}", app_id, info.title, info.artist);
    if key != anchor.track_key {
        anchor.track_key = key;
        anchor.last_raw_secs = raw_pos_secs;
        anchor.base_secs = raw_pos_secs;
        anchor.playing_since = if info.state == MediaPlaybackState::Playing {
            Some(Instant::now())
        } else {
            None
        };
    } else if raw_pos_secs != anchor.last_raw_secs {
        anchor.last_raw_secs = raw_pos_secs;
        anchor.base_secs = raw_pos_secs;
        if info.state == MediaPlaybackState::Playing {
            anchor.playing_since = Some(Instant::now());
        }
    } else if info.state == MediaPlaybackState::Playing {
        if anchor.playing_since.is_none() {
            anchor.playing_since = Some(Instant::now());
        }
    } else if let Some(since) = anchor.playing_since.take() {
        anchor.base_secs = anchor.base_secs.saturating_add(since.elapsed().as_secs());
    }

    let local_secs = if let Some(since) = anchor.playing_since {
        anchor.base_secs.saturating_add(since.elapsed().as_secs())
    } else {
        anchor.base_secs
    };

    let mut final_pos = extrapolated_secs.unwrap_or(local_secs);
    if let Some((held_secs, held_at)) = anchor.seek_hold {
        let elapsed = held_at.elapsed();
        if elapsed < Duration::from_millis(1600) && final_pos.abs_diff(held_secs) > 3 {
            final_pos = if info.state == MediaPlaybackState::Playing {
                held_secs.saturating_add(elapsed.as_secs())
            } else {
                held_secs
            };
        } else {
            anchor.seek_hold = None;
        }
    }
    if info.duration_secs > 0 {
        final_pos = final_pos.min(info.duration_secs);
    }
    info.position_secs = final_pos;

    info
}
