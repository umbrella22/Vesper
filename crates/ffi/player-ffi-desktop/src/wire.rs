use super::DesktopSession;
use std::time::Duration;

use anyhow::{Result, bail, ensure};
use player_model::{
    MediaTrackKind, MediaTrackSelection, MediaTrackSelectionMode, PresentationState,
};
use player_runtime::{PlayerRuntime, PlayerRuntimeCommand};
use serde_json::{Value, json};

fn milliseconds(value: Duration) -> u64 {
    value.as_millis().min(i64::MAX as u128) as u64
}

pub(crate) fn timeline(runtime: &PlayerRuntime) -> Value {
    let progress = runtime.progress();
    let duration = progress.duration().map(milliseconds);
    let seekable = runtime.capabilities().supports_seek;
    json!({
        "kind": if duration.is_some() { "vod" } else { "live" },
        "positionMs": milliseconds(progress.position()), "durationMs": duration,
        "isSeekable": seekable,
        "seekableRange": duration.filter(|_| seekable).map(|end| json!({"startMs":0,"endMs":end})),
    })
}

fn selection(value: &MediaTrackSelection) -> Value {
    let mode = match value.mode {
        MediaTrackSelectionMode::Auto => "auto",
        MediaTrackSelectionMode::Disabled => "disabled",
        MediaTrackSelectionMode::Track => "track",
    };
    json!({"mode": mode, "trackId": value.track_id})
}

pub(crate) fn snapshot(session: &DesktopSession) -> Value {
    let runtime = &session.runtime;
    let media = runtime.media_info();
    let catalog = &media.track_catalog;
    let selected = &media.track_selection;
    let tracks: Vec<_> = catalog.tracks.iter().map(|track| {
        let kind = match track.kind {
            MediaTrackKind::Video => "video",
            MediaTrackKind::Audio => "audio",
            MediaTrackKind::Subtitle => "subtitle",
        };
        json!({
            "id": track.id, "kind": kind, "label": track.label, "language": track.language,
            "codec": track.codec, "bitRate": track.bit_rate, "width": track.width,
            "height": track.height, "frameRate": track.frame_rate, "channels": track.channels,
            "sampleRate": track.sample_rate, "isDefault": track.is_default, "isForced": track.is_forced,
        })
    }).collect();
    let subtitles = catalog
        .tracks
        .iter()
        .filter(|t| t.kind == MediaTrackKind::Subtitle)
        .count();
    let mut missing = session.source.missing_subtitles(catalog);
    let issue = missing.next();
    let overflow = session.source.subtitle_overflow();
    let missing_count =
        usize::from(issue.is_some()) + missing.count() + overflow.map_or(0, |(_, count)| count);
    let catalog_error = issue.map(|(id, code)| json!({
        "code": code, "phase": "resource", "trackId": id,
        "retriable": code == "subtitle_resource_failed", "message": "The external subtitle could not be loaded."
    })).or_else(|| overflow.map(|(id, _)| json!({
        "code": "subtitle_resource_failed", "phase": "resource", "trackId": id,
        "retriable": false, "message": "The external subtitle track limit was exceeded."
    })));
    let state = match runtime.presentation_state() {
        PresentationState::Ready => "ready",
        PresentationState::Playing => "playing",
        PresentationState::Paused => "paused",
        PresentationState::Finished => "finished",
    };
    json!({
        "playbackState": state, "isBuffering": runtime.is_buffering(),
        "playbackRate": runtime.playback_rate(), "timeline": timeline(runtime),
        "volume": f64::from(session.volume_percent) / 100.0, "muted": session.muted,
        "effectiveVideoTrackId": selected.video.track_id,
        "hasDashManifestTracks": session.source.has_dash_catalog(),
        "subtitleState": {"catalogState": if subtitles == 0 && catalog_error.is_some() { "failed" } else { "ready" },
                          "selectionState": "confirmed", "catalogError": catalog_error,
                          "advertisedTrackCount": subtitles + missing_count, "selectableTrackCount": subtitles},
        "trackCatalog": {"tracks": tracks, "catalogRevision": catalog.catalog_revision,
                         "playbackPath": catalog.playback_path},
        "trackSelection": {"video": selection(&selected.video), "audio": selection(&selected.audio),
                           "subtitle": selection(&selected.subtitle), "confirmedSubtitle": selection(&selected.subtitle),
                           "effectiveSubtitleTrackId": selected.subtitle.track_id},
    })
}

