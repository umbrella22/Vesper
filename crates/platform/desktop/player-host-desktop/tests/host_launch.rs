use anyhow::{Context, Result};
use player_host_desktop::{
    MpvPlaybackSource, MpvSourceOptions, normalize_desktop_host_source_uri,
    render_config_from_media_info,
};
use player_render_wgpu::RenderSurfaceConfig;
use player_runtime::{MediaSourceKind, MediaSourceProtocol, PlayerMediaInfo, PlayerVideoInfo};
use std::{collections::BTreeMap, sync::atomic::AtomicBool};

#[test]
fn local_dash_only_forwards_public_media_headers_and_unambiguous_tracks() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("tracks.mpd");
    let mpd = r#"<MPD mediaPresentationDuration="PT4S"><Period>
        <AdaptationSet mimeType="video/mp4" codecs="avc1">
          <SegmentBase indexRange="32-63"><Initialization range="0-31"/></SegmentBase>
          <Representation id="video/1"><BaseURL>https://cdn.invalid/one.mp4</BaseURL></Representation>
          <Representation id="video/2"><BaseURL>https://cdn.invalid/two.mp4</BaseURL></Representation>
        </AdaptationSet></Period></MPD>"#;
    std::fs::write(&path, mpd)?;
    let prepare = |headers| {
        MpvPlaybackSource::prepare(
            path.to_str().unwrap(),
            MpvSourceOptions {
                local_dash: true,
                headers,
                ..Default::default()
            },
            &AtomicBool::new(false),
        )
    };
    let public = BTreeMap::from([
        ("Origin".into(), "https://video.invalid".into()),
        ("Referer".into(), "https://video.invalid/".into()),
        ("User-Agent".into(), "test-player".into()),
        ("Accept-Language".into(), "en".into()),
        ("Accept".into(), "*/*".into()),
    ]);
    assert!(prepare(public.clone())?.has_dash_catalog());
    for (name, value) in [
        ("Cookie", "private-value"),
        ("Authorization", "private-value"),
        ("X-Session", "private-value"),
        ("Referer", "https://video.invalid/?private-value"),
        ("Referer", "https://video.invalid/private-value/.."),
        ("Origin", "https://private-value@video.invalid"),
    ] {
        let mut headers = public.clone();
        headers.insert(name.into(), value.into());
        let message = prepare(headers)
            .err()
            .context("private header accepted")?
            .to_string();
        assert!(message.contains("public"));
        assert!(!message.contains("private-value"));
    }
    std::fs::write(&path, mpd.replace("video/2", "video/1"))?;
    assert!(
        prepare(public.clone())
            .err()
            .context("duplicate IDs accepted")?
            .to_string()
            .contains("unique")
    );
    std::fs::write(&path, mpd.replace("https://cdn.invalid/", "file:///"))?;
    assert!(
        prepare(public)
            .err()
            .context("file representation accepted")?
            .to_string()
            .contains("HTTP")
    );
    Ok(())
}

#[test]
fn invalid_playback_headers_report_the_field_error_without_the_credential() -> Result<()> {
    let cancel = AtomicBool::new(false);
    let uri = "https://media.invalid/video";
    let source = |headers| {
        MpvPlaybackSource::prepare(
            uri,
            MpvSourceOptions {
                headers,
                ..Default::default()
            },
            &cancel,
        )
    };
    let private = "private-header-value";
    for (fields, reason) in [
        (
            BTreeMap::from([("Authorization".into(), format!("{private}\r\nextra"))]),
            "invalid HTTP header value",
        ),
        (
            BTreeMap::from([
                ("X-Token".into(), private.into()),
                ("x-token".into(), private.into()),
            ]),
            "duplicate HTTP header name",
        ),
    ] {
        let error = source(fields)
            .err()
            .context("expected invalid playback headers")?;
        let message = format!("{error:#}");
        assert!(message.contains(reason));
        assert!(!message.contains(private));
    }
    Ok(())
}

#[test]
fn render_config_uses_video_dimensions_with_a_minimum_stage_and_an_audio_default() {
    let mut media = PlayerMediaInfo {
        source_uri: "file:///movie.mp4".into(),
        source_kind: MediaSourceKind::Local,
        source_protocol: MediaSourceProtocol::File,
        duration: None,
        bit_rate: None,
        audio_streams: 1,
        video_streams: 0,
        best_video: None,
        best_audio: None,
        track_catalog: Default::default(),
        track_selection: Default::default(),
    };
    assert_eq!(
        render_config_from_media_info(&media),
        RenderSurfaceConfig::default()
    );
    media.video_streams = 1;
    for ((width, height), expected) in [((3840, 2160), (3840, 2160)), ((320, 180), (640, 360))] {
        media.best_video = Some(PlayerVideoInfo {
            codec: "h264".into(),
            width,
            height,
            frame_rate: Some(24.0),
        });
        let config = render_config_from_media_info(&media);
        assert_eq!((config.width, config.height), expected);
    }
}

#[test]
fn recognized_uris_pass_through_and_local_paths_are_canonicalized() -> Result<()> {
    for uri in [
        "http://example.com/master.m3u8",
        "https://example.com/manifest.mpd",
        "file:///movie.mp4",
        "content://media/video/1",
    ] {
        assert_eq!(normalize_desktop_host_source_uri(uri)?, uri);
    }
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("movie.mp4");
    std::fs::write(&source, b"fixture")?;
    let relative = directory.path().join(".").join("movie.mp4");
    assert_eq!(
        normalize_desktop_host_source_uri(relative.to_str().context("fixture path")?)?,
        source.canonicalize()?.to_string_lossy()
    );
    Ok(())
}
