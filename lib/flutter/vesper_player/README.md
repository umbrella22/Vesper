# vesper_player

One Dart controller and video view for Android, iOS, macOS, Linux and Windows.
Android uses Media3 ExoPlayer and iOS uses AVPlayer. All three desktop platforms
use libmpv through opt-in packages. Offline downloads are available on Android, iOS and
for progressive video on macOS.

[Mobile installation](#installation) · [Desktop installation](#desktop-playback) · [Play a video](#minimal-playback)

## Platform Support

| Feature | Android | iOS | macOS opt-in preview | Linux / Windows opt-in preview |
| --- | --- | --- | --- | --- |
| Local files and progressive HTTP(S) | Yes | Yes | Yes, clear video | Yes, clear SDR video |
| Custom HTTP playback headers | Yes | Yes | Progressive HTTP(S), scoped to the resource origin | Progressive HTTP(S), scoped to the resource origin |
| Play, pause, seek and change speed | Yes | Yes | Yes | Yes |
| Track selection | Yes | Yes | Video, audio, embedded subtitles and declared external subtitles | Video, audio and embedded subtitles |
| External subtitle files | Yes | Yes | SRT, WebVTT and SSA/ASS, with per-track HTTP headers | Outside preview |
| Volume controls | Device volume in the example | Device volume in the example | Per-player gain and mute | Per-player gain and mute |
| Download management | Yes | Yes | Progressive HTTP pause, restore, resume and offline playback | Outside preview |
| HLS, live and DVR | Yes | Yes | Outside preview | Outside preview |
| DASH | Yes | DASH-to-HLS for VOD / live fMP4 | Local static SegmentBase MPD | Local static SegmentBase MPD |
| Adaptive bitrate | Yes | Constrained and best-effort fixed track | Outside preview | Outside preview |
| Buffering / retry policy and preload | Yes | Yes | Outside preview | Outside preview |
| DRM direct playback | Widevine via Media3 | FairPlay via AVPlayer | Outside preview | Outside preview |
| System playback controls | MediaSession notification and foreground service | Now Playing and RemoteCommand | Outside preview | Outside preview |
| External playback | Optional Cast / DLNA package | AirPlay route picker via `vesper_player_ui` | Outside preview | Outside preview |

The main package registers Android and iOS implementations only. It inherits the
deliberate native product boundary: Android API 26+ on `arm64-v8a`, and iOS 17+
on arm64 devices and Apple Silicon Simulator. Older OS versions and legacy ABIs
are outside the supported mobile targets. The experimental macOS implementation
registers when the host adds it as a direct dependency.

The Linux and Windows preview uses a native SDR texture and a host-supplied
libmpv runtime. Web and Flutter HarmonyOS have no player implementation. The
HarmonyOS native SDK ships separately as ArkTS HARs. The macOS preview
requires Swift Package Manager and a host-supplied libmpv. Use the controller,
platform interface and desktop adapter from the same SDK version.

Android requires both an OS that exposes `arm64-v8a` and a 64-bit app process.
An ARM64-capable CPU running a 32-bit Android OS is unsupported, including TV
sticks and boxes that report only `armeabi-v7a` / `armeabi`. Changing
`abiFilters` cannot add support for those devices.

`VesperPlayerController.create` rejects unsupported Android architectures before
native initialization. Catch `VesperUnsupportedError` and check its
`platformCode` for `vesper_unsupported_architecture`. The error message identifies
the reported ABIs and process bitness; `platformDetails['details']` contains
`reason: unsupportedArchitecture`, `requiredAbi`, `supportedAbis`, and
`is64BitProcess`. No controller is created, so handle this failure around
`create`, before subscribing to player events:

```dart
try {
  final controller = await VesperPlayerController.create();
  // Retain the controller and dispose it when the player is no longer needed.
} on VesperUnsupportedError catch (error) {
  if (error.platformCode != 'vesper_unsupported_architecture') rethrow;
  // Show an unsupported-device message using error.message.
}
```

## Installation

For Android and iOS, add the main package to `pubspec.yaml` and run
`flutter pub get`. Both native implementations register automatically.

```yaml
dependencies:
  vesper_player: 0.15.0
```

Add these optional packages under `dependencies` when the app uses the
corresponding feature.

```yaml
  # Optional unified Android Cast / DLNA external playback.
  vesper_player_external_playback: 0.15.0
  # Optional stage controls and AirPlay route button.
  vesper_player_ui: 0.15.0
  # Optional normalized-resource playback.
  vesper_player_source_normalizer_ffmpeg: 0.15.0
  # Optional post-download MP4 remux.
  vesper_player_remux_ffmpeg: 0.15.0
```

### Desktop playback

Add the adapters for the desktop platforms the app targets. A host targeting all
three uses these direct dependencies in `pubspec.yaml`:

```yaml
dependencies:
  vesper_player: 0.15.0
  vesper_player_macos: 0.15.0
  vesper_player_desktop: 0.15.0
```

Run `flutter pub get` and commit `pubspec.lock` with the app. Use the same SDK
version for all three packages. Each desktop host supplies a matching libmpv
with client API 2.5 or later in the 2.x series. SwiftPM
embeds the Apple Silicon bridge on macOS. CMake selects the bundled x64 or
arm64 bridge on Linux and Windows. GitHub Releases also provides per-target
ZIPs. [macOS runtime setup](https://pub.dev/packages/vesper_player_macos#consume-the-preview-from-another-app) · [Linux and Windows runtime setup](https://pub.dev/packages/vesper_player_desktop#native-build-and-runtime)

### SDK source development

Repository source-checkout development writes ignored local dependency
overrides with:

```sh
./scripts/vesper flutter local-overrides
```

The hosted-package consumer fixture at
[`fixtures/plugins/flutter-pub-consumer`](../../../fixtures/plugins/flutter-pub-consumer/)
deliberately has no path overrides. Run its `flutter pub get`, `flutter analyze`,
and `flutter test` commands to verify the published pub.dev package from an
external application.

External hosts that intentionally consume a source checkout must provide
root-level overrides for the federated packages that `vesper_player` resolves
through hosted constraints. The following example includes the core family plus
two optional packages:

```yaml
dependencies:
  vesper_player:
    path: path/to/rust-player-sdk/lib/flutter/vesper_player
  # Optional unified Android Cast / DLNA external playback.
  vesper_player_external_playback:
    path: path/to/rust-player-sdk/lib/flutter/vesper_player_external_playback
  # Optional stage controls and AirPlay route button.
  vesper_player_ui:
    path: path/to/rust-player-sdk/lib/flutter/vesper_player_ui

dependency_overrides:
  vesper_player_platform_interface:
    path: path/to/rust-player-sdk/lib/flutter/vesper_player_platform_interface
  vesper_player_android:
    path: path/to/rust-player-sdk/lib/flutter/vesper_player_android
  vesper_player_ios:
    path: path/to/rust-player-sdk/lib/flutter/vesper_player_ios
```

Add each other optional Vesper package as a direct hosted, path, or Git
dependency only when the host enables that feature.

### Native identifier baseline

The Flutter package names remain `vesper_player_*`. Native registration uses
the `io.github.umbrella22` reverse-DNS root:

- player MethodChannel: `io.github.umbrella22.vesper_player`
- player EventChannel: `io.github.umbrella22.vesper_player/events`
- Android plugin package:
  `io.github.umbrella22.vesper.player.flutter.android`
- iOS Swift package and module: `VesperPlayerKit`

These identifiers replaced the unreleased `io.github.ikaros` names without
aliases. Apps that only use Flutter plugin auto-registration need no manual
registration code; custom channels, native imports, manifest entries, and
serialized first-party plugin references must use the new identifiers.

## Quick Start

### Minimal playback

Open a clear progressive MP4 on any supported platform. Call `openVideo()`
once from the screen's setup and keep the returned controller for the view.

```dart
import 'package:vesper_player/vesper_player.dart';

Future<VesperPlayerController> openVideo() async {
  final controller = await VesperPlayerController.create(
    initialSource: VesperPlayerSource.remote(
      uri: 'https://flutter.github.io/assets-for-api-docs/assets/videos/butterfly.mp4',
    ),
  );
  try {
    await controller.initialize();
    await controller.play();
    return controller;
  } catch (_) {
    await controller.dispose();
    rethrow;
  }
}
```

Display `VesperPlayerView(controller: controller)` in the widget tree. The
host manages the session lifetime and calls `await controller.dispose()` when
the player screen closes.

### Listen to playback state

```dart
// Snapshot stream: emits when player state changes.
controller.snapshots.listen((snapshot) {
  print('Playback state: ${snapshot.playbackState}');
  print('Position: ${snapshot.timeline.positionMs}ms');
  print('Buffering: ${snapshot.isBuffering}');
  print('Retry attempts: ${snapshot.resiliencePolicy.retry.maxAttempts}');
});

// Event stream: emits errors and lifecycle events.
controller.events.listen((event) {
  if (event is VesperPlayerErrorEvent) {
    print('Error: ${event.error.message}');
  }
});

// You can also read the latest snapshot directly.
final snapshot = controller.snapshot;
```

`VesperPlayerSnapshot` is the authoritative runtime view of the active backend.
It carries timeline state, capabilities, current track selection, the effective
runtime video variant through `effectiveVideoTrackId`, explicit fixed-track
settling state through `fixedTrackStatus`, raw runtime bitrate and size
evidence through `videoVariantObservation`, the effective
`resiliencePolicy`, and the latest surfaced playback error.

## Core API

### `VesperPlayerController`

The primary control surface for playback.

```dart
final controller = await VesperPlayerController.create(
  renderSurfaceKind: VesperPlayerRenderSurfaceKind.auto,
  resiliencePolicy: const VesperPlaybackResiliencePolicy.resilient(),
  trackPreferencePolicy: const VesperTrackPreferencePolicy(
    preferredAudioLanguage: 'en',
    preferredSubtitleLanguage: 'en',
  ),
);

final sources = await VesperSourceSession.create();
final source = await sources.register(
  VesperPlayerSource.hls(uri: 'https://example.com/stream.m3u8'),
);
final activation = await controller.activate(
  source,
  options: const VesperSourceActivationOptions(playWhenReady: false),
);
await controller.play();
await controller.pause();
await controller.togglePause();
await controller.stop();

await controller.seekBy(10000);
await controller.seekToRatio(0.5);
await controller.seekToLiveEdge();

await controller.setPlaybackRate(1.5);
```

Source sessions also support optional independent preloading. Sequence items now
reference source handles; providers return references and the SDK owns revisions.
List replacement, reorder and resolver responses never implicitly select
playback. Activation supplies explicit play/position/rate intent and returns a
native playback epoch for later diagnostic correlation. Dispose the source
session when its registrations are no longer needed; acquired playback leases
survive ordinary disposal. See the [source lifecycle contract](../../doc/source-lifecycle.md).

Mobile source and seek commands have native completion semantics. A successful
`selectSource` completes only after the current source publishes a stable VOD,
live DVR, or non-seekable live timeline. The three seek methods complete only
after the active native route confirms the current seek. Superseded commands
throw `VesperPlayerCommandException` with `isObsolete == true`; they reject only
their originating `Future` and do not replace the current snapshot error.

### `VesperPlayerView`

Embeds the native video surface into Flutter UI.

On Android, `VesperPlayerController.create(renderSurfaceKind: ...)` controls
the native surface used by `VesperPlayerView`. The default `auto` mode uses
`SurfaceView` so Flutter 3.47.2+ hosts can take the high-fidelity native video
path by default. Select `textureView` explicitly when a screen depends on
complex Flutter overlays, scrolling, clipping, rounded corners, or
animation-heavy composition. iOS accepts the option for API symmetry but always
uses the platform's AVPlayer-backed surface.

```dart
VesperPlayerView(
  controller: controller,
  visible: true,
  overlay: Stack(
    children: [
      // Your overlay UI goes here.
    ],
  ),
)
```

### System Playback

System playback integration is optional and controlled from the Flutter
controller. It enables the platform media session, lock-screen / notification
controls, and background audio continuation for the active player.

```dart
final status = await controller.getSystemPlaybackPermissionStatus();
if (status == VesperSystemPlaybackPermissionStatus.denied) {
  await controller.requestSystemPlaybackPermissions();
}
await controller.configureSystemPlayback(
  const VesperSystemPlaybackConfiguration(
    metadata: VesperSystemPlaybackMetadata(
      title: 'Sample video',
      artist: 'Vesper Player SDK',
      contentUri: 'https://example.com/stream.m3u8',
    ),
    controls: VesperSystemPlaybackControls.videoDefault(),
  ),
);

await controller.updateSystemPlaybackMetadata(
  const VesperSystemPlaybackMetadata(title: 'Next episode'),
);
await controller.clearSystemPlayback();
```

The default configuration is enabled, continues audio in the background, shows
system controls, and enables 10-second seek back / play-pause / seek forward
system media actions. Custom seek offsets are clamped to 1-60 seconds, and
`showSeekActions: false` removes seek actions even when `controls` includes
them. The SDK supports one active system media session: the most recently
configured controller owns system controls.

Host apps still own platform declarations. iOS apps must include
`UIBackgroundModes = audio` when background playback is intended. Android apps
must merge or declare foreground-service media playback permissions. Android
13+ exempts media-session playback notifications from the runtime notification
permission, so a denied `POST_NOTIFICATIONS` result must not stop playback; use
the permission API only for app-controlled notification UX.

### AirPlay and Cast

For iOS route selection, depend on `vesper_player_ui` and place
`VesperAirPlayRouteButton` near your player controls, or
`VesperAirPlayRouteIconButton` in a `VesperPlayerStage` top-bar action slot:

```dart
VesperAirPlayRouteButton(controller: controller)
```

The button is backed by `AVRoutePickerView` and prioritizes video-capable
routes by default. Users can also continue to route from Control Center.
AirDrop is file sharing, not media playback routing.

For unified Android Cast / DLNA control, depend on the optional
`vesper_player_external_playback` package. It keeps discovery, relay, and Cast
Framework dependencies outside the default player package:

```dart
final external = VesperExternalPlaybackController();
await external.startDiscovery();
await external.connect(route.routeId);
await external.load(
  VesperExternalPlaybackMediaItem(
    sources: <VesperPlayerSource>[source],
    metadata: const VesperSystemPlaybackMetadata(title: 'Sample video'),
  ),
);
```

Cast route selection still uses the system Cast route button. DLNA routes are
reported through `VesperExternalPlaybackController.routes`. Sources with
headers, local files, and `content://` inputs are served through a tokenized
local HTTP relay when the proxy policy allows it. Cast V2 direct playback still
supports remote `http` / `https` HLS, DASH, and progressive sources with the
default Google receiver. DRM, transcoding, DASH manifest rewrite, and custom
receiver flows are not supported by this package.

Android hosts that use DLNA discovery or relay-backed local playback must
declare their own cleartext HTTP policy in the app manifest or Android network
security configuration. The SDK packages do not enable app-wide cleartext
traffic.

Use `VesperExternalRouteIconButton()` from `vesper_player_external_playback` in
a `VesperPlayerStage` top-bar action slot on Android to surface the system Cast
route button. `VesperExternalRouteButton()` remains available for existing
control rows.

### `VesperPlayerSource`

```dart
VesperPlayerSource.hls(uri: 'https://example.com/stream.m3u8')
VesperPlayerSource.dash(
  uri: 'https://example.com/manifest.mpd',
  headers: <String, String>{
    'Referer': 'https://example.com/player',
    'User-Agent': 'VesperPlayer',
  },
)
VesperPlayerSource.local(uri: '/storage/emulated/0/Movies/video.mp4')
VesperPlayerSource.remote(uri: 'https://example.com/video.mp4')
```

### DRM sources

`VesperPlayerDrmConfiguration` is a native playback configuration. Flutter sends
it through the platform channel as `drmConfiguration`; Android maps Widevine to
Media3, and iOS maps FairPlay to AVPlayer. The Flutter plugin does not process,
decrypt, remux, preload, download, relay, or inspect protected media frames.

```dart
VesperPlayerSource.dash(
  uri: 'https://example.com/manifest.mpd',
  drmConfiguration: const VesperPlayerDrmConfiguration(
    keySystem: 'widevine',
    licenseUri: 'https://license.example.com/widevine',
    licenseHeaders: <String, String>{
      'Authorization': 'Bearer token',
    },
  ),
)

VesperPlayerSource.hls(
  uri: 'https://example.com/fairplay/master.m3u8',
  drmConfiguration: const VesperPlayerDrmConfiguration(
    keySystem: 'fairPlay',
    licenseUri: 'https://license.example.com/fairplay',
    fairPlayCertificateUri: 'https://license.example.com/fairplay.cer',
  ),
)
```

Only direct native playback routes support DRM. SourceNormalizer,
SDK-managed native-frame playback, the iOS DASH bridge, download, preload,
remux, and external playback relay routes reject DRM sources with an unsupported
capability error. Private encryption schemes should be handled by a separate
pre-decryption adapter before a normal source is given to the player; they are
not part of the current Widevine / FairPlay DRM contract.

### Snapshot Listenable

`VesperPlayerController` also exposes `snapshotListenable`, a `ValueNotifier<VesperPlayerSnapshot>`
you can pass directly to `ValueListenableBuilder` for granular widget rebuilds without subscribing
to the `snapshots` stream:

```dart
ValueListenableBuilder<VesperPlayerSnapshot>(
  valueListenable: controller.snapshotListenable,
  builder: (context, snapshot, _) => Text('${snapshot.timeline.positionMs} ms'),
)
```

### Preload Budget

`VesperPreloadBudgetPolicy` can be supplied at controller creation to cap preload concurrency,
memory, disk, and warm-up window:

```dart
final controller = await VesperPlayerController.create(
  preloadBudgetPolicy: const VesperPreloadBudgetPolicy(
    maxConcurrentTasks: 2,
    maxMemoryBytes: 64 * 1024 * 1024,
    warmupWindowMs: 8000,
  ),
);
```

### Benchmark Configuration

`VesperBenchmarkConfiguration` can be supplied at controller creation when you
need native host-kit benchmark events during profiling:

```dart
final controller = await VesperPlayerController.create(
  benchmarkConfiguration: const VesperBenchmarkConfiguration(
    enabled: true,
    includeRawEvents: true,
    maxBufferedEvents: 2048,
    consoleLogging: true,
  ),
);
```

`enabled` turns on benchmark capture. `consoleLogging` is separate and remains
off by default; keep it disabled in normal app builds unless you are actively
tracing startup or playback behavior.

### Native audio and first-frame observations

`controller.snapshot.playbackDiagnostics` retains the current native load's
audio evidence and first-frame observation. `controller.events` emits
`VesperPlayerFirstFrameEvent` after the matching snapshot and typed audio
warnings through `VesperPlayerWarningEvent.warning.audio`. Benchmark capture is
not required. Startup elapsed time and media position are separate fields;
iOS layer readiness and Android rendered-frame evidence preserve their native
meaning. See the [playback diagnostics contract and example](../vesper_player_platform_interface/doc/playback-diagnostics.md).

### Performance Observations

Record playback observations through the controller's event stream and use
Flutter's frame timing callbacks for UI measurements. native plugin ABI retires the
optional native BenchmarkSink artifact. See the
[plugin migration guide](../../doc/native-plugin-migration.md) for host observability.

## Track Selection And ABR

```dart
final catalog = controller.snapshot.trackCatalog;
final audioTracks = catalog.audioTracks;
final videoTracks = catalog.videoTracks;

await controller.setAudioTrackSelection(
  VesperTrackSelection.track(audioTracks.first.id),
);

await controller.setAudioTrackSelection(const VesperTrackSelection.auto());
await controller.setSubtitleTrackSelection(
  const VesperTrackSelection.disabled(),
);

await controller.setSubtitleStyle(
  const VesperSubtitleStyle(fontScale: 1.25, visible: true),
);

final sourceWithSubtitles = VesperPlayerSource(
  uri: 'https://example.com/video.mp4',
  label: 'Video',
  kind: VesperPlayerSourceKind.remote,
  protocol: VesperPlayerSourceProtocol.progressive,
  externalSubtitles: const <VesperExternalSubtitleSource>[
    VesperExternalSubtitleSource(
      id: 'english-main',
      uri: 'https://example.com/subtitles/en.srt',
      mimeType: VesperExternalSubtitleSource.mimeSubrip,
      language: 'en',
      label: 'English',
    ),
  ],
);

await controller.setAbrPolicy(
  const VesperAbrPolicy.constrained(maxHeight: 720),
);

await controller.setAbrPolicy(
  VesperAbrPolicy.fixedTrack(videoTracks.last.id),
);
```

### 0.4 Subtitle Migration

- Android `setSubtitleTrackSelection` is suspending and iOS is `async throws`;
  the Dart `Future<void>` completes only after native confirmation.
- Replace `VesperSubtitleSideLoad` with `VesperExternalSubtitleSource` and give
  every source-local track a non-empty unique `id`.
- Replace `subtitleConfigurations` with `externalSubtitles`. The old names are
  deprecated aliases for source migration only.
- Read `snapshot.trackSelection.subtitle`, `confirmedSubtitle`, and
  `effectiveSubtitleTrackId` as requested, confirmed, and currently rendered
  state. Do not parse or depend on the format of track ids.
- `subtitleState.catalogState` and `selectionState` are independent. A selection
  failure preserves a ready catalog and the last confirmed/effective selection.
- Subtitle command failures are thrown as `VesperSubtitleException` with
  `code`, `phase`, `trackId`, `retriable`, `commandId`, and `sourceEpoch`.

On iOS, `VesperAbrPolicy.fixedTrack(...)` is implemented as best-effort HLS
variant pinning on iOS 17+, not exact AVPlayer video-track switching. Single-
axis constraints such as `VesperAbrPolicy.constrained(maxHeight: 720)` are also
supported on iOS HLS, but they are restored only after the current variant
catalog is ready so the missing dimension can be inferred safely. Check
`supportsAbrFixedTrack` and `supportsVideoTrackSelection` before exposing that
control in product UI.

Android and iOS both surface the currently active adaptive variant through
`controller.snapshot.effectiveVideoTrackId`. Flutter UI can combine that with
`trackCatalog.videoTracks` to show the actual quality currently in use during
`auto` or constrained ABR.

Both mobile backends also surface `controller.snapshot.videoVariantObservation`
when they have direct runtime evidence for the currently rendered adaptive
variant. On Android that is derived from ExoPlayer's active `videoFormat`; on
iOS it is derived from AVPlayer access-log bitrate plus presentation size.
Flutter UI can use this signal to explain what the player is currently
rendering even when a stable `effectiveVideoTrackId` is not available yet.

On iOS, `controller.snapshot.fixedTrackStatus` provides an explicit runtime
signal for best-effort `fixedTrack` convergence:

- `pending`: the host is still waiting for enough runtime evidence to identify the active variant
- `locked`: the observed variant has remained on the requested fixed-track target long enough to
  be treated as stable
- `fallback`: sustained runtime evidence shows that the player is still rendering a different
  variant than the requested target

When `fixedTrackStatus` is not available on a backend, Flutter UI can still
fall back to comparing the requested `trackId` with `effectiveVideoTrackId`,
but new platform implementations should prefer surfacing the explicit status.

On iOS, a restored `fixedTrack` request that keeps rendering a different
variant after sustained runtime observation is now treated as a non-fatal
convergence failure. The host surfaces that through `controller.snapshot.lastError`
and, for restore flows, automatically falls back to constrained ABR using the
requested variant limits when possible, otherwise back to automatic ABR.

## Live And DVR

```dart
final timeline = controller.snapshot.timeline;

if (timeline.kind == VesperTimelineKind.liveDvr) {
  final seekableRange = timeline.seekableRange!;
  print('Seekable range: ${seekableRange.startMs}ms ~ ${seekableRange.endMs}ms');
  print('Live offset: ${timeline.liveOffsetMs}ms');

  await controller.seekToLiveEdge();

  if (timeline.isAtLiveEdge()) {
    print('Playback is currently at the live edge.');
  }
}
```

## Resilience Policy

Use `VesperPlaybackResiliencePolicy` to tune buffering, retry, and cache
behavior.

```dart
final controller = await VesperPlayerController.create(
  resiliencePolicy: const VesperPlaybackResiliencePolicy.resilient(),
);

final policy = VesperPlaybackResiliencePolicy(
  buffering: const VesperBufferingPolicy.streaming(),
  retry: const VesperRetryPolicy(
    maxAttempts: 5,
    backoff: VesperRetryBackoff.exponential,
    baseDelayMs: 500,
    maxDelayMs: 8000,
  ),
  cache: const VesperCachePolicy.resilient(),
);

await controller.setPlaybackResiliencePolicy(policy);

final effectivePolicy = controller.snapshot.resiliencePolicy;
print('Active buffering preset: ${effectivePolicy.buffering.preset}');
```

Built-in presets:

| Preset         | Buffering       | Retry                  | Recommended for           |
| -------------- | --------------- | ---------------------- | ------------------------- |
| `default`      | default         | default                | General use               |
| `balanced()`   | balanced        | linear backoff         | Stable networks           |
| `streaming()`  | streaming-first | aggressive retries     | Continuous streaming      |
| `resilient()`  | larger buffers  | exponential backoff x6 | Weak networks             |
| `lowLatency()` | low latency     | fail fast              | Low-latency live playback |

## Download Management

`VesperDownloadManager` manages local downloads, pause and resume, startup task
restore, resumable partial transfers, and progress tracking.

The experimental macOS implementation uses the same manager for clear
progressive video, with an on-disk task collection and offline playback.
See the [macOS storage and recovery behavior](../vesper_player_macos/README.md#offline-downloads).

```dart
final manager = await VesperDownloadManager.create();

final taskId = await manager.createTask(
  assetId: 'my-video-01',
  source: VesperDownloadSource.fromSource(
    source: VesperPlayerSource.hls(uri: 'https://example.com/stream.m3u8'),
  ),
  profile: const VesperDownloadProfile(
    preferredAudioLanguage: 'en',
    allowMeteredNetwork: false,
  ),
);

manager.snapshots.listen((snapshot) {
  for (final task in snapshot.tasks) {
    final ratio = task.progress.completionRatio;
    print('Task ${task.taskId}: ${(ratio! * 100).toInt()}% state=${task.state}');
  }
});

await manager.pauseTask(taskId!);
await manager.resumeTask(taskId);
await manager.removeTask(taskId);
await manager.dispose();
```

### Mobile prepare-phase download flow

For remote VOD `HLS`, static `DASH`, and `FLV` downloads, the Android and iOS
host kits now run a native prepare phase before transfer starts. Flutter apps
can pass the entry-point source into `createTask(...)` with an empty
`VesperDownloadAssetIndex`; the host kit expands manifests, resolves byte
ranges, probes every remote byte total, writes local rewritten manifests or
concat lists, and then emits `VesperDownloadTaskUpdatedEvent` with a full task
before the first progress patch.

Recommended host flow:

1. Insert a temporary "preparing" row in the app UI as soon as the user taps download.
2. Call `createTask(...)` with `VesperDownloadProfile(targetDirectory: ...)`.
   Set `targetOutputFormat: VesperDownloadOutputFormat.mp4` for HLS, DASH, and
   FLV segmented sources when the desired completed artifact is MP4.
3. Replace the temporary row with the real task and listen to
   `manager.snapshots`; the snapshot is updated from `taskCreated`,
   `taskUpdated`, and `taskRemoved` events, so total bytes and segment counts
   appear before transfer progress.

Hosts may still pass a prebuilt `VesperDownloadAssetIndex` for custom catalogs.
In that case the native prepare phase completes missing resource sizes before
download. Pause, resume, and remove operations should be keyed by `taskId`, not
by URL.

Headers on `VesperPlayerSource.headers` are forwarded by the Android and iOS
host kits during download preparation and transfer. Use them for generic HTTP
context such as `User-Agent`, `Referer`, `Origin`, `Cookie`, or authorization
headers; the SDK applies them to manifest reads, size probes, and media
transfers, and ignores empty header names or blank values.

On macOS these headers apply to progressive playback. The preview download
manager accepts clear sources with empty headers.

The default `VesperDownloadConfiguration` enables `restoreTasksOnStartup` and
`resumePartialDownloads`. Android and iOS persist task snapshots under the
download base directory, restore interrupted preparing/downloading tasks on the
next manager creation, and resume existing partial remote files with range
requests when the server supports them. Complete resources stream by default,
`Range: bytes=<existing>-` is used for resume, and fixed Range chunks are used
only when `rangeChunkBytes` is configured. If a server ignores a resume range,
only that partial resource is deleted and restarted from byte zero; expired or
unavailable URLs fail with a stale-resource error. This is SDK-managed
foreground download recovery; OS-managed process-death background transfer is
not enabled by default and remains a separate host opt-in design.

On iOS, offline media URLs must be HTTPS because the SDK does not relax App
Transport Security for `http://` resources. On Android, downloads are stored
under the app-private files directory by default. Use `shareTaskOutput(...)` for
the native share sheet or Android `FileProvider`, and `saveTaskOutput(...)` for
the iOS document export flow or Android 10+ MediaStore `Downloads` / `Movies`.
On Android 9 and older, use `shareTaskOutput(...)`/FileProvider or a host-owned
export flow because the SDK does not request legacy public storage permissions.

### Optional `.mp4` export through `player-remux-ffmpeg`

`player-remux-ffmpeg` is an optional dynamic plugin that remuxes downloaded HLS,
DASH, or FLV assets into `.mp4`. Android hosts must package the shared
`vesper-player-kit-ffmpeg-runtime` AAR separately. Flutter iOS hosts embed the
signed `VesperPlayerRemuxFfmpegPlugin.framework` together with the sibling
`VesperFFmpegAVCodec`, `VesperFFmpegAVFormat`, and `VesperFFmpegAVUtil`
frameworks. Export becomes available only after the host app packages the
runtime components and plugin, then selects the packaged plugin with a native
`VesperPluginReference`.

For hosted Flutter integration, add `vesper_player_remux_ffmpeg` at the same
version as `vesper_player`. Its Android dependency resolves the matching core,
remux, and shared FFmpeg runtime Maven closure; its iOS package resolves the
matching `VesperPlayerRemuxFfmpeg` SwiftPM capability product.

```dart
final remuxPlugin = VesperPluginReference(
  pluginId: 'io.github.umbrella22.vesper.remux-ffmpeg',
  capabilityInstanceId:
      'io.github.umbrella22.vesper.remux-ffmpeg.post-download',
  transport: VesperPluginTransport.native,
);

final manager = await VesperDownloadManager.create(
  configuration: VesperDownloadConfiguration(
    runPostProcessorsOnCompletion: false,
    postDownloadPluginReferences: <VesperPluginReference>[remuxPlugin],
  ),
);

manager.events.listen((event) {
  if (event is VesperDownloadExportProgressEvent) {
    print('task ${event.taskId}: ${(event.ratio * 100).toInt()}%');
  }
});

await manager.exportTaskOutput(taskId, '/path/to/output.mp4');
await manager.shareTaskOutput(taskId, fileName: 'movie.mp4', mimeType: 'video/mp4');
final savedUri = await manager.saveTaskOutput(
  taskId,
  fileName: 'movie.mp4',
  collection: VesperDownloadPublicCollection.movies,
);
```

Key points:

- The reference selects an already packaged Android
  `libvesper_remux_ffmpeg.so` or signed iOS remux plugin framework. FFmpeg
  component frameworks are dependencies, not plugin references.
- `exportTaskOutput(...)` triggers the plugin and reports progress through
  `VesperDownloadExportProgressEvent`.
- Hosted consumers use the optional Flutter package above. The source-checkout
  mobile examples additionally exercise local Gradle generation and the local
  seven-framework iOS staging path for release verification.
- Depending on `vesper_player` alone does not pull FFmpeg into your app. That
  keeps app size stable when export is not needed.
- FFmpeg prebuilts are selected through `./scripts/vesper ffmpeg --platform
  android|ios --profile <name>`. The default mobile profiles stay local-only
  and validate that network and OpenSSL remain disabled.
- If the host bundles the remux plugin, treat it as an FFmpeg redistribution:
  include FFmpeg license text and notices, provide corresponding FFmpeg source
  and configure flags, preserve LGPL relinking rights, and track OpenSSL /
  libxml2 notices when those libraries are included. See
  [THIRD_PARTY_NOTICES.md](../../../THIRD_PARTY_NOTICES.md).

### Optional mobile plugin diagnostics

`VesperPlayerController.create(...)` accepts three optional mobile plugin
configurations:

- `sourceNormalizerConfiguration` with `disabled`, `diagnosticsOnly`,
  `preflightOnly`, `preferNormalized`, and `requireNormalized` modes
- `frameProcessorConfiguration` with `disabled` and `diagnosticsOnly` modes
- `nativeFramePipelineConfiguration` with `disabled`, `diagnosticsOnly`,
  `preferNativeFrame`, and `requireNativeFrame` modes

All three are disabled by default. Apps can depend on the optional
`vesper_player_source_normalizer_ffmpeg` package and pass
`VesperSourceNormalizerConfiguration.preferBundled()` or
`VesperSourceNormalizerConfiguration.requireBundled()` to use the Android AAR
or the iOS host-embedded plugin without app-side path lookup code. On iOS, the
optional Flutter package resolves the
`VesperPlayerSourceNormalizerFfmpeg` capability product, which embeds the
plugin and its three `VesperFFmpeg*` dependencies. Flutter does not expose
binary paths or an aggregate optional-plugin product.
Custom builds also select plugins with `VesperPluginReference`; the Android
embedded registry or iOS host resolver must map the selected identity to its
build-time artifact. Flutter does not accept arbitrary plugin binary paths.
Android and iOS FFmpeg runtime libraries remain ordinary dynamic dependencies,
not plugin references.

SourceNormalizer mobile can load the optional FFmpeg plugin, report capability
diagnostics in `controller.pluginDiagnostics`, and in `preflightOnly` mode
attempt an open/close packet-session check for the selected source.
`preferNormalized` and `requireNormalized` are opt-in host-kit paths that may
replace the platform source with a disk-backed fMP4 or short-window HLS
resource. `preferNormalized` falls back to the original source when
normalization fails; `requireNormalized` reports a source error. Standard HLS
and DASH stay native-first by default unless normalization is explicitly
required or forced by a test profile. The repository smoke expectations live in
`fixtures/media/source-normalizer-smoke-matrix.json`.

FrameProcessor mobile remains opt-in and is only consumed by the explicit
Native Frame Pipeline route. The host kits now report native-frame diagnostics
for SourceNormalizer packet input, platform decoder adapter, presenter profile,
fallback reason, and counters. iOS local/VOD SDR native-frame playback can run
through VideoToolbox, MetalLayer presentation, and the Swift native audio
bridge. Android can use the explicit MediaCodec/SurfaceView packet route when
the selected plugin references resolve to embedded artifacts. HDR and Dolby
Vision stay on platform system playback; the SDK-managed native-frame lane is
SDR-only today and is not an HDR-ready path. `probePlaybackCapability` reports
`recommendedPlaybackPath = systemPlayer` and emits a capability warning with
`hdrNativeFrameUnsupported` instead of treating SDK-managed native-frame as HDR
support. `requireNativeFrame` reports a capability error when the requested
native-frame lane is unavailable instead of silently using the system player.
Default mobile playback is unchanged.

### Current HDR output

`snapshot.hdrOutputState` reports `unknown`, `sdr`, or `hdr`. The optional
`snapshot.hdrOutput` carries output evidence and an independently reported
format. A missing field from an older platform means `unknown`, never SDR.
Android and iOS currently emit `unknown` with
`reason = outputObservationUnavailable`; this release does not confirm actual
HDR output on either platform. Hosts should display "Output unconfirmed" until
an observing platform explicitly reports a confirmed state. Native source
activations, including sequence playback, advance a session-local
`sourceRevision`. Track, Surface, display and PiP changes advance the independent
`outputGeneration` and clear previous evidence. Late native observations must
match the live player instance and both generations.

Do not infer output from P010, 10-bit codec strings, source HDR metadata, display
capability, `sessionProbe`, or native-frame capability warnings.
`probeAssociatedPlaybackCapability(request)` adds the controller ID for
capability diagnostics; it does not fill missing request fields. Supply the
target source, codec, dimensions, frame rate and actual source-normalizer /
pipeline configuration explicitly. Re-probe on target changes and reject late
results. Explicit candidate-source requests remain candidates, and cannot
update output evidence. The [output contract](../vesper_player_platform_interface/doc/hdr-output.md)
documents native lifecycle tracking and the requirements for enabling output confirmation.

Download task states:

```text
queued -> preparing -> downloading -> completed
                  \-> paused ->/
                  \-> failed
                  \-> removed
```

## Capability Discovery

Platform and backend support is reported through `VesperPlayerCapabilities`, so
apps can guard unsupported features without relying on exception handling.

```dart
final caps = controller.snapshot.capabilities;

if (caps.supportsDash) {
  // DASH is available on the current backend.
}

if (caps.supportsTrackSelection) {
  // Track selection is supported.
}

if (caps.supportsAbrFixedTrack) {
  // Fixed-track ABR pinning is available on this backend.
  // On iOS this is best-effort variant pinning, not exact track switching.
}

if (caps.isExperimental) {
  // The current backend is still experimental.
}
```

## Related Packages

| Package                            | Description                               |
| ---------------------------------- | ----------------------------------------- |
| `vesper_player_platform_interface` | Shared platform contract and DTOs         |
| `vesper_player_android`            | Android implementation built on ExoPlayer |
| `vesper_player_ios`                | iOS implementation built on AVPlayer      |
| [vesper_player_macos](https://pub.dev/packages/vesper_player_macos) | Apple Silicon playback and progressive downloads |
| [vesper_player_desktop](https://pub.dev/packages/vesper_player_desktop) | Linux and Windows playback on x64 and arm64 |
| [vesper_player_ui](https://pub.dev/packages/vesper_player_ui) | Optional player controls and Stage widgets |

## Video presentation and portrait playback

Native display dimensions and per-view content rectangles are separate APIs.
The mobile renderer preserves aspect ratio with centered letterboxing.
See the [video presentation contract](../vesper_player_platform_interface/doc/video-presentation.md)
for control layout, fullscreen state, geometry lifecycle, and PiP.

### DASH sequence startup cache

Playback sequences can warm bounded static DASH SegmentBase startup resources and
reuse them in formal native playback. See the [startup cache contract](../../doc/dash-startup-cache.md)
for budgets, source/credential isolation, platform delivery and warmup-report semantics.
