use std::collections::VecDeque;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use player_model::{DecodedVideoFrame, MediaSource, MediaTrackKind};
use player_render_wgpu::{HdrPrimaries, HdrTransfer};
use player_runtime::{
    FirstFrameReady, PlaybackProgress, PlayerAudioInfo, PlayerAudioOutputInfo, PlayerError,
    PlayerErrorCode, PlayerMediaInfo, PlayerResult, PlayerRuntime, PlayerRuntimeAdapter,
    PlayerRuntimeAdapterBackendFamily, PlayerRuntimeAdapterBootstrap,
    PlayerRuntimeAdapterCapabilities, PlayerRuntimeBootstrap, PlayerRuntimeCommand,
    PlayerRuntimeCommandResult, PlayerRuntimeEvent, PlayerRuntimeStartup, PlayerVideoDecodeInfo,
    PlayerVideoDecodeMode, PlayerVideoInfo, PresentationState, push_runtime_event_bounded,
};

use super::video_output::{MpvWindowVideo, OutputSize, RenderTarget, VideoSession};
use super::{MpvClient, MpvEndFileReason, MpvLibrary, MpvRuntimeEventKind};

pub(super) const ADAPTER_ID: &str = "desktop-libmpv";
pub(super) const OPEN_TIMEOUT: Duration = Duration::from_secs(15);
const OPEN_POLL: Duration = Duration::from_millis(15);
const MAX_EVENTS_PER_TICK: usize = 64;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(80);

/// Opens the desktop window route, including high-precision frames and coalesced ready notifications.
pub fn open_mpv_window_runtime(
    source: &str,
    cancelled: &AtomicBool,
    wakeup: impl Fn() + Send + Sync + 'static,
) -> Result<(PlayerRuntimeBootstrap, MpvWindowVideo)> {
    open_mpv_window_source(&super::MpvPlaybackSource::plain(source), cancelled, wakeup)
}

