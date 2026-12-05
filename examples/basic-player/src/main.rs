use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};
mod controls;
mod desktop_symbols;
#[cfg(test)]
#[allow(dead_code)]
mod desktop_transport;
mod desktop_ui;
mod display_cadence;
mod gpui_video;
mod gpui_window;
mod media_menu;
mod playback;
mod resume;
mod sidebar;
mod theme;
// The pre-migration raster model is the visual regression reference.
#[cfg(test)]
#[allow(dead_code)]
mod desktop_overlay_ui;
#[cfg(test)]
mod desktop_typography;
use desktop_ui::{
    CONTROL_RATES, ControlAction, DesktopDownloadTaskViewData, DesktopOverlayViewModel,
    DesktopPendingDownloadTaskViewData, DesktopPlaylistItemViewData, DesktopSidebarTab,
    playback_state_label,
};

use playback::{PreparedLaunch, SourceLaunch};
use player_desktop_download::{
    DesktopDownloadController, PendingDownloadTask, PreparedDownloadTask,
    download_primary_action_label, download_progress_summary, download_status_label,
    draft_download_label, make_asset_id, normalized_progress_ratio,
    prepare_download_task_with_cancellation,
};
use player_host_desktop::{canonical_desktop_host_local_path, normalize_desktop_host_source_uri};
use player_model::MediaSource;
use player_runtime::{
    DecodedAudioSummary, MediaTrackCatalog, MediaTrackSelectionSnapshot, PlaybackProgress,
    PlayerMediaInfo, PlayerResilienceMetrics, PlayerRuntime, PlayerRuntimeBootstrap,
    PlayerRuntimeCommand, PlayerRuntimeEvent, PlayerSnapshot, PlayerTimelineKind,
    PlayerTimelineSnapshot, PlayerVideoDecodeInfo, PlayerVideoDecodeMode, PresentationState,
};
use tracing::{error, info, warn};
use tracing_subscriber::EnvFilter;
const SEEK_STEP: Duration = Duration::from_secs(5);
const POST_LAUNCH_PLAY_PAINT_FALLBACK: Duration = Duration::from_millis(120);
const HLS_DEMO_CLI_FLAG: &str = "--hls-demo";
const DASH_DEMO_CLI_FLAG: &str = "--dash-demo";
const PLAYBACK_DEBUG_ENV: &str = "VESPER_PLAYBACK_DEBUG";
const PLAYBACK_DEBUG_TRACE_ENV: &str = "VESPER_PLAYBACK_DEBUG_TRACE";
const PLAYBACK_DEBUG_WINDOW_ENV: &str = "VESPER_PLAYBACK_DEBUG_WINDOW";
const BASIC_PLAYER_SMOKE_SCRIPT_ENV: &str = "VESPER_BASIC_PLAYER_SMOKE_SCRIPT";
const BASIC_PLAYER_SMOKE_EXIT_ENV: &str = "VESPER_BASIC_PLAYER_SMOKE_EXIT";
const DEFAULT_PLAYBACK_DEBUG_WINDOW: u64 = 120;
const DESKTOP_HLS_DEMO_URL: &str = "https://devstreaming-cdn.apple.com/videos/streaming/examples/img_bipbop_adv_example_ts/master.m3u8";
const DESKTOP_DASH_DEMO_URL: &str = "https://dash.akamaized.net/envivio/EnvivioDash3/manifest.mpd";
#[derive(Debug, Clone)]
struct DesktopPlaylistEntry {
    source_uri: String,
    label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SourceLaunchStatus {
    Loading,
    Failed,
}

#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
enum PlannerEvent {
    Prepared {
        asset_id: String,
        prepared: PreparedDownloadTask,
    },
    Failed {
        asset_id: String,
        error: String,
    },
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_target(false)
        .compact()
        .init();
    #[cfg(all(test, feature = "window-tests"))]
    {
        gpui_window::window_tests::run()
    }
    #[cfg(not(all(test, feature = "window-tests")))]
    {
        gpui_window::run(desktop_launch_arguments(std::env::args().skip(1))?)
    }
}

struct DesktopPlayerApp {
    source: Option<String>,
    runtime: Option<PlayerRuntime>,
    video: Option<gpui_video::Video>,
    launch: SourceLaunch,
    wake: flume::Sender<()>,
    playlist_entries: Vec<DesktopPlaylistEntry>,
    active_playlist_index: usize,
    resume_store: resume::ResumeStore,
    latest_bookmark: Option<PathBuf>,
    resume_from: Option<Duration>,
    resume_on_open: bool,
    sought_to_end: bool,
    volume: u8,
    muted: bool,
    sidebar_tab: DesktopSidebarTab,
    download_controller: DesktopDownloadController,
    pending_downloads: Vec<PendingDownloadTask>,
    download_planning_cancel: Arc<AtomicBool>,
    planner_tx: Sender<PlannerEvent>,
    planner_rx: Receiver<PlannerEvent>,
    launch_status: Option<SourceLaunchStatus>,
    host_message: Option<String>,
    download_message: Option<String>,
    play_after_paint: Option<Instant>,
    playback_debug: PlaybackDebugState,
    smoke_script: BasicPlayerSmokeScript,
}

#[derive(Debug)]
struct PlaybackDebugState {
    enabled: bool,
    trace_ticks: bool,
    presentation_sample: Option<(Instant, u64, u64)>,
    window_ticks: u64,
    tick_count: u64,
    window_start: Instant,
    last_tick_at: Option<Instant>,
    last_position: Option<Duration>,
    max_tick_gap_ms: u128,
    total_tick_gap_ms: u128,
    tick_gap_count: u64,
    max_position_delta_ms: u128,
    total_position_delta_ms: u128,
    position_delta_count: u64,
    repeated_position_ticks: u64,
    advanced_ticks: u64,
    max_advance_elapsed_ms: u128,
    total_advance_elapsed_ms: u128,
    buffering_ticks: u64,
}

impl PlaybackDebugState {
    fn from_env() -> Self {
        Self {
            enabled: env_flag(PLAYBACK_DEBUG_ENV),
            trace_ticks: env_flag(PLAYBACK_DEBUG_TRACE_ENV),
            presentation_sample: None,
            window_ticks: env_u64(PLAYBACK_DEBUG_WINDOW_ENV)
                .unwrap_or(DEFAULT_PLAYBACK_DEBUG_WINDOW)
                .max(1),
            tick_count: 0,
            window_start: Instant::now(),
            last_tick_at: None,
            last_position: None,
            max_tick_gap_ms: 0,
            total_tick_gap_ms: 0,
            tick_gap_count: 0,
            max_position_delta_ms: 0,
            total_position_delta_ms: 0,
            position_delta_count: 0,
            repeated_position_ticks: 0,
            advanced_ticks: 0,
            max_advance_elapsed_ms: 0,
            total_advance_elapsed_ms: 0,
            buffering_ticks: 0,
        }
    }

