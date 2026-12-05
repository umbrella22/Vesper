use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

use anyhow::{Result, ensure};
use player_model::{
    MediaTrack, MediaTrackCatalog, MediaTrackKind, MediaTrackSelection, MediaTrackSelectionMode,
    MediaTrackSelectionSnapshot,
};
use player_runtime::{PlayerError, PlayerErrorCode, PlayerResult};

use super::MpvClient;

pub(super) fn attach_external(client: &MpvClient) -> Result<Option<String>> {
    if let Some(dash) = client.dash()
        && !dash.is_audio_only()
        && let Some(audio) = dash.default_track(MediaTrackKind::Audio)
    {
        audio.attach(client)?;
    }
    if client.subtitles().is_empty() {
        return Ok(None);
    }
    // Preserve the embedded selection made at load. A forced-only sidecar is
    // selectable by ID but never becomes the automatic choice.
    let mut preferred = "no".to_owned();
    for i in 0..track_count(client)? {
        let get = |key| client.property_string(&format!("track-list/{i}/{key}"));
        if get("type")?.as_deref() == Some("sub")
            && get("selected")?.as_deref() == Some("yes")
            && let Some(id) = get("id")?
        {
            preferred = id;
            break;
        }
    }
    for sub in client.subtitles().iter().filter(|s| s.data.is_some()) {
        // All sidecars are already in memory. sub-add completes before the next catalog read.
        if client
            .command_args(&["sub-add".into(), sub.stream_uri.clone(), "auto".into()])
            .is_ok()
            && sub.is_default
            && !sub.is_forced
            && let Some(native) = native_id(client, "sub", &sub.id)?
        {
            preferred = native;
        }
    }
    client.set_property("sid", &preferred)?;
    Ok(Some(preferred))
}

fn track_count(client: &MpvClient) -> Result<usize> {
    Ok(client
        .property_string("track-list/count")?
        .and_then(|n| n.parse().ok())
        .unwrap_or(0))
}

// Caller-declared IDs are opaque. Even an ID such as "sub/1" can name a sidecar.
fn identity<'a>(
    client: &'a MpvClient,
    index: usize,
    kind: &str,
    native: &str,
) -> Result<(String, Option<&'a super::source::Subtitle>)> {
    let subtitles = client.subtitles();
    if let Some(dash) = client.dash()
        && matches!(kind, "video" | "audio")
        && let Some(track) = dash.native_track(
            kind,
            client
                .property_string(&format!("track-list/{index}/external-filename"))?
                .as_deref(),
        )
    {
        return Ok((track.info.id.clone(), None));
    }
    if !subtitles.is_empty()
        && kind == "sub"
        && let Some(uri) =
            client.property_string(&format!("track-list/{index}/external-filename"))?
        && let Some(sidecar) = subtitles.iter().find(|s| s.stream_uri == uri)
    {
        return Ok((sidecar.id.clone(), Some(sidecar)));
    }
    let mut id = format!("{kind}/{native}");
    while client
        .registration
        .as_ref()
        .is_some_and(|r| r.resources.subtitle_ids.contains(&id))
    {
        id.insert_str(0, "mpv/");
    }
    Ok((id, None))
}

fn native_id(client: &MpvClient, kind: &str, id: &str) -> Result<Option<String>> {
    for i in 0..track_count(client)? {
        let get = |key| client.property_string(&format!("track-list/{i}/{key}"));
        if get("type")?.as_deref() == Some(kind)
            && let Some(native) = get("id")?
            && identity(client, i, kind, &native)?.0 == id
        {
            return Ok(Some(native));
        }
    }
    Ok(None)
}