pub fn open_mpv_window_source(
    source: &super::MpvPlaybackSource,
    cancelled: &AtomicBool,
    wakeup: impl Fn() + Send + Sync + 'static,
) -> Result<(PlayerRuntimeBootstrap, MpvWindowVideo)> {
    ensure!(!cancelled.load(Ordering::Acquire), "libmpv open cancelled");
    let library = MpvLibrary::load_default()
        .context("loading libmpv (set VESPER_LIBMPV_PATH to its shared library)")?;
    let mut session = VideoSession::new(library, wakeup)?;
    if let Some(resources) = &source.resources {
        // mpv treats custom streams as direct inputs. These callbacks represent
        // explicitly declared media and subtitle resources.
        session.client.set_property("access-references", "no")?;
        session.client.registration = Some(super::stream::Registration::register(
            &session.client,
            resources.clone(),
        )?);
    }
    let audio_only = session
        .client
        .dash()
        .is_some_and(|dash| dash.is_audio_only());
    if audio_only {
        // An audio representation may contain cover art. The MPD declares audio playback only.
        session.client.set_property("vid", "no")?;
    }
    session.client.load_file(&source.uri)?;
    let deadline = Instant::now() + OPEN_TIMEOUT;
    let mut loaded = false;
    let mut automatic_subtitle = None;
    let mut restarted = false;
    let first_frame = loop {
        ensure!(!cancelled.load(Ordering::Acquire), "libmpv open cancelled");
        ensure!(
            Instant::now() < deadline,
            "timed out waiting for libmpv playback to become ready"
        );
        match session.client.poll_event(OPEN_POLL)? {
            MpvRuntimeEventKind::FileLoaded => {
                loaded = true;
                automatic_subtitle = super::tracks::attach_external(&session.client)?;
                if audio_only {
                    ensure!(
                        property::<i64>(&session.client, "aid")?.is_some_and(|id| id > 0),
                        "libmpv found no selected audio track"
                    );
                } else {
                    ensure!(
                        property::<i64>(&session.client, "vid")?.is_some_and(|id| id > 0),
                        "libmpv found no selected video track"
                    );
                    configure_frame_target(&session)?;
                }
            }
            MpvRuntimeEventKind::VideoReconfig if !audio_only => configure_frame_target(&session)?,
            MpvRuntimeEventKind::PlaybackRestart => restarted = true,
            MpvRuntimeEventKind::EndFile {
                reason: MpvEndFileReason::Redirect,
                ..
            } => {
                loaded = false;
                restarted = false;
            }
            MpvRuntimeEventKind::EndFile { reason, error } => bail!(
                "libmpv ended during startup ({reason:?}): {}",
                session.client.library.error_message(error)
            ),
            MpvRuntimeEventKind::Shutdown => bail!("libmpv shut down during startup"),
            MpvRuntimeEventKind::QueueOverflow => bail!("libmpv startup event queue overflowed"),
            MpvRuntimeEventKind::Unknown { event_id, error } => {
                tracing::debug!(event_id, error, "libmpv startup event")
            }
            _ => {}
        }
        if loaded && restarted {
            if audio_only {
                if audio_info(&session.client)?.is_some() {
                    break None;
                }
            } else if let Some(frame) = session.first_frame_size()? {
                break Some(frame);
            }
        }
    };
    let client = &session.client;
    client.observe_tracks()?;
    let media = media_info(client, &source.uri, cancelled, deadline)?;
    let seekable = client.property_string("seekable")?.as_deref() == Some("yes");
    let audio_output = audio_output(client)?;
    let video_decode = if first_frame.is_some() {
        decode_info(client)?
    } else {
        None
    };
    let using_hardware = video_decode.as_ref().is_some_and(|d| d.hardware_available);
    tracing::info!(adapter = ADAPTER_ID, ?first_frame,
        vo = ?client.property_string("current-vo")?, ao = ?client.property_string("current-ao")?,
        "libmpv video and audio outputs");
    let startup = PlayerRuntimeStartup {
        ffmpeg_initialized: false,
        audio_output,
        decoded_audio: None,
        video_decode,
        plugin_diagnostics: Vec::new(),
    };
    let window = session.window();
    let mut adapter = MpvVideoAdapter {
        using_hardware,
        session,
        media,
        automatic_subtitle,
        seekable,
        state: PresentationState::Ready,
        position: Duration::ZERO,
        rate: 1.0,
        buffering: false,
        pending_seek: false,
        stopped: false,
        reloading: false,
        last_progress: Instant::now(),
        events: VecDeque::new(),
        dropped: 0,
    };
    adapter.emit(PlayerRuntimeEvent::Initialized(startup.clone()));
    adapter.emit(PlayerRuntimeEvent::MetadataReady(adapter.media.clone()));
    if let Some((width, height)) = first_frame {
        adapter.emit(PlayerRuntimeEvent::FirstFrameReady(FirstFrameReady {
            presentation_time: Duration::ZERO,
            width,
            height,
        }));
    }
    Ok((
        PlayerRuntime::from_adapter_bootstrap(
            ADAPTER_ID,
            PlayerRuntimeAdapterBootstrap {
                runtime: Box::new(adapter),
                initial_frame: None,
                startup,
            },
        ),
        window,
    ))
}

fn property<T: FromStr>(client: &MpvClient, name: &str) -> Result<Option<T>> {
    Ok(client
        .property_string(name)?
        .and_then(|value| value.parse().ok()))
}

fn time_property(client: &MpvClient, name: &str) -> Result<Option<Duration>> {
    Ok(property::<f64>(client, name)?.and_then(|value| Duration::try_from_secs_f64(value).ok()))
}