    fn observe_video_present(&mut self, sequence: u64, replaced: u64, millihertz: Option<u32>) {
        let now = Instant::now();
        let (start, first, initial_replaced) = *self
            .presentation_sample
            .get_or_insert((now, sequence, replaced));
        let elapsed = now.duration_since(start).as_secs_f64();
        if elapsed >= 2.0 && sequence != first {
            let count = sequence.saturating_sub(first);
            info!(
                display_millihertz = millihertz,
                submitted_frames = count,
                seconds = elapsed,
                submitted_fps = count as f64 / elapsed,
                replaced_before_upload = replaced.saturating_sub(initial_replaced),
                "desktop video presentation sample"
            );
            self.presentation_sample = Some((now, sequence, replaced));
        }
    }

    fn observe_tick(&mut self, sample: PlaybackDebugTickSample) {
        if !self.enabled {
            return;
        }
        self.tick_count = self.tick_count.saturating_add(1);
        let now = sample.observed_at;
        let tick_gap_ms = self
            .last_tick_at
            .map(|last_tick| now.saturating_duration_since(last_tick).as_millis());
        if let Some(gap) = tick_gap_ms {
            self.max_tick_gap_ms = self.max_tick_gap_ms.max(gap);
            self.total_tick_gap_ms = self.total_tick_gap_ms.saturating_add(gap);
            self.tick_gap_count = self.tick_gap_count.saturating_add(1);
        }
        self.last_tick_at = Some(now);

        let position_delta_ms = match (self.last_position, sample.position) {
            (Some(previous), Some(current)) => Some(current.abs_diff(previous).as_millis()),
            _ => None,
        };
        if let Some(delta) = position_delta_ms {
            if delta == 0 {
                self.repeated_position_ticks = self.repeated_position_ticks.saturating_add(1);
            } else {
                self.max_position_delta_ms = self.max_position_delta_ms.max(delta);
                self.total_position_delta_ms = self.total_position_delta_ms.saturating_add(delta);
                self.position_delta_count = self.position_delta_count.saturating_add(1);
            }
        }
        if sample.position.is_some() {
            self.last_position = sample.position;
        }
        if sample.frame_advanced {
            self.advanced_ticks = self.advanced_ticks.saturating_add(1);
        }
        self.max_advance_elapsed_ms = self.max_advance_elapsed_ms.max(sample.advance_elapsed_ms);
        self.total_advance_elapsed_ms = self
            .total_advance_elapsed_ms
            .saturating_add(sample.advance_elapsed_ms);
        if sample.buffering {
            self.buffering_ticks = self.buffering_ticks.saturating_add(1);
        }
        if self.trace_ticks {
            info!(
                tick = self.tick_count,
                state = ?sample.state,
                position_secs = sample.position.map(|position| position.as_secs_f64()),
                position_delta_ms,
                tick_gap_ms,
                frame_advanced = sample.frame_advanced,
                advance_elapsed_ms = sample.advance_elapsed_ms,
                next_deadline_ms = sample.next_deadline_ms,
                buffering = sample.buffering,
                "basic player playback debug tick"
            );
        }
        if self.tick_count.is_multiple_of(self.window_ticks) {
            self.log_summary();
            self.reset_window();
        }
    }

    fn log_summary(&self) {
        let avg_tick_gap_ms = if self.tick_gap_count == 0 {
            None
        } else {
            Some(self.total_tick_gap_ms / u128::from(self.tick_gap_count))
        };
        let avg_position_delta_ms = if self.position_delta_count == 0 {
            None
        } else {
            Some(self.total_position_delta_ms / u128::from(self.position_delta_count))
        };
        let avg_advance_elapsed_ms = if self.window_ticks == 0 {
            0
        } else {
            self.total_advance_elapsed_ms / u128::from(self.window_ticks)
        };
        info!(
            ticks = self.window_ticks,
            elapsed_ms = self.window_start.elapsed().as_millis(),
            avg_tick_gap_ms,
            max_tick_gap_ms = self.max_tick_gap_ms,
            avg_position_delta_ms,
            max_position_delta_ms = self.max_position_delta_ms,
            repeated_position_ticks = self.repeated_position_ticks,
            advanced_ticks = self.advanced_ticks,
            avg_advance_elapsed_ms,
            max_advance_elapsed_ms = self.max_advance_elapsed_ms,
            buffering_ticks = self.buffering_ticks,
            "basic player playback debug summary"
        );
    }

    fn reset_window(&mut self) {
        self.window_start = Instant::now();
        self.max_tick_gap_ms = 0;
        self.total_tick_gap_ms = 0;
        self.tick_gap_count = 0;
        self.max_position_delta_ms = 0;
        self.total_position_delta_ms = 0;
        self.position_delta_count = 0;
        self.repeated_position_ticks = 0;
        self.advanced_ticks = 0;
        self.max_advance_elapsed_ms = 0;
        self.total_advance_elapsed_ms = 0;
        self.buffering_ticks = 0;
    }
}

#[derive(Debug, Clone, Copy)]
struct PlaybackDebugTickSample {
    observed_at: Instant,
    state: PresentationState,
    position: Option<Duration>,
    frame_advanced: bool,
    advance_elapsed_ms: u128,
    next_deadline_ms: Option<u128>,
    buffering: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BasicPlayerSmokeScriptStep {
    WaitForPlayback,
    ShowOverlay,
    Pause,
    Resume,
    SeekMiddle,
    RateUp,
    Done,
}

#[derive(Debug)]
struct BasicPlayerSmokeScript {
    enabled: bool,
    exit_after_rate_change: bool,
    step: BasicPlayerSmokeScriptStep,
    next_action_at: Option<Instant>,
    started_at: Instant,
}

impl BasicPlayerSmokeScript {
    fn from_env() -> Self {
        Self {
            enabled: env_flag(BASIC_PLAYER_SMOKE_SCRIPT_ENV),
            exit_after_rate_change: env_flag(BASIC_PLAYER_SMOKE_EXIT_ENV),
            step: BasicPlayerSmokeScriptStep::WaitForPlayback,
            next_action_at: None,
            started_at: Instant::now(),
        }
    }

    fn reset(&mut self) {
        *self = Self::from_env();
    }

    fn next_deadline(&self) -> Option<Instant> {
        if self.enabled {
            if self.step == BasicPlayerSmokeScriptStep::Done {
                return self.next_action_at;
            }
            Some(
                self.next_action_at
                    .unwrap_or_else(|| Instant::now() + Duration::from_millis(100)),
            )
        } else {
            None
        }
    }

