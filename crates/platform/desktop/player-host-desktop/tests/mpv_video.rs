use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use player_host_desktop::{MpvWindowVideo, open_mpv_window_runtime};
use player_render_wgpu::VideoFrameTexture;
use player_runtime::{PlayerRuntime, PlayerRuntimeCommand, PresentationState};

#[test]
fn cancelled_open_does_not_load_a_library_or_touch_the_source() {
    let result = open_mpv_window_runtime("unused", &AtomicBool::new(true), || {});
    assert!(
        result
            .err()
            .is_some_and(|e| e.to_string().contains("cancelled"))
    );
}

fn fixture(path: &Path, first: &str, second: &str) -> Result<()> {
    let output = Command::new("ffmpeg").args(["-nostdin", "-v", "error", "-f", "lavfi", "-i",
        &format!("color={first}:s=64x48:r=20:d=1[a];color={second}:s=64x48:r=20:d=2[b];[a][b]concat=n=2:v=1:a=0"),
        "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=3", "-af", "volume=0.02",
        "-c:v", "mpeg4", "-g", "5", "-c:a", "aac", "-shortest"]).arg(path).output()?;
    ensure!(
        output.status.success(),
        "fixture generation failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

fn pixel(frame: &VideoFrameTexture) -> &[u8] {
    let VideoFrameTexture::Rgba(frame) = frame else {
        panic!("expected RGBA video");
    };
    let center = ((frame.height / 2 * frame.width + frame.width / 2) * 4) as usize;
    &frame.bytes[center..center + 4]
}

fn pump_until(
    runtime: &mut PlayerRuntime,
    video: &MpvWindowVideo,
    done: impl Fn(&PlayerRuntime, Option<&VideoFrameTexture>) -> bool,
) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        assert!(runtime.advance()?.is_none());
        let frame = video.take_frame()?;
        if done(runtime, frame.as_ref()) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(8));
    }
    anyhow::bail!(
        "playback condition timed out at {:?}",
        runtime.snapshot().progress.position()
    )
}

#[test]
#[ignore = "requires a local libmpv, ffmpeg on PATH and a working audio output"]
fn real_pixels_audio_controls_eof_and_source_replacement() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let first = directory.path().join("red then blue.mp4");
    let second = directory.path().join("green then red.mp4");
    fixture(&first, "red", "blue")?;
    fixture(&second, "lime", "red")?;
    let cancelled = AtomicBool::new(false);
    let (boot, video) =
        open_mpv_window_runtime(first.to_str().context("fixture path")?, &cancelled, || {})?;
    assert!(boot.initial_frame.is_none());
    let frame = video.take_frame()?.context("first video frame")?;
    let rgba = pixel(&frame);
    assert!(
        rgba[0] > 200 && rgba[2] < 50 && rgba[3] == 255,
        "expected red, got {rgba:?}"
    );
    assert!(
        boot.startup
            .audio_output
            .is_some_and(|output| output.sample_rate.is_some_and(|hz| hz > 0))
    );
    let mut runtime = boot.runtime;
    runtime.dispatch(PlayerRuntimeCommand::Play)?;
    pump_until(&mut runtime, &video, |r, _| {
        r.snapshot().progress.position() > Duration::from_millis(100)
    })?;
    runtime.dispatch(PlayerRuntimeCommand::Pause)?;
    runtime.advance()?;
    thread::sleep(Duration::from_millis(120));
    runtime.advance()?;
    let paused = runtime.snapshot().progress.position();
    thread::sleep(Duration::from_millis(160));
    runtime.advance()?;
    assert_eq!(runtime.snapshot().progress.position(), paused);
    runtime.dispatch(PlayerRuntimeCommand::SeekTo {
        position: Duration::from_secs(2),
    })?;
    pump_until(&mut runtime, &video, |r, f| {
        r.snapshot().progress.position() >= Duration::from_millis(1950)
            && f.is_some_and(|f| pixel(f)[2] > 200 && pixel(f)[0] < 50)
    })?;
    runtime.dispatch(PlayerRuntimeCommand::SetPlaybackRate { rate: 1.5 })?;
    runtime.dispatch(PlayerRuntimeCommand::Play)?;
    pump_until(&mut runtime, &video, |r, _| {
        r.snapshot().state == PresentationState::Finished
    })?;
    runtime.dispatch(PlayerRuntimeCommand::Play)?;
    pump_until(&mut runtime, &video, |r, f| {
        r.snapshot().state == PresentationState::Playing && f.is_some_and(|f| pixel(f)[0] > 200)
    })?;
    runtime.dispatch(PlayerRuntimeCommand::Stop)?;
    assert_eq!(runtime.snapshot().progress.position(), Duration::ZERO);
    runtime.dispatch(PlayerRuntimeCommand::Play)?;
    pump_until(&mut runtime, &video, |r, f| {
        r.snapshot().progress.position() > Duration::ZERO && f.is_some_and(|f| pixel(f)[0] > 200)
    })?;
    drop(runtime);
    drop(video);

    let invalid = directory.path().join("broken.mp4");
    std::fs::write(&invalid, b"not a media container")?;
    let failure =
        open_mpv_window_runtime(invalid.to_str().context("fixture path")?, &cancelled, || {})
            .err()
            .context("corrupt file was accepted")?;
    assert!(
        failure
            .to_string()
            .contains("libmpv ended during startup (Error)"),
        "{failure:#}"
    );
    let (_boot, replacement) =
        open_mpv_window_runtime(second.to_str().context("fixture path")?, &cancelled, || {})?;
    let frame = replacement
        .take_frame()?
        .context("replacement video frame")?;
    let rgba = pixel(&frame);
    assert!(
        rgba[1] > 200 && rgba[0] < 50 && rgba[2] < 50,
        "expected green, got {rgba:?}"
    );
    Ok(())
}