fn configure_frame_target(session: &VideoSession) -> Result<()> {
    let width = property(&session.client, "dwidth")?;
    let height = property(&session.client, "dheight")?;
    if let Some(size) = width
        .zip(height)
        .and_then(|(w, h)| OutputSize::for_display(w, h))
    {
        let gamma = session.client.property_string("video-out-params/gamma")?;
        let transfer = match gamma.as_deref() {
            Some("pq") => Some(HdrTransfer::Pq),
            Some("hlg") => Some(HdrTransfer::Hlg),
            _ => None,
        };
        let color = if let Some(transfer) = transfer {
            let primaries = session
                .client
                .property_string("video-out-params/primaries")?;
            let primaries = match primaries.as_deref() {
                Some("bt.2020") => HdrPrimaries::Bt2020,
                Some("bt.709") => HdrPrimaries::Bt709,
                Some("display-p3") => HdrPrimaries::DisplayP3,
                other => bail!("unsupported libmpv HDR primaries {other:?}"),
            };
            Some((transfer, primaries))
        } else {
            None
        };
        session.set_target(RenderTarget { size, color });
    }
    Ok(())
}

fn decode_info(client: &MpvClient) -> Result<Option<PlayerVideoDecodeInfo>> {
    Ok(client
        .property_string("hwdec-current")?
        .filter(|s| !s.is_empty())
        .map(|backend| {
            let active = backend != "no";
            PlayerVideoDecodeInfo {
                selected_mode: if active {
                    PlayerVideoDecodeMode::Hardware
                } else {
                    PlayerVideoDecodeMode::Software
                },
                hardware_available: active,
                hardware_backend: active.then_some(backend),
                fallback_reason: (!active)
                    .then(|| "libmpv auto-copy selected software for this stream".into()),
            }
        }))
}