    fn exit_due(&self, now: Instant) -> bool {
        self.enabled
            && self.exit_after_rate_change
            && self.step == BasicPlayerSmokeScriptStep::Done
            && self.next_action_at.is_some_and(|deadline| now >= deadline)
    }
}

impl DesktopPlayerApp {
    fn new(
        source: Option<String>,
        wake: flume::Sender<()>,
        resume_store: resume::ResumeStore,
    ) -> Self {
        let playlist_entries = source
            .as_ref()
            .map(|initial_source| DesktopPlaylistEntry {
                source_uri: initial_source.clone(),
                label: source_display_label(initial_source),
            })
            .into_iter()
            .collect();
        let (planner_tx, planner_rx) = mpsc::channel();
        let latest_bookmark = if source.is_none() {
            resume_store.latest()
        } else {
            None
        };
        Self {
            source,
            runtime: None,
            video: None,
            launch: SourceLaunch::default(),
            wake,
            playlist_entries,
            active_playlist_index: 0,
            resume_store,
            latest_bookmark,
            resume_from: None,
            resume_on_open: false,
            sought_to_end: false,
            volume: 100,
            muted: false,
            sidebar_tab: DesktopSidebarTab::Playlist,
            download_controller: DesktopDownloadController::new(),
            pending_downloads: Vec::new(),
            download_planning_cancel: Arc::new(AtomicBool::new(false)),
            planner_tx,
            planner_rx,
            launch_status: None,
            host_message: None,
            download_message: None,
            play_after_paint: None,
            playback_debug: PlaybackDebugState::from_env(),
            smoke_script: BasicPlayerSmokeScript::from_env(),
        }
    }

    fn overlay_view_model(
        &self,
        snapshot: &player_runtime::PlayerSnapshot,
    ) -> DesktopOverlayViewModel {
        let playlist_items = self.playlist_item_view_data();
        let pending_downloads = self
            .pending_downloads
            .iter()
            .map(|task| DesktopPendingDownloadTaskViewData {
                asset_id: task.asset_id.clone(),
                label: task.label.clone(),
                source_uri: task.source_uri.clone(),
            })
            .collect::<Vec<_>>();
        let download_tasks = self
            .download_controller
            .tasks()
            .into_iter()
            .filter(|task| task.status != player_runtime::DownloadTaskStatus::Removed)
            .map(|task| {
                let export_state = self.download_controller.export_state(task.task_id);
                let completed_path = self
                    .download_controller
                    .exported_path(task.task_id)
                    .map(|path| path.display().to_string())
                    .or_else(|| {
                        task.asset_index
                            .completed_path
                            .as_ref()
                            .map(|path| path.display().to_string())
                    });
                DesktopDownloadTaskViewData {
                    task_id: task.task_id.get(),
                    label: self
                        .download_controller
                        .label_for_asset(task.asset_id.as_str())
                        .map(str::to_owned)
                        .unwrap_or_else(|| source_display_label(task.source.source.uri())),
                    status: download_status_label(task.status).to_owned(),
                    progress_summary: download_progress_summary(&task),
                    progress_ratio: normalized_progress_ratio(&task.progress),
                    completed_path,
                    error_message: task
                        .error_summary
                        .as_ref()
                        .map(|error| error.message.clone()),
                    primary_action_label: download_primary_action_label(task.status)
                        .map(str::to_owned),
                    export_action_label: (task.status
                        == player_runtime::DownloadTaskStatus::Completed
                        && task.source.content_format
                            != player_runtime::DownloadContentFormat::SingleFile)
                        .then_some("EXPORT MP4".to_owned()),
                    is_export_enabled: task.status == player_runtime::DownloadTaskStatus::Completed
                        && !export_state.in_progress
                        && task.source.content_format
                            != player_runtime::DownloadContentFormat::SingleFile,
                    is_remove_enabled: task.status != player_runtime::DownloadTaskStatus::Removed,
                    is_exporting: export_state.in_progress,
                    export_progress: export_state
                        .ratio
                        .or_else(|| normalized_progress_ratio(&task.progress)),
                }
            })
            .collect::<Vec<_>>();
        let source_label = self
            .playlist_entries
            .get(self.active_playlist_index)
            .map(|entry| entry.label.clone())
            .unwrap_or_else(|| self.current_source_label());
        DesktopOverlayViewModel {
            source_label,
            playback_state_label: playback_state_label(snapshot.state).to_owned(),
            subtitle: active_source_subtitle(snapshot),
            controls_opacity: 1.,
            cursor_position: None,
            sidebar_tab: self.sidebar_tab,
            playlist_items,
            pending_downloads,
            download_tasks,
            host_message: self.host_message.clone(),
            download_message: self.download_message.clone(),
            export_plugin_installed: self.download_controller.export_plugin_installed(),
        }
    }

    fn host_snapshot(&self) -> PlayerSnapshot {
        let source_uri = self.source.clone().unwrap_or_default();
        let source = MediaSource::new(source_uri.clone());
        PlayerSnapshot {
            source_uri: source_uri.clone(),
            state: PresentationState::Ready,
            has_video_surface: true,
            is_interrupted: false,
            is_buffering: self.launch_status == Some(SourceLaunchStatus::Loading),
            playback_rate: 1.0,
            progress: PlaybackProgress::new(Duration::ZERO, None),
            timeline: PlayerTimelineSnapshot {
                kind: PlayerTimelineKind::Vod,
                is_seekable: false,
                seekable_range: None,
                live_edge: None,
                position: Duration::ZERO,
                duration: None,
            },
            media_info: PlayerMediaInfo {
                source_uri,
                source_kind: source.kind(),
                source_protocol: source.protocol(),
                duration: None,
                bit_rate: None,
                audio_streams: 0,
                video_streams: 0,
                best_video: None,
                best_audio: None,
                track_catalog: MediaTrackCatalog::default(),
                track_selection: MediaTrackSelectionSnapshot::default(),
            },
            resilience_metrics: PlayerResilienceMetrics::default(),
        }
    }

    fn current_source_label(&self) -> String {
        self.playlist_entries
            .get(self.active_playlist_index)
            .map(|entry| entry.label.clone())
            .or_else(|| {
                self.source
                    .as_ref()
                    .map(|source| source_display_label(source))
            })
            .unwrap_or_else(|| "Drop a video to start".to_owned())
    }

    fn active_playlist_status_label(&self) -> &'static str {
        if self.launch_status == Some(SourceLaunchStatus::Loading) {
            return "LOADING";
        }
        if self.launch_status == Some(SourceLaunchStatus::Failed) {
            return "FAILED";
        }
        "CURRENT"
    }