pub(super) fn read(
    client: &MpvClient,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<(MediaTrackCatalog, MediaTrackSelectionSnapshot)> {
    let count = track_count(client)?;
    let mut tracks: Vec<_> = client
        .dash()
        .into_iter()
        .flat_map(|d| d.tracks.iter().map(|t| t.info.clone()))
        .collect();
    let mut selected = MediaTrackSelectionSnapshot {
        audio: MediaTrackSelection::disabled(),
        video: MediaTrackSelection::disabled(),
        ..Default::default()
    };
    for i in 0..count {
        ensure!(!cancelled.load(Ordering::Acquire), "libmpv open cancelled");
        ensure!(Instant::now() < deadline, "timed out reading libmpv tracks");
        let get = |key: &str| client.property_string(&format!("track-list/{i}/{key}"));
        let Some(kind_name) = get("type")? else {
            continue;
        };
        let (kind, selection) = match kind_name.as_str() {
            "audio" => (MediaTrackKind::Audio, &mut selected.audio),
            "sub" => (MediaTrackKind::Subtitle, &mut selected.subtitle),
            "video" => (MediaTrackKind::Video, &mut selected.video),
            _ => continue,
        };
        let Some(native_id) = get("id")?.and_then(|id| id.parse::<i64>().ok()) else {
            continue;
        };
        let (id, sidecar) = identity(client, i, &kind_name, &native_id.to_string())?;
        let dash_media = client.dash().is_some() && kind != MediaTrackKind::Subtitle;
        if dash_media && !tracks.iter().any(|t| t.kind == kind && t.id == id) {
            continue;
        }
        if get("selected")?.as_deref() == Some("yes") {
            *selection = MediaTrackSelection::track(id.clone());
        }
        if dash_media {
            continue;
        }
        let (label, language, is_default, is_forced) = match sidecar {
            Some(sub) => (
                Some(sub.label.clone()),
                sub.language.clone(),
                sub.is_default,
                sub.is_forced,
            ),
            None => (
                get("title")?,
                get("lang")?,
                get("default")?.as_deref() == Some("yes"),
                get("forced")?.as_deref() == Some("yes"),
            ),
        };
        tracks.push(MediaTrack {
            id,
            kind,
            label,
            language,
            is_default,
            is_forced,
            codec: get("codec")?,
            bit_rate: get("demux-bitrate")?.and_then(|n| n.parse().ok()),
            width: get("demux-w")?.and_then(|n| n.parse().ok()),
            height: get("demux-h")?.and_then(|n| n.parse().ok()),
            frame_rate: get("demux-fps")?.and_then(|n| n.parse().ok()),
            channels: get("demux-channel-count")?.and_then(|n| n.parse().ok()),
            sample_rate: get("demux-samplerate")?.and_then(|n| n.parse().ok()),
            support: Default::default(),
        });
    }
    Ok((
        MediaTrackCatalog {
            tracks,
            catalog_revision: 1,
            playback_path: Some(super::playback::ADAPTER_ID.into()),
            ..Default::default()
        },
        selected,
    ))
}

pub(super) fn set(
    client: &MpvClient,
    catalog: &MediaTrackCatalog,
    kind: MediaTrackKind,
    selection: &MediaTrackSelection,
    automatic: Option<&str>,
) -> PlayerResult<()> {
    let (kind_name, property) = match kind {
        MediaTrackKind::Audio => ("audio", "aid"),
        MediaTrackKind::Subtitle => ("sub", "sid"),
        MediaTrackKind::Video => ("video", "vid"),
    };
    let resolve =
        |id: &str| native_id(client, kind_name, id).map_err(super::playback::backend_error);
    if let Some(dash) = client.dash()
        && kind != MediaTrackKind::Subtitle
    {
        let selected = match selection.mode {
            MediaTrackSelectionMode::Track => dash
                .tracks
                .iter()
                .find(|t| t.info.kind == kind && Some(&t.info.id) == selection.track_id.as_ref()),
            MediaTrackSelectionMode::Auto => match dash.default_track(kind) {
                Some(track) => Some(track),
                None => return Ok(()),
            },
            MediaTrackSelectionMode::Disabled => None,
        };
        if let Some(track) = selected {
            if let Some(native) = resolve(&track.info.id)? {
                return client
                    .set_property(property, &native)
                    .map_err(super::playback::backend_error);
            }
            return track.attach(client).map_err(super::playback::backend_error);
        }
    }
    let value = match (selection.mode, selection.track_id.as_deref()) {
        (MediaTrackSelectionMode::Auto, None) => automatic.unwrap_or("auto").into(),
        (MediaTrackSelectionMode::Disabled, None) => "no".into(),
        (MediaTrackSelectionMode::Track, Some(id))
            if catalog.tracks.iter().any(|t| t.kind == kind && t.id == id) =>
        {
            resolve(id)?.ok_or_else(|| {
                PlayerError::new(
                    PlayerErrorCode::InvalidArgument,
                    "invalid desktop track identifier",
                )
            })?
        }
        _ => {
            return Err(PlayerError::new(
                PlayerErrorCode::InvalidArgument,
                "track selection does not match this session's catalog",
            ));
        }
    };
    client
        .set_property(property, &value)
        .map_err(super::playback::backend_error)
}