fn media_info(
    client: &MpvClient,
    uri: &str,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<PlayerMediaInfo> {
    let source = MediaSource::new(uri);
    let (track_catalog, track_selection) = super::tracks::read(client, cancelled, deadline)?;
    let count = |kind| {
        track_catalog
            .tracks
            .iter()
            .filter(|track| track.kind == kind)
            .count()
    };
    let best_audio = audio_info(client)?;
    let best_video = video_info(client)?;
    Ok(PlayerMediaInfo {
        source_uri: uri.into(),
        source_kind: source.kind(),
        source_protocol: source.protocol(),
        duration: time_property(client, "duration")?,
        bit_rate: None,
        audio_streams: count(MediaTrackKind::Audio),
        video_streams: count(MediaTrackKind::Video),
        best_audio,
        best_video,
        track_catalog,
        track_selection,
    })
}

fn audio_info(client: &MpvClient) -> Result<Option<PlayerAudioInfo>> {
    Ok(
        match (
            property(client, "audio-params/samplerate")?,
            property(client, "audio-params/channel-count")?,
        ) {
            (Some(sample_rate), Some(channels)) => Some(PlayerAudioInfo {
                codec: client
                    .property_string("audio-codec-name")?
                    .unwrap_or_default(),
                sample_rate,
                channels,
            }),
            _ => None,
        },
    )
}

fn video_info(client: &MpvClient) -> Result<Option<PlayerVideoInfo>> {
    Ok(
        match (property(client, "width")?, property(client, "height")?) {
            (Some(width), Some(height)) => Some(PlayerVideoInfo {
                codec: client.property_string("video-format")?.unwrap_or_default(),
                width,
                height,
                frame_rate: property(client, "container-fps")?,
            }),
            _ => None,
        },
    )
}

fn audio_output(client: &MpvClient) -> Result<Option<PlayerAudioOutputInfo>> {
    let Some(driver) = client.property_string("current-ao")? else {
        return Ok(None);
    };
    if driver == "null" {
        return Ok(None);
    }
    Ok(Some(PlayerAudioOutputInfo {
        device_name: client.property_string("audio-device-name")?,
        channels: property(client, "audio-out-params/channel-count")?,
        sample_rate: property(client, "audio-out-params/samplerate")?,
        sample_format: client.property_string("audio-out-params/format")?,
    }))
}

struct MpvVideoAdapter {
    using_hardware: bool,
    session: VideoSession,
    media: PlayerMediaInfo,
    automatic_subtitle: Option<String>,
    seekable: bool,
    state: PresentationState,
    position: Duration,
    rate: f32,
    buffering: bool,
    pending_seek: bool,
    stopped: bool,
    reloading: bool,
    last_progress: Instant,
    events: VecDeque<PlayerRuntimeEvent>,
    dropped: u64,
}

pub(super) fn backend_error(error: impl std::fmt::Display) -> PlayerError {
    PlayerError::new(PlayerErrorCode::BackendFailure, error.to_string())
}

impl MpvVideoAdapter {
    fn refresh_tracks(&mut self) -> Result<()> {
        let (mut catalog, selection) = super::tracks::read(
            &self.session.client,
            &AtomicBool::new(false),
            Instant::now() + OPEN_TIMEOUT,
        )?;
        let changed = catalog.tracks != self.media.track_catalog.tracks;
        if changed || selection != self.media.track_selection {
            catalog.catalog_revision = self
                .media
                .track_catalog
                .catalog_revision
                .saturating_add(u64::from(changed));
            self.media.audio_streams = catalog
                .tracks
                .iter()
                .filter(|t| t.kind == MediaTrackKind::Audio)
                .count();
            self.media.video_streams = catalog
                .tracks
                .iter()
                .filter(|t| t.kind == MediaTrackKind::Video)
                .count();
            self.media.track_catalog = catalog;
            self.media.track_selection = selection;
            self.emit(PlayerRuntimeEvent::MetadataReady(self.media.clone()));
        }
        Ok(())
    }
    fn emit(&mut self, event: PlayerRuntimeEvent) {
        push_runtime_event_bounded(&mut self.events, &mut self.dropped, event);
    }

    fn set_state(&mut self, state: PresentationState) {
        if self.state != state {
            self.state = state;
            self.emit(PlayerRuntimeEvent::PlaybackStateChanged(state));
        }
    }

    fn finish(&mut self) {
        if self.state != PresentationState::Finished {
            self.set_state(PresentationState::Finished);
            self.emit(PlayerRuntimeEvent::Ended);
        }
    }

    fn refresh_progress(&mut self) -> Result<()> {
        self.last_progress = Instant::now();
        if self.stopped || self.reloading {
            return Ok(());
        }
        let client = &self.session.client;
        if let Some(position) = time_property(client, "time-pos")? {
            self.position = position;
        }
        let eof = client.property_string("eof-reached")?.as_deref() == Some("yes");
        let buffering = client.property_string("paused-for-cache")?.as_deref() == Some("yes");
        if self.buffering != buffering {
            self.buffering = buffering;
            self.emit(PlayerRuntimeEvent::BufferingChanged { buffering });
        }
        if eof && !self.pending_seek {
            self.finish();
        }
        Ok(())
    }

    fn poll(&mut self) -> Result<()> {
        for _ in 0..MAX_EVENTS_PER_TICK {
            match self.session.client.poll_event(Duration::ZERO)? {
                MpvRuntimeEventKind::None => break,
                MpvRuntimeEventKind::FileLoaded if self.reloading => {
                    self.automatic_subtitle = super::tracks::attach_external(&self.session.client)?;
                    self.refresh_tracks()?;
                }
                MpvRuntimeEventKind::PlaybackRestart if self.reloading => {
                    self.reloading = false;
                    let paused =
                        self.session.client.property_string("pause")?.as_deref() == Some("yes");
                    self.set_state(if paused {
                        PresentationState::Paused
                    } else {
                        PresentationState::Playing
                    });
                }
                MpvRuntimeEventKind::TracksChanged if !self.stopped => self.refresh_tracks()?,
                MpvRuntimeEventKind::AudioReconfig if !self.stopped => {
                    self.media.best_audio = audio_info(&self.session.client)?;
                    self.emit(PlayerRuntimeEvent::MetadataReady(self.media.clone()));
                }
                MpvRuntimeEventKind::VideoReconfig if self.media.video_streams > 0 => {
                    configure_frame_target(&self.session)?;
                    if let Some(video) = video_info(&self.session.client)? {
                        self.media.best_video = Some(video);
                        self.emit(PlayerRuntimeEvent::MetadataReady(self.media.clone()));
                    }
                    let decode = decode_info(&self.session.client)?;
                    self.using_hardware = decode.as_ref().is_some_and(|d| d.hardware_available);
                    tracing::debug!(?decode, "libmpv video reconfigured");
                }
                MpvRuntimeEventKind::PlaybackRestart if self.pending_seek => {
                    self.pending_seek = false;
                    self.refresh_progress()?;
                    self.emit(PlayerRuntimeEvent::SeekCompleted {
                        position: self.position,
                    });
                }
                MpvRuntimeEventKind::EndFile {
                    reason: MpvEndFileReason::Eof,
                    ..
                } if !self.stopped && !self.reloading => self.finish(),
                MpvRuntimeEventKind::EndFile {
                    reason: MpvEndFileReason::Error,
                    error,
                } => {
                    bail!(
                        "libmpv playback failed: {}",
                        self.session.client.library.error_message(error)
                    );
                }
                MpvRuntimeEventKind::Shutdown => bail!("libmpv shut down during playback"),
                MpvRuntimeEventKind::QueueOverflow => {
                    bail!("libmpv playback event queue overflowed")
                }
                MpvRuntimeEventKind::Unknown { event_id, error } => {
                    tracing::debug!(event_id, error, "libmpv playback event")
                }
                MpvRuntimeEventKind::EndFile {
                    reason: MpvEndFileReason::Unknown(reason),
                    error,
                } => tracing::warn!(reason, error, "unknown libmpv end-file reason"),
                _ => {}
            }
        }
        if self.last_progress.elapsed() >= PROGRESS_INTERVAL {
            self.refresh_progress()?;
        }
        Ok(())
    }
}

impl PlayerRuntimeAdapter for MpvVideoAdapter {
    fn source_uri(&self) -> &str {
        &self.media.source_uri
    }
    fn media_info(&self) -> &PlayerMediaInfo {
        &self.media
    }
    fn presentation_state(&self) -> PresentationState {
        self.state
    }
    fn is_buffering(&self) -> bool {
        self.buffering
    }
    fn playback_rate(&self) -> f32 {
        self.rate
    }
    fn set_volume(&mut self, percent: u8) -> PlayerResult<()> {
        self.session
            .client
            .set_property("volume", &percent.to_string())
            .map_err(backend_error)
    }
    fn set_muted(&mut self, muted: bool) -> PlayerResult<()> {
        self.session
            .client
            .set_property("mute", if muted { "yes" } else { "no" })
            .map_err(backend_error)
    }
    fn progress(&self) -> PlaybackProgress {
        PlaybackProgress::new(self.position, self.media.duration)
    }
    fn drain_events(&mut self) -> Vec<PlayerRuntimeEvent> {
        self.events.drain(..).collect()
    }
    fn take_dropped_event_count(&mut self) -> u64 {
        std::mem::take(&mut self.dropped)
    }
    fn capabilities(&self) -> PlayerRuntimeAdapterCapabilities {
        PlayerRuntimeAdapterCapabilities {
            adapter_id: ADAPTER_ID,
            backend_family: PlayerRuntimeAdapterBackendFamily::Unknown,
            supports_audio_output: true,
            supports_frame_output: false,
            supports_external_video_surface: false,
            supports_seek: self.seekable && !self.stopped && !self.reloading,
            supports_stop: true,
            supports_playback_rate: true,
            playback_rate_min: None,
            playback_rate_max: None,
            natural_playback_rate_max: None,
            supports_hardware_decode: self.using_hardware,
            supports_streaming: true,
            supports_hdr: self.session.extended_output(),
        }
    }
    fn dispatch(
        &mut self,
        command: PlayerRuntimeCommand,
    ) -> PlayerResult<PlayerRuntimeCommandResult> {
        let command = match command {
            PlayerRuntimeCommand::TogglePause if self.state == PresentationState::Playing => {
                PlayerRuntimeCommand::Pause
            }
            PlayerRuntimeCommand::TogglePause => PlayerRuntimeCommand::Play,
            other => other,
        };
        match command {
            PlayerRuntimeCommand::Play => {
                if self.stopped {
                    self.session
                        .client
                        .load_file(&self.media.source_uri)
                        .map_err(backend_error)?;
                    self.stopped = false;
                    self.reloading = true;
                } else if self.state == PresentationState::Finished {
                    self.session
                        .client
                        .seek_seconds(0.0)
                        .map_err(backend_error)?;
                    self.pending_seek = true;
                }
                self.session.client.play().map_err(backend_error)?;
                if !self.reloading {
                    self.set_state(PresentationState::Playing);
                }
            }
            PlayerRuntimeCommand::Pause => {
                self.session.client.pause(true).map_err(backend_error)?;
                self.set_state(PresentationState::Paused);
            }
            PlayerRuntimeCommand::SeekTo { position }
                if self.seekable && !self.stopped && !self.reloading =>
            {
                let target = self
                    .media
                    .duration
                    .map_or(position, |end| end.min(position));
                self.session
                    .client
                    .seek_seconds(target.as_secs_f64())
                    .map_err(backend_error)?;
                self.pending_seek = true;
                if self.state == PresentationState::Finished {
                    self.set_state(PresentationState::Paused);
                }
            }
            PlayerRuntimeCommand::SetPlaybackRate { rate } => {
                self.session
                    .client
                    .set_speed(f64::from(rate))
                    .map_err(backend_error)?;
                self.rate = rate;
                self.emit(PlayerRuntimeEvent::PlaybackRateChanged { rate });
            }
            PlayerRuntimeCommand::Stop => {
                self.session.client.stop().map_err(backend_error)?;
                self.stopped = true;
                self.reloading = false;
                self.pending_seek = false;
                self.position = Duration::ZERO;
                self.set_state(PresentationState::Ready);
            }
            PlayerRuntimeCommand::SetVideoTrackSelection { ref selection }
            | PlayerRuntimeCommand::SetAudioTrackSelection { ref selection }
                if !self.stopped && !self.reloading =>
            {
                let kind = if matches!(command, PlayerRuntimeCommand::SetVideoTrackSelection { .. })
                {
                    MediaTrackKind::Video
                } else {
                    MediaTrackKind::Audio
                };
                super::tracks::set(
                    &self.session.client,
                    &self.media.track_catalog,
                    kind,
                    selection,
                    None,
                )?;
                self.refresh_tracks().map_err(backend_error)?;
            }
            PlayerRuntimeCommand::SetSubtitleTrackSelection { selection }
                if !self.stopped && !self.reloading =>
            {
                super::tracks::set(
                    &self.session.client,
                    &self.media.track_catalog,
                    MediaTrackKind::Subtitle,
                    &selection,
                    self.automatic_subtitle.as_deref(),
                )?;
                self.refresh_tracks().map_err(backend_error)?;
            }
            _ => {
                return Err(PlayerError::new(
                    PlayerErrorCode::Unsupported,
                    "command unavailable for this libmpv video session",
                ));
            }
        }
        Ok(PlayerRuntimeCommandResult {
            applied: true,
            frame: None,
            snapshot: self.snapshot(),
        })
    }
    fn advance(&mut self) -> PlayerResult<Option<DecodedVideoFrame>> {
        self.poll().map_err(backend_error)?;
        Ok(None)
    }
    fn next_deadline(&self) -> Option<Instant> {
        // Window frames wake the host directly. This timer only services control and progress events.
        Some(Instant::now() + PROGRESS_INTERVAL)
    }
}