    fn playlist_item_view_data(&self) -> Vec<DesktopPlaylistItemViewData> {
        self.playlist_entries
            .iter()
            .enumerate()
            .map(|(index, entry)| DesktopPlaylistItemViewData {
                label: entry.label.clone(),
                status: if index == self.active_playlist_index {
                    self.active_playlist_status_label().to_owned()
                } else {
                    "READY".to_owned()
                },
                is_active: index == self.active_playlist_index,
            })
            .collect()
    }

    fn reset_playback(&mut self) {
        self.sought_to_end = false;
        self.resume_from = None;
        self.resume_on_open = false;
        self.video = None;
        self.runtime = None;
        self.play_after_paint = None;
        self.playback_debug = PlaybackDebugState::from_env();
        self.smoke_script.reset();
    }
    fn append_playlist_source(&mut self, source_uri: &str, label: Option<String>) -> usize {
        if let Some(index) = self
            .playlist_entries
            .iter()
            .position(|entry| entry.source_uri == source_uri)
        {
            if let Some(label) = label {
                self.playlist_entries[index].label = label;
            }
            return index;
        }

        self.playlist_entries.push(DesktopPlaylistEntry {
            source_uri: source_uri.to_owned(),
            label: label.unwrap_or_else(|| source_display_label(source_uri)),
        });
        self.playlist_entries.len() - 1
    }

    fn request_source_launch(&mut self, source: String, label: Option<String>) -> Result<()> {
        self.remember_progress();
        let label = label.unwrap_or_else(|| source_display_label(&source));
        self.source = Some(source.clone());
        self.active_playlist_index = self.append_playlist_source(&source, Some(label.clone()));
        self.reset_playback();
        self.launch_status = Some(SourceLaunchStatus::Loading);
        self.host_message = Some(format!("LOADING {label}"));
        if let Err(error) = self.launch.open(source, self.wake.clone()) {
            self.fail_launch(error);
        }
        Ok(())
    }

    fn fail_launch(&mut self, error: anyhow::Error) {
        warn!(%error, source = ?self.source, "failed to open desktop media");
        self.reset_playback();
        self.launch_status = Some(SourceLaunchStatus::Failed);
        self.host_message = Some(format!(
            "Failed to open {}: {error}",
            self.current_source_label()
        ));
    }

    fn activate(&mut self, prepared: PreparedLaunch, window: &wgpui::Window) -> Result<()> {
        let PreparedLaunch {
            bootstrap:
                PlayerRuntimeBootstrap {
                    mut runtime,
                    startup,
                    ..
                },
            video,
            elapsed,
        } = prepared;
        if video.generation != self.launch.generation() {
            return Ok(());
        }
        let first = video
            .output
            .take_frame()?
            .context("missing initial libmpv window frame")?;
        let generation = video.generation;
        self.video = Some(gpui_video::Video::start(
            window,
            video,
            first,
            self.wake.clone(),
        )?);
        info!(source_generation = generation, adapter_id = runtime.adapter_id(), source = ?self.source, runtime_open_ms = elapsed.as_millis(),
            decoded_audio = startup.decoded_audio.as_ref().map(audio_summary), video_decode = startup.video_decode.as_ref().map(video_decode_summary), "initialized desktop player");
        runtime.set_volume(self.volume)?;
        runtime.set_muted(self.muted)?;
        let timeline = runtime.snapshot().timeline;
        self.resume_from = resume::ResumeStore::local_path(runtime.source_uri())
            .filter(|_| timeline.is_seekable && timeline.kind == PlayerTimelineKind::Vod)
            .and_then(|p| self.resume_store.position(&p))
            .filter(|pos| !pos.is_zero() && timeline.duration.is_some_and(|end| *pos < end));
        if std::mem::take(&mut self.resume_on_open)
            && let Some(position) = self.resume_from.take()
        {
            runtime.dispatch(PlayerRuntimeCommand::SeekTo { position })?;
        }
        self.runtime = Some(runtime);
        self.launch_status = None;
        self.host_message = None;
        self.play_after_paint = self
            .resume_from
            .is_none()
            .then(|| Instant::now() + POST_LAUNCH_PLAY_PAINT_FALLBACK);
        Ok(())
    }

    fn remember_progress(&mut self) {
        let Some(runtime) = &self.runtime else { return };
        let Some(path) = resume::ResumeStore::local_path(runtime.source_uri()) else {
            return;
        };
        let snap = runtime.snapshot();
        if self.resume_from.is_some()
            || !snap.timeline.is_seekable
            || snap.timeline.kind != PlayerTimelineKind::Vod
        {
            return;
        }
        let position = snap.progress.position();
        if matches!(
            snap.state,
            PresentationState::Playing | PresentationState::Paused
        ) && !position.is_zero()
            && snap.media_info.duration.is_some_and(|end| position < end)
            && let Err(error) = self.resume_store.save(&path, position)
        {
            warn!(%error, "could not update desktop resume position");
        }
    }

    fn choose_resume(&mut self, resume: bool) -> Result<()> {
        let Some(position) = self.resume_from else {
            return Ok(());
        };
        self.seek_to(if resume { position } else { Duration::ZERO })?;
        if !resume
            && let Some(path) = self
                .source
                .as_deref()
                .and_then(resume::ResumeStore::local_path)
            && let Err(error) = self.resume_store.clear(&path)
        {
            warn!(%error, "could not remove desktop resume position");
        }
        self.dispatch_command(PlayerRuntimeCommand::Play)?;
        self.resume_from = None;
        Ok(())
    }

    fn queue_download_planner(&mut self, source_uri: String, label: String) {
        const MAX_PENDING_DOWNLOAD_PLANS: usize = 4;
        if self.pending_downloads.len() >= MAX_PENDING_DOWNLOAD_PLANS {
            self.download_message = Some("Too many downloads are being prepared".to_owned());
            return;
        }
        let asset_prefix = match MediaSource::new(source_uri.clone()).protocol() {
            player_model::MediaSourceProtocol::Hls => "hls",
            player_model::MediaSourceProtocol::Dash => "dash",
            // Live streaming protocols (RTMP/RTSP/FLV) are not downloadable via
            // the segment-based planner; fall back to the generic file bucket
            // so the desktop download UI reports an unsupported shape instead
            // of crashing.
            _ => "file",
        };
        let asset_id = make_asset_id(asset_prefix);
        let draft_label = draft_download_label(&label, &source_uri);
        self.pending_downloads.push(PendingDownloadTask {
            asset_id: asset_id.clone(),
            label: draft_label,
            source_uri: source_uri.clone(),
        });
        self.sidebar_tab = DesktopSidebarTab::Downloads;
        self.download_message = Some(format!("Preparing {source_uri}"));

        let wake = self.wake.clone();
        let planner_tx = self.planner_tx.clone();
        let cancel = self.download_planning_cancel.clone();
        thread::spawn(move || {
            let source = MediaSource::new(source_uri);
            let event = match prepare_download_task_with_cancellation(
                &asset_id, &source, &label, &cancel,
            ) {
                Ok(prepared) => PlannerEvent::Prepared { asset_id, prepared },
                Err(error) => PlannerEvent::Failed {
                    asset_id,
                    error: error.to_string(),
                },
            };
            let _ = planner_tx.send(event);
            let _ = wake.try_send(());
        });
    }