fn generate_video(path: &Path, args: &[&str]) -> Result<()> {
    let output = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-f", "lavfi", "-i"])
        .args(args)
        .arg(path)
        .output()?;
    ensure!(
        output.status.success(),
        "ffmpeg: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

#[test]
#[ignore = "requires local libmpv, ffmpeg and audio output"]
fn selects_real_audio_and_renders_the_selected_subtitle() -> Result<()> {
    use player_runtime::{MediaTrackKind, MediaTrackSelection, PlayerErrorCode};

    let dir = tempfile::tempdir()?;
    let srt = dir.path().join("caption.srt");
    std::fs::write(&srt, "1\n00:00:00,100 --> 00:00:09,000\nVesper subtitle\n")?;
    let path = dir.path().join("tracks.mkv");
    let output = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=black:s=384x216:r=24:d=10",
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=48000:cl=stereo",
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=44100:cl=mono",
            "-i",
        ])
        .arg(&srt)
        .args([
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-map",
            "2:a",
            "-map",
            "3:s",
            "-t",
            "10",
            "-c:v",
            "mpeg4",
            "-c:a",
            "aac",
            "-c:s",
            "srt",
            "-metadata:s:a:0",
            "language=eng",
            "-metadata:s:a:1",
            "language=zho",
            "-metadata:s:a:1",
            "title=Mandarin",
            "-metadata:s:s:0",
            "language=eng",
        ])
        .arg(&path)
        .output()?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (boot, video) =
        open_mpv_window_runtime(path.to_str().unwrap(), &AtomicBool::new(false), || {})?;
    let mut runtime = boot.runtime;
    let media = runtime.media_info();
    assert_eq!(media.audio_streams, 2);
    let tracks = &media.track_catalog.tracks;
    let chinese = tracks
        .iter()
        .find(|t| t.kind == MediaTrackKind::Audio && t.label.as_deref() == Some("Mandarin"))
        .context("Mandarin track")?;
    assert_eq!(chinese.language.as_deref(), Some("zho"));
    let audio = MediaTrackSelection::track(&chinese.id);
    let sub = MediaTrackSelection::track(
        &tracks
            .iter()
            .find(|t| t.kind == MediaTrackKind::Subtitle)
            .context("subtitle")?
            .id,
    );
    let error = runtime.set_audio_track_selection(sub.clone()).unwrap_err();
    assert_eq!(error.code(), PlayerErrorCode::InvalidArgument);
    runtime.set_audio_track_selection(audio.clone())?;
    runtime.set_volume(35)?;
    runtime.set_muted(true)?;
    runtime.set_muted(false)?;
    assert_eq!(
        runtime.set_volume(101).unwrap_err().code(),
        PlayerErrorCode::InvalidArgument
    );
    runtime.set_subtitle_track_selection(sub.clone())?;
    runtime.dispatch(PlayerRuntimeCommand::Play)?;
    let lit = |f: &VideoFrameTexture| match f {
        VideoFrameTexture::Rgba(f) => f
            .bytes
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0] > 150 && p[1] > 150 && p[2] > 150)
            .count(),
        _ => 0,
    };
    pump_until(&mut runtime, &video, |r, f| {
        r.media_info().track_selection.audio == audio
            && r.media_info()
                .best_audio
                .as_ref()
                .is_some_and(|a| a.channels == 1 && a.sample_rate == 44100)
            && r.media_info().track_selection.subtitle == sub
            && f.is_some_and(|f| lit(f) > 10)
    })?;
    runtime.set_subtitle_track_selection(MediaTrackSelection::disabled())?;
    pump_until(&mut runtime, &video, |r, f| {
        r.media_info().track_selection.subtitle == MediaTrackSelection::disabled()
            && f.is_some_and(|f| lit(f) == 0)
    })?;
    Ok(())
}