pub(crate) fn apply_command(session: &mut DesktopSession, name: &str, args: Value) -> Result<()> {
    let runtime = &mut session.runtime;
    let command = match name {
        "setVolume" => {
            let volume = args["volume"]
                .as_f64()
                .filter(|v| (0.0..=1.0).contains(v))
                .ok_or_else(|| anyhow::anyhow!("expected volume in 0..1"))?;
            let percent = (volume * 100.0).round() as u8;
            runtime.set_volume(percent)?;
            session.volume_percent = percent;
            return Ok(());
        }
        "setMuted" => {
            let muted = args["muted"]
                .as_bool()
                .ok_or_else(|| anyhow::anyhow!("expected a boolean mute state"))?;
            runtime.set_muted(muted)?;
            session.muted = muted;
            return Ok(());
        }
        "play" => PlayerRuntimeCommand::Play,
        "pause" => PlayerRuntimeCommand::Pause,
        "togglePause" => PlayerRuntimeCommand::TogglePause,
        "stop" => PlayerRuntimeCommand::Stop,
        "setPlaybackRate" => {
            let rate = args["rate"]
                .as_f64()
                .ok_or_else(|| anyhow::anyhow!("missing playback rate"))?
                as f32;
            ensure!(rate.is_finite() && rate > 0.0, "invalid playback rate");
            PlayerRuntimeCommand::SetPlaybackRate { rate }
        }
        "seekBy" => {
            let delta = args["deltaMs"]
                .as_i64()
                .ok_or_else(|| anyhow::anyhow!("missing seek delta"))?;
            let position = milliseconds(runtime.progress().position()).saturating_add_signed(delta);
            PlayerRuntimeCommand::SeekTo {
                position: Duration::from_millis(position),
            }
        }
        "seekToRatio" => {
            let ratio = args["ratio"]
                .as_f64()
                .ok_or_else(|| anyhow::anyhow!("missing seek ratio"))?;
            ensure!((0.0..=1.0).contains(&ratio), "seek ratio outside 0..1");
            let duration = runtime
                .progress()
                .duration()
                .ok_or_else(|| anyhow::anyhow!("duration unavailable"))?;
            PlayerRuntimeCommand::SeekTo {
                position: duration.mul_f64(ratio),
            }
        }
        "setVideoTrackSelection" | "setAudioTrackSelection" | "setSubtitleTrackSelection" => {
            let value = &args["selection"];
            let selection = match value["mode"].as_str() {
                Some("auto") => MediaTrackSelection::auto(),
                Some("disabled") => MediaTrackSelection::disabled(),
                Some("track") => MediaTrackSelection::track(
                    value["trackId"]
                        .as_str()
                        .ok_or_else(|| anyhow::anyhow!("missing track ID"))?,
                ),
                _ => bail!("invalid track selection"),
            };
            match name {
                "setAudioTrackSelection" => {
                    PlayerRuntimeCommand::SetAudioTrackSelection { selection }
                }
                "setVideoTrackSelection" => {
                    PlayerRuntimeCommand::SetVideoTrackSelection { selection }
                }
                _ => PlayerRuntimeCommand::SetSubtitleTrackSelection { selection },
            }
        }
        _ => bail!("unsupported desktop command: {name}"),
    };
    runtime.dispatch(command)?;
    Ok(())
}