    fn drain_planner_events(&mut self) -> Result<bool> {
        let mut changed = false;
        loop {
            match self.planner_rx.try_recv() {
                Ok(PlannerEvent::Prepared { asset_id, prepared }) => {
                    self.pending_downloads
                        .retain(|task| task.asset_id != asset_id);
                    let resolved_label = prepared.resolved_label.clone();
                    self.download_controller.create_prepared_task(
                        asset_id,
                        resolved_label.clone(),
                        prepared,
                    )?;
                    self.download_message = Some(format!("Queued {resolved_label}"));
                    changed = true;
                }
                Ok(PlannerEvent::Failed { asset_id, error }) => {
                    self.pending_downloads
                        .retain(|task| task.asset_id != asset_id);
                    self.download_message = Some(error);
                    changed = true;
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
        Ok(changed)
    }

    fn drain_download_updates(&mut self) -> Result<bool> {
        let updates = self.download_controller.poll();
        if let Some(message) = updates.messages.last() {
            self.download_message = Some(message.clone());
        }
        Ok(updates.changed)
    }

    fn runtime(&self) -> Result<&PlayerRuntime> {
        self.runtime
            .as_ref()
            .context("player runtime is not initialized")
    }

    fn runtime_mut(&mut self) -> Result<&mut PlayerRuntime> {
        self.runtime
            .as_mut()
            .context("player runtime is not initialized")
    }

    fn observe_playback_debug_tick(
        &mut self,
        frame_advanced: bool,
        advance_elapsed_ms: u128,
        next_deadline: Option<Instant>,
    ) {
        if !self.playback_debug.enabled {
            return;
        }
        let Some(runtime) = self.runtime.as_ref() else {
            return;
        };
        let snapshot = runtime.snapshot();
        self.playback_debug.observe_tick(PlaybackDebugTickSample {
            observed_at: Instant::now(),
            state: snapshot.state,
            position: Some(snapshot.progress.position()),
            frame_advanced,
            advance_elapsed_ms,
            next_deadline_ms: next_deadline.map(|deadline| {
                deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis()
            }),
            buffering: snapshot.is_buffering,
        });
    }

    fn window_title(&self) -> String {
        let Some(source) = self.source.as_ref() else {
            return "Vesper — Screening Room".to_owned();
        };
        let source_name = Path::new(source)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Media");
        if self.runtime.is_none() {
            return match self.launch_status {
                Some(SourceLaunchStatus::Failed) => format!("Failed: {source_name} — Vesper"),
                _ => format!("Opening {source_name} — Vesper"),
            };
        }
        format!("{source_name} — Vesper")
    }

    fn dispatch_command(&mut self, command: PlayerRuntimeCommand) -> Result<()> {
        self.runtime_mut()?.dispatch(command)?;
        Ok(())
    }
    fn seek_by(&mut self, delta: Duration, forward: bool) -> Result<()> {
        let current_position = self.runtime()?.snapshot().progress.position();
        let position = if forward {
            current_position.saturating_add(delta)
        } else {
            current_position.saturating_sub(delta)
        };

        self.seek_to(position)
    }

    fn seek_to(&mut self, position: Duration) -> Result<()> {
        let timeline = self.runtime()?.snapshot().timeline;
        if !timeline.is_seekable {
            return Ok(());
        }
        self.dispatch_command(PlayerRuntimeCommand::SeekTo { position })?;
        self.sought_to_end = timeline.duration.is_some_and(|end| position >= end);
        Ok(())
    }

    fn run_smoke_script_if_due(&mut self) -> Result<bool> {
        if !self.smoke_script.enabled {
            return Ok(false);
        }
        let Some(runtime) = self.runtime.as_ref() else {
            return Ok(false);
        };
        let snapshot = runtime.snapshot();
        if snapshot.state == PresentationState::Finished {
            if self.smoke_script.step != BasicPlayerSmokeScriptStep::Done {
                self.smoke_script.next_action_at = None;
            }
            self.smoke_script.step = BasicPlayerSmokeScriptStep::Done;
            return Ok(false);
        }
        if self.smoke_script.step == BasicPlayerSmokeScriptStep::WaitForPlayback {
            if snapshot.state == PresentationState::Playing
                && snapshot.progress.position() > Duration::from_millis(100)
            {
                info!(
                    position_secs = snapshot.progress.position().as_secs_f64(),
                    "basic-player smoke script observed playback"
                );
                self.smoke_script.step = BasicPlayerSmokeScriptStep::ShowOverlay;
                self.smoke_script.next_action_at =
                    Some(Instant::now() + Duration::from_millis(150));
                return Ok(true);
            }
            return Ok(false);
        }
        if let Some(next_action_at) = self.smoke_script.next_action_at
            && Instant::now() < next_action_at
        {
            return Ok(false);
        }

        match self.smoke_script.step {
            BasicPlayerSmokeScriptStep::ShowOverlay => {
                info!(
                    elapsed_ms = self.smoke_script.started_at.elapsed().as_millis(),
                    "basic-player smoke script showed overlay"
                );
                self.smoke_script.step = BasicPlayerSmokeScriptStep::Pause;
                self.smoke_script.next_action_at =
                    Some(Instant::now() + Duration::from_millis(150));
                Ok(true)
            }
            BasicPlayerSmokeScriptStep::Pause => {
                self.perform_control_action_logged("smoke_script", ControlAction::TogglePause)?;
                info!(
                    elapsed_ms = self.smoke_script.started_at.elapsed().as_millis(),
                    "basic-player smoke script paused playback"
                );
                self.smoke_script.step = BasicPlayerSmokeScriptStep::Resume;
                self.smoke_script.next_action_at =
                    Some(Instant::now() + Duration::from_millis(200));
                Ok(true)
            }
            BasicPlayerSmokeScriptStep::Resume => {
                self.perform_control_action_logged("smoke_script", ControlAction::TogglePause)?;
                info!(
                    elapsed_ms = self.smoke_script.started_at.elapsed().as_millis(),
                    "basic-player smoke script resumed playback"
                );
                self.smoke_script.step = BasicPlayerSmokeScriptStep::SeekMiddle;
                self.smoke_script.next_action_at =
                    Some(Instant::now() + Duration::from_millis(200));
                Ok(true)
            }
            BasicPlayerSmokeScriptStep::SeekMiddle => {
                self.perform_control_action_logged(
                    "smoke_script",
                    ControlAction::SeekToRatio(0.5),
                )?;
                info!(
                    elapsed_ms = self.smoke_script.started_at.elapsed().as_millis(),
                    "basic-player smoke script seeked to midpoint"
                );
                self.smoke_script.step = BasicPlayerSmokeScriptStep::RateUp;
                self.smoke_script.next_action_at =
                    Some(Instant::now() + Duration::from_millis(150));
                Ok(true)
            }
            BasicPlayerSmokeScriptStep::RateUp => {
                self.perform_control_action_logged("smoke_script", ControlAction::SetRate(1.5))?;
                info!(
                    elapsed_ms = self.smoke_script.started_at.elapsed().as_millis(),
                    "basic-player smoke script changed rate"
                );
                self.smoke_script.step = BasicPlayerSmokeScriptStep::Done;
                self.smoke_script.next_action_at = self
                    .smoke_script
                    .exit_after_rate_change
                    .then(|| Instant::now() + Duration::from_millis(500));
                Ok(true)
            }
            BasicPlayerSmokeScriptStep::WaitForPlayback | BasicPlayerSmokeScriptStep::Done => {
                Ok(false)
            }
        }
    }

    fn open_media_source_with_label(
        &mut self,
        source: String,
        label: Option<String>,
    ) -> Result<()> {
        self.request_source_launch(source, label)
    }

    fn open_files(&mut self, paths: &[PathBuf], append: bool) -> Result<()> {
        let mut batch = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut first_error = None;
        for path in paths {
            let entry = canonical_desktop_host_local_path(path).and_then(|source| {
                anyhow::ensure!(path.is_file(), "Expected a media file: {}", path.display());
                let label = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map_or_else(|| source_display_label(&source), str::to_owned);
                Ok(DesktopPlaylistEntry {
                    source_uri: source,
                    label,
                })
            });
            match entry {
                Ok(entry) if seen.insert(entry.source_uri.clone()) => batch.push(entry),
                Ok(_) => {}
                Err(error) => {
                    first_error.get_or_insert(error);
                }
            }
        }
        let play = !append || self.source.is_none();
        let first = batch.first().cloned();
        if play && batch.len() > 1 {
            self.playlist_entries
                .retain(|e| !seen.contains(&e.source_uri));
            self.playlist_entries.extend(batch);
        } else {
            for entry in batch {
                self.append_playlist_source(&entry.source_uri, Some(entry.label));
            }
        }
        if play && let Some(entry) = first {
            self.request_source_launch(entry.source_uri, Some(entry.label))?;
        }
        first_error.map_or(Ok(()), Err)
    }

    fn set_playback_rate(&mut self, rate: f32) -> Result<()> {
        self.dispatch_command(PlayerRuntimeCommand::SetPlaybackRate { rate })
    }
    fn step_playback_rate(&mut self, step: i32) -> Result<()> {
        let current_rate = self.runtime()?.snapshot().playback_rate;
        let index = CONTROL_RATES
            .iter()
            .position(|(rate, _)| (*rate - current_rate).abs() < 0.05)
            .unwrap_or(1);
        let target = index
            .saturating_add_signed(step as isize)
            .clamp(0, CONTROL_RATES.len().saturating_sub(1));
        self.set_playback_rate(CONTROL_RATES[target].0)
    }

    fn is_control_action_available(&self, action: ControlAction) -> bool {
        if self.runtime.is_some() {
            return true;
        }

        match action {
            ControlAction::OpenLocalFile
            | ControlAction::OpenHlsDemo
            | ControlAction::OpenDashDemo
            | ControlAction::SelectSidebarTab(_)
            | ControlAction::FocusPlaylistItem(_)
            | ControlAction::CreateDownloadHlsDemo
            | ControlAction::CreateDownloadDashDemo
            | ControlAction::DownloadPrimaryAction(_)
            | ControlAction::DownloadExport(_)
            | ControlAction::DownloadRemove(_) => true,
            ControlAction::CreateDownloadCurrentSource => self.source.is_some(),
            _ => false,
        }
    }

    fn perform_control_action_logged(
        &mut self,
        origin: &'static str,
        action: ControlAction,
    ) -> Result<()> {
        log_control_action(origin, action);
        self.perform_control_action(action)
    }

    fn perform_control_action(&mut self, action: ControlAction) -> Result<()> {
        match action {
            ControlAction::SeekStart => self.seek_to(Duration::ZERO),
            ControlAction::SeekBack => self.seek_by(SEEK_STEP, false),
            ControlAction::TogglePause if self.resume_from.is_some() => self.choose_resume(true),
            ControlAction::TogglePause => self.dispatch_command(PlayerRuntimeCommand::TogglePause),
            ControlAction::Stop => {
                self.sought_to_end = false;
                self.remember_progress();
                self.resume_from = None;
                self.play_after_paint = None;
                self.dispatch_command(PlayerRuntimeCommand::Stop)
            }
            ControlAction::SeekForward => self.seek_by(SEEK_STEP, true),
            ControlAction::SeekEnd => {
                let target = self
                    .runtime()?
                    .snapshot()
                    .media_info
                    .duration
                    .unwrap_or(Duration::ZERO);
                self.seek_to(target)
            }
            ControlAction::SetRate(rate) => self.set_playback_rate(rate),
            ControlAction::SeekToRatio(ratio) => {
                let snapshot = self.runtime()?.snapshot();
                let Some(position) = snapshot.timeline.position_for_ratio(f64::from(ratio)) else {
                    return Ok(());
                };
                self.seek_to(position)
            }
            ControlAction::OpenLocalFile => Ok(()), // The GPUI window owns the platform file picker.
            ControlAction::OpenHlsDemo => self.open_media_source_with_label(
                DESKTOP_HLS_DEMO_URL.to_owned(),
                Some("HLS DEMO".to_owned()),
            ),
            ControlAction::OpenDashDemo => self.open_media_source_with_label(
                DESKTOP_DASH_DEMO_URL.to_owned(),
                Some("DASH DEMO".to_owned()),
            ),
            ControlAction::SelectSidebarTab(tab) => {
                self.sidebar_tab = tab;
                Ok(())
            }
            ControlAction::FocusPlaylistItem(index) => {
                let Some(entry) = self.playlist_entries.get(index).cloned() else {
                    return Ok(());
                };
                self.open_media_source_with_label(entry.source_uri, Some(entry.label))
            }
            ControlAction::CreateDownloadHlsDemo => {
                self.queue_download_planner(DESKTOP_HLS_DEMO_URL.to_owned(), "HLS DEMO".to_owned());
                Ok(())
            }
            ControlAction::CreateDownloadDashDemo => {
                self.queue_download_planner(
                    DESKTOP_DASH_DEMO_URL.to_owned(),
                    "DASH DEMO".to_owned(),
                );
                Ok(())
            }
            ControlAction::CreateDownloadCurrentSource => {
                let Some(source) = self.source.clone() else {
                    self.download_message = Some("No current source to download".to_owned());
                    self.sidebar_tab = DesktopSidebarTab::Downloads;
                    return Ok(());
                };
                self.queue_download_planner(source, self.current_source_label());
                Ok(())
            }
            ControlAction::DownloadPrimaryAction(task_id) => {
                self.download_controller
                    .trigger_primary_action(player_runtime::DownloadTaskId::from_raw(task_id))?;
                self.sidebar_tab = DesktopSidebarTab::Downloads;
                Ok(())
            }
            ControlAction::DownloadExport(task_id) => {
                self.download_controller
                    .request_export(player_runtime::DownloadTaskId::from_raw(task_id))?;
                self.sidebar_tab = DesktopSidebarTab::Downloads;
                Ok(())
            }
            ControlAction::DownloadRemove(task_id) => {
                self.download_controller
                    .remove_task(player_runtime::DownloadTaskId::from_raw(task_id))?;
                Ok(())
            }
        }
    }
    fn handle_runtime_events(&mut self, was_playing: bool) -> Result<bool> {
        let Some(runtime) = self.runtime.as_mut() else {
            return Ok(false);
        };
        let events = runtime.drain_events();
        let metadata_changed = events
            .iter()
            .any(|event| matches!(event, PlayerRuntimeEvent::MetadataReady(_)));
        let finished = runtime.presentation_state() == PresentationState::Finished
            && events
                .iter()
                .any(|event| matches!(event, PlayerRuntimeEvent::Ended));
        for event in events {
            log_runtime_event(event);
        }
        if finished {
            let sought_to_end = std::mem::take(&mut self.sought_to_end);
            if let Some(path) = self
                .source
                .as_deref()
                .and_then(resume::ResumeStore::local_path)
                && let Err(error) = self.resume_store.clear(&path)
            {
                warn!(%error, "could not remove completed desktop resume position");
            }
            if was_playing
                && !sought_to_end
                && let Some(next) = self
                    .playlist_entries
                    .get(self.active_playlist_index + 1)
                    .cloned()
            {
                self.request_source_launch(next.source_uri, Some(next.label))?;
            }
        }
        Ok(metadata_changed || finished)
    }
}

fn env_flag(name: &str) -> bool {
    std::env::var(name)
        .ok()
        .map(|value| {
            matches!(
                value.to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}

fn env_u64(name: &str) -> Option<u64> {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
}

fn log_control_action(origin: &'static str, action: ControlAction) {
    match action {
        ControlAction::SetRate(rate) => {
            info!(origin, rate, "desktop UI control action");
        }
        ControlAction::SeekToRatio(ratio) => {
            info!(origin, ratio, "desktop UI control action");
        }
        _ => {
            info!(origin, action = ?action, "desktop UI control action");
        }
    }
}

impl Drop for DesktopPlayerApp {
    fn drop(&mut self) {
        self.remember_progress();
        self.download_planning_cancel.store(true, Ordering::Release);
        self.video = None;
    }
}
fn desktop_launch_arguments(args: impl Iterator<Item = String>) -> Result<Option<String>> {
    let mut args = args.peekable();
    args.next_if(|arg| arg == "--mpv");
    let source = args.next();
    if source.as_deref() == Some("--platform") {
        bail!("--platform was removed. Desktop playback uses libmpv.");
    }
    if args.next().is_some()
        || source.as_deref().is_some_and(|arg| {
            arg.starts_with("--") && !matches!(arg, HLS_DEMO_CLI_FLAG | DASH_DEMO_CLI_FLAG)
        })
    {
        bail!("usage: basic-player [--mpv] [FILE | URL | --hls-demo | --dash-demo]");
    }
    source.map(resolve_media_source_argument).transpose()
}

fn resolve_media_source_argument(source: String) -> Result<String> {
    if source == HLS_DEMO_CLI_FLAG {
        return Ok(DESKTOP_HLS_DEMO_URL.to_owned());
    }
    if source == DASH_DEMO_CLI_FLAG {
        return Ok(DESKTOP_DASH_DEMO_URL.to_owned());
    }
    normalize_desktop_host_source_uri(source)
}

fn audio_summary(track: &DecodedAudioSummary) -> String {
    format!(
        "{}ch @ {}Hz ({:.2}s)",
        track.channels,
        track.sample_rate,
        track.duration.as_secs_f64()
    )
}

fn video_decode_summary(info: &PlayerVideoDecodeInfo) -> String {
    let selected = match info.selected_mode {
        PlayerVideoDecodeMode::Software => "software",
        PlayerVideoDecodeMode::Hardware => "hardware",
    };
    let backend = info
        .hardware_backend
        .as_deref()
        .unwrap_or("unknown-backend");
    let fallback = info
        .fallback_reason
        .as_deref()
        .unwrap_or("no-fallback-reason");

    format!(
        "selected={selected} hardware_available={} backend={backend} fallback={fallback}",
        info.hardware_available
    )
}

fn log_runtime_event(event: PlayerRuntimeEvent) {
    match event {
        PlayerRuntimeEvent::Initialized(startup) => {
            info!(
                ffmpeg_initialized = startup.ffmpeg_initialized,
                audio_output = ?startup.audio_output,
                decoded_audio = startup.decoded_audio.as_ref().map(audio_summary),
                video_decode = startup.video_decode.as_ref().map(video_decode_summary),
                "player initialized"
            );
        }
        PlayerRuntimeEvent::MetadataReady(media_info) => {
            info!(media_info = ?media_info, "player metadata ready");
        }
        PlayerRuntimeEvent::FirstFrameReady(first_frame) => {
            info!(
                presentation_time = first_frame.presentation_time.as_secs_f64(),
                width = first_frame.width,
                height = first_frame.height,
                "player first frame ready"
            );
        }
        PlayerRuntimeEvent::PlaybackStateChanged(state) => {
            info!(state = ?state, "player playback state changed");
        }
        PlayerRuntimeEvent::InterruptionChanged { interrupted } => {
            info!(interrupted, "player interruption state changed");
        }
        PlayerRuntimeEvent::BufferingChanged { buffering } => {
            info!(buffering, "player buffering state changed");
        }
        PlayerRuntimeEvent::VideoSurfaceChanged { attached } => {
            info!(attached, "player video surface changed");
        }
        PlayerRuntimeEvent::AudioOutputChanged(audio_output) => {
            info!(audio_output = ?audio_output, "player audio output changed");
        }
        PlayerRuntimeEvent::PlaybackRateChanged { rate } => {
            info!(playback_rate = rate, "player playback rate changed");
        }
        PlayerRuntimeEvent::SeekCompleted { position } => {
            info!(position = position.as_secs_f64(), "player seek completed");
        }
        PlayerRuntimeEvent::RetryScheduled { attempt, delay } => {
            info!(
                attempt,
                delay_ms = delay.as_millis(),
                "player retry scheduled"
            );
        }
        PlayerRuntimeEvent::Warning(warning) => {
            warn!(
                warning = ?warning,
                domain = ?warning.domain(),
                "player runtime warning"
            );
        }
        PlayerRuntimeEvent::Error(error) => {
            error!(code = ?error.code(), message = error.message(), "player runtime error");
        }
        PlayerRuntimeEvent::Ended => {
            info!("player playback ended");
        }
    }
}

fn source_display_label(source_uri: &str) -> String {
    if source_uri == DESKTOP_HLS_DEMO_URL {
        return "HLS DEMO".to_owned();
    }
    if source_uri == DESKTOP_DASH_DEMO_URL {
        return "DASH DEMO".to_owned();
    }
    draft_download_label("", source_uri)
}

fn active_source_subtitle(snapshot: &player_runtime::PlayerSnapshot) -> String {
    let protocol = match MediaSource::new(snapshot.source_uri.clone()).protocol() {
        player_model::MediaSourceProtocol::Hls => "HLS",
        player_model::MediaSourceProtocol::Dash => "DASH",
        player_model::MediaSourceProtocol::Progressive => "FILE",
        player_model::MediaSourceProtocol::File => "LOCAL",
        player_model::MediaSourceProtocol::Content => "CONTENT",
        player_model::MediaSourceProtocol::Rtmp => "RTMP",
        player_model::MediaSourceProtocol::Rtsp => "RTSP",
        player_model::MediaSourceProtocol::Flv => "FLV",
        player_model::MediaSourceProtocol::Unknown => "SOURCE",
    };
    let resolution = snapshot
        .media_info
        .best_video
        .as_ref()
        .map(|video| format!("{}X{}", video.width, video.height))
        .unwrap_or_else(|| "UNKNOWN".to_owned());
    format!("{protocol} {resolution}")
}

#[cfg(test)]
mod tests {
    use super::{
        ControlAction, DASH_DEMO_CLI_FLAG, DESKTOP_DASH_DEMO_URL, DESKTOP_HLS_DEMO_URL,
        DesktopPlayerApp, HLS_DEMO_CLI_FLAG, SourceLaunchStatus, resolve_media_source_argument,
    };
    use crate::resume;

    #[test]
    fn libmpv_accepts_the_empty_stage_and_demos_and_rejects_backend_switches() {
        let parse = |args: &[&str]| {
            super::desktop_launch_arguments(args.iter().map(|arg| (*arg).to_owned()))
        };
        assert_eq!(parse(&[]).unwrap(), None);
        assert_eq!(parse(&["--mpv"]).unwrap(), None);
        assert_eq!(
            parse(&["--mpv", "--hls-demo"]).unwrap().as_deref(),
            Some(DESKTOP_HLS_DEMO_URL)
        );
        assert_eq!(
            parse(&["--dash-demo"]).unwrap().as_deref(),
            Some(DESKTOP_DASH_DEMO_URL)
        );
        for removed in [
            &["--platform"][..],
            &["--platform", "--dash-demo"],
            &["--mpv", "--platform"],
        ] {
            assert!(
                parse(removed)
                    .unwrap_err()
                    .to_string()
                    .contains("uses libmpv")
            );
        }
        for invalid in [
            &["--invalid"][..],
            &["--mpv", "--mpv"],
            &["--hls-demo", "extra"],
        ] {
            assert!(
                parse(invalid)
                    .unwrap_err()
                    .to_string()
                    .contains("usage: basic-player")
            );
        }
    }

    #[test]
    fn resolve_media_source_argument_maps_demo_flags() {
        assert_eq!(
            resolve_media_source_argument(HLS_DEMO_CLI_FLAG.to_owned()).expect("hls demo"),
            DESKTOP_HLS_DEMO_URL
        );
        assert_eq!(
            resolve_media_source_argument(DASH_DEMO_CLI_FLAG.to_owned()).expect("dash demo"),
            DESKTOP_DASH_DEMO_URL
        );
    }

    #[test]
    fn playlist_row_reflects_loading_and_failed_launch_states() {
        let mut app = DesktopPlayerApp::new(
            Some("file:///tmp/local.mp4".to_owned()),
            flume::bounded(1).0,
            resume::ResumeStore(None),
        );
        app.active_playlist_index =
            app.append_playlist_source(DESKTOP_HLS_DEMO_URL, Some("HLS DEMO".to_owned()));

        app.launch_status = Some(SourceLaunchStatus::Loading);
        let loading_items = app.playlist_item_view_data();
        assert_eq!(loading_items[app.active_playlist_index].status, "LOADING");
        assert!(loading_items[app.active_playlist_index].is_active);

        app.launch_status = Some(SourceLaunchStatus::Failed);
        let failed_items = app.playlist_item_view_data();
        assert_eq!(failed_items[app.active_playlist_index].status, "FAILED");
        assert!(failed_items[app.active_playlist_index].is_active);
    }

    #[test]
    fn host_overlay_only_exposes_runtime_free_actions_while_loading() {
        let app = DesktopPlayerApp::new(
            Some("file:///tmp/local.mp4".to_owned()),
            flume::bounded(1).0,
            resume::ResumeStore(None),
        );

        assert!(app.is_control_action_available(ControlAction::OpenLocalFile));
        assert!(app.is_control_action_available(ControlAction::OpenHlsDemo));
        assert!(app.is_control_action_available(ControlAction::FocusPlaylistItem(0)));
        assert!(!app.is_control_action_available(ControlAction::TogglePause));
        assert!(!app.is_control_action_available(ControlAction::SeekBack));
        assert!(!app.is_control_action_available(ControlAction::SetRate(1.5)));
    }

    #[test]
    fn empty_start_has_no_default_media_or_playlist_entry() {
        let app = DesktopPlayerApp::new(None, flume::bounded(1).0, resume::ResumeStore(None));

        assert!(app.source.is_none());
        assert!(app.playlist_item_view_data().is_empty());
        assert_eq!(app.current_source_label(), "Drop a video to start");
        assert!(app.is_control_action_available(ControlAction::OpenLocalFile));
        assert!(app.is_control_action_available(ControlAction::OpenHlsDemo));
        assert!(!app.is_control_action_available(ControlAction::CreateDownloadCurrentSource));
        assert!(!app.is_control_action_available(ControlAction::TogglePause));
    }
}