#[test]
#[ignore = "requires local libmpv and FFmpeg with the FFV1 encoder"]
fn lossless_hdr_ramp_retains_ten_bits_for_pq_and_hlg_and_reports_software_fallback() -> Result<()> {
    use player_render_wgpu::{HdrPrimaries, HdrTransfer};
    use player_runtime::PlayerVideoDecodeMode;
    let dir = tempfile::tempdir()?;
    for (trc, expected) in [
        ("smpte2084", HdrTransfer::Pq),
        ("arib-std-b67", HdrTransfer::Hlg),
    ] {
        let path = dir.path().join(format!("{trc}.mkv"));
        let input = format!(
            "nullsrc=s=1024x64:r=10:d=1,format=yuv420p10le,geq=lum=64+876*X/W:cb=512:cr=512,setparams=color_primaries=bt2020:color_trc={trc}:colorspace=bt2020nc:range=limited"
        );
        generate_video(&path, &[&input, "-c:v", "ffv1"])?;
        let (boot, window) = open_mpv_window_runtime(
            path.to_str().context("fixture path")?,
            &AtomicBool::new(false),
            || {},
        )?;
        let decode = boot.startup.video_decode.context("hwdec-current")?;
        assert_eq!(decode.selected_mode, PlayerVideoDecodeMode::Software);
        assert!(decode.fallback_reason.is_some());
        assert!(!boot.runtime.capabilities().supports_hdr);
        let Some(VideoFrameTexture::Hdr(f)) = window.take_frame()? else {
            anyhow::bail!("missing HDR frame")
        };
        assert_eq!((f.transfer, f.primaries), (expected, HdrPrimaries::Bt2020));
        let row = &f.bytes[32 * 1024 * 8..33 * 1024 * 8];
        let values: Vec<_> = row
            .as_chunks::<8>()
            .0
            .iter()
            .map(|bytes| u32::from(u16::from_ne_bytes([bytes[0], bytes[1]]) >> 6))
            .collect();
        assert!(
            values
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>()
                .len()
                > 700
        );
        for x in [64, 256, 512, 896] {
            // geq writes integer limited-range luma; normalize the actual fixture code.
            let luma_above_black = (876 * x / 1024) as u32;
            let expected = (1023 * luma_above_black + 438) / 876;
            assert!(
                values[x].abs_diff(expected) < 5,
                "{trc} x={x}, got {}",
                values[x]
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires local libmpv and FFmpeg with libx264; measures real-time frame delivery"]
fn frame_notifications_deliver_120_fps_at_normal_speed() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("120fps.mp4");
    // The center pixel encodes the frame index modulo 120. A repeated callback cannot pass as a new frame.
    generate_video(
        &path,
        &[
            "nullsrc=s=128x72:r=120:d=4,geq=lum='32+1.5*mod(N,120)':cb=128:cr=128,scale=1280:720:flags=neighbor",
            "-pix_fmt",
            "yuv420p",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "12",
            "-bf",
            "0",
        ],
    )?;
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let (mut boot, video) = open_mpv_window_runtime(
        path.to_str().context("fixture path")?,
        &AtomicBool::new(false),
        move || {
            let _ = tx.try_send(());
        },
    )?;
    assert_eq!(
        boot.runtime
            .media_info()
            .best_video
            .as_ref()
            .and_then(|v| v.frame_rate),
        Some(120.0)
    );
    assert_eq!(boot.runtime.playback_rate(), 1.0);
    let _ = video.take_frame()?;
    boot.runtime.dispatch(PlayerRuntimeCommand::Play)?;
    let started = Instant::now();
    let mut last = None;
    let mut distinct = 0;
    let mut first = None;
    let mut last_at = started;
    while started.elapsed() < Duration::from_secs(3) {
        let _ = rx.recv_timeout(Duration::from_millis(40));
        boot.runtime.advance()?;
        if let Some(VideoFrameTexture::Rgba(f)) = video.take_frame()? {
            let index = f.bytes[((f.height / 2 * f.width + f.width / 2) * 4) as usize];
            if last != Some(index) {
                first.get_or_insert_with(Instant::now);
                last_at = Instant::now();
                last = Some(index);
                distinct += 1;
            }
        }
    }
    let elapsed = last_at
        .duration_since(first.context("no source frames")?)
        .as_secs_f64();
    let fps = f64::from(distinct - 1) / elapsed;
    eprintln!(
        "source=120 fps, distinct={distinct}, seconds={elapsed:.3}, delivered={fps:.2} fps, replaced={}, decoder={:?}",
        video.replaced_frames(),
        boot.startup.video_decode
    );
    assert!((115.0..=124.0).contains(&fps), "measured {fps:.2} fps");
    Ok(())
}
