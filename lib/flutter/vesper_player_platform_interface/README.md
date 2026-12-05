# vesper_player_platform_interface

The shared platform interface for `vesper_player`.

This package defines the cross-platform abstractions, DTOs, and event contracts
used by the federated Flutter plugin. It is intended for platform plugin
authors. Application code should usually depend on `vesper_player` directly.

The [HDR output contract](doc/hdr-output.md) defines optional snapshot output
evidence, unknown-state compatibility, and requirements for future native output
observers. Capability probe results remain separate.

The [native playback diagnostics contract](doc/playback-diagnostics.md) defines
audio input evidence, recoverable audio warnings, and a retained first-frame
observation with an independent monotonic startup duration.

## What This Package Contains

### Platform abstraction

Adapters with independent player gain and mute implement `setVolume` and
`setMuted` and report `supportsSessionVolume`. Snapshots expose the normalized
gain (0–1) and the separate mute flag. An older adapter defaults to
`supportsSessionVolume == false`, gain 1 and mute off.

- `VesperPlayerPlatform`: the abstract base class every platform package must extend
- `VesperPlatformCreateResult`: the result type returned by `createPlayer`
- `VesperBenchmarkConfiguration`: opt-in benchmark capture and console logging settings forwarded by `createPlayer`
- `VesperPlayerRenderSurfaceKind`: Flutter-facing Android render surface preference forwarded by `createPlayer`
- `VesperSourceNormalizerConfiguration`: optional mobile plugin diagnostics / source preflight configuration, disabled by default
- `VesperFrameProcessorConfiguration`: optional mobile FrameProcessor capability diagnostics configuration, disabled by default
- `VesperSystemPlaybackConfiguration`: optional system media session and background audio integration
- `VesperExternalPlaybackAvailability`: AirPlay / Cast route availability DTOs for optional UI and platform packages
- External playback DTOs used by optional Cast / DLNA packages, including route,
  media item, result, and session event models

### Player data models

| Type                             | Description                                                                                                                                                                                                    |
| -------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `VesperPlayerSource`             | Media source definition for local files, remote URLs, HLS, or DASH                                                                                                                                             |
| `VesperPlayerSnapshot`           | Full player state snapshot, including runtime capabilities, current track selection, the effective video variant, raw video-variant observation, fixed-track settling state, resilience policy, and last error |
| `VesperPlayerCapabilities`       | Capability set reported by the active backend, including fine-grained track-selection and ABR support                                                                                                          |
| `VesperTimeline`                 | Playback timeline for VOD, live, and live DVR                                                                                                                                                                  |
| `VesperSeekableRange`            | Seekable range, mainly for DVR windows                                                                                                                                                                         |
| `VesperTrackCatalog`             | Available video, audio, and subtitle tracks                                                                                                                                                                    |
| `VesperMediaTrack`               | Details for a single media track                                                                                                                                                                               |
| `VesperTrackSelection`           | Track selection command: auto, disabled, or explicit track                                                                                                                                                     |
| `VesperTrackSelectionSnapshot`   | Current track selection state                                                                                                                                                                                  |
| `VesperAbrPolicy`                | Adaptive bitrate policy: auto, constrained, or fixed track                                                                                                                                                     |
| `VesperTrackPreferencePolicy`    | Preferred languages and default track preferences                                                                                                                                                              |
| `VesperPlaybackResiliencePolicy` | Top-level buffering, retry, and cache policy                                                                                                                                                                   |
| `VesperBufferingPolicy`          | Buffering policy presets or explicit values                                                                                                                                                                    |
| `VesperRetryPolicy`              | Retry attempts, backoff mode, and delay limits                                                                                                                                                                 |
| `VesperCachePolicy`              | Memory and disk cache policy                                                                                                                                                                                   |
| `VesperPreloadBudgetPolicy`      | Preload budget for concurrency, memory, disk, and warm windows                                                                                                                                                 |
| `VesperBenchmarkConfiguration`   | Opt-in benchmark collection, raw-event buffering, and console logging settings                                                                                                                                |
| `VesperPlayerRenderSurfaceKind`  | Render surface preference: auto, texture view, or surface view                                                                                                                                                |
| `VesperSystemPlaybackConfiguration` | System media session configuration for background audio and platform controls                                                                                                                               |
| `VesperSystemPlaybackControls`   | Compact system media controls, defaulting to 10-second seek back, play-pause, and 10-second seek forward                                                                                                      |
| `VesperSystemPlaybackMetadata`   | Now Playing / notification metadata such as title, artist, artwork, content URI, duration, and live flag                                                                                                      |
| `VesperExternalPlaybackAvailability` | External route availability for AirPlay and Cast                                                                                                                                                          |
| `VesperExternalPlaybackRouteSnapshot` | Active external route identity and state                                                                                                                                                                  |
| `VesperExternalPlaybackRoute` | External route identity reported by optional Cast / DLNA plugins                                                                                                                                              |
| `VesperExternalPlaybackMediaItem` | Media item payload for optional external playback plugins                                                                                                                                                  |
| `VesperExternalPlaybackResult` | Result returned by external playback operations                                                                                                                                                               |
| `VesperExternalPlaybackSessionEvent` | Session event emitted by external playback plugins                                                                                                                                                      |
| `VesperRoutePickerConfiguration`  | Route picker preferences shared by optional UI packages                                                                                                                                                      |
| `VesperPlayerViewport`           | Normalized viewport rectangle used for viewport hints                                                                                                                                                          |
| `VesperViewportHint`             | Visibility hint: visible, near visible, prefetch only, or hidden                                                                                                                                               |
| `VesperPlayerError`              | Playback error with category and retryability metadata                                                                                                                                                         |
| `VesperPlayerCommandException`   | Structured source or seek command failure with preserved native details and obsolete-command detection                                                                                                      |
| `VesperPluginDiagnostic`          | Plugin availability, participation, playback route, fallback reason, capability details, and preserved unknown wire values                                                                                   |

### Player events

| Event type                  | Emitted when            |
| --------------------------- | ----------------------- |
| `VesperPlayerSnapshotEvent` | Player state changes    |
| `VesperPlayerErrorEvent`    | A playback error occurs |
| `VesperPlayerDisposedEvent` | The player is disposed  |

### Download data models

| Type                             | Description                                                                  |
| -------------------------------- | ---------------------------------------------------------------------------- |
| `VesperDownloadConfiguration`    | Download manager configuration                                               |
| `VesperDownloadSource`           | Download source including content format                                     |
| `VesperDownloadProfile`          | Download preferences such as language, tracks, directory, and network limits |
| `VesperDownloadAssetIndex`       | Planned resources, segments, size, version, and checksum metadata            |
| `VesperDownloadTaskSnapshot`     | Snapshot for a single task                                                   |
| `VesperDownloadSnapshot`         | Aggregate snapshot for all tasks                                             |
| `VesperDownloadTaskStatePatch`   | Incremental state update for a single task                                   |
| `VesperDownloadTaskProgressPatch` | Incremental progress update for a single task                               |
| `VesperDownloadProgressSnapshot` | Byte, segment, and ratio-based progress                                      |
| `VesperDownloadError`            | Download-specific error model                                                |
| `VesperDownloadPublicCollection` | Public save target for supported platform export helpers                     |

### Download events

| Event type                            | Emitted when                                      |
| ------------------------------------- | ------------------------------------------------- |
| `VesperDownloadInitialSnapshotEvent`  | A manager starts or a platform forces full sync   |
| `VesperDownloadTaskCreatedEvent`      | A task is created                                 |
| `VesperDownloadTaskUpdatedEvent`      | A compact task, state, or progress update arrives |
| `VesperDownloadTaskRemovedEvent`      | A task is removed                                 |
| `VesperDownloadErrorEvent`            | A download error occurs                           |
| `VesperDownloadExportProgressEvent`   | A native export operation reports progress        |
| `VesperDownloadDisposedEvent`         | The download manager is disposed                  |

### Enums

```dart
VesperPlayerSourceKind
VesperPlayerSourceProtocol
VesperPlaybackState
VesperTimelineKind
VesperPlayerBackendFamily
VesperPlayerRenderSurfaceKind
VesperBackgroundPlaybackMode
VesperSystemPlaybackPermissionStatus
VesperExternalPlaybackRouteKind
VesperMediaTrackKind
VesperTrackSelectionMode
VesperAbrMode
VesperFixedTrackStatus
VesperBufferingPreset
VesperRetryBackoff
VesperCachePreset
VesperPlayerErrorCode
VesperPlayerErrorCategory
VesperViewportHintKind
VesperDownloadContentFormat
VesperDownloadOutputFormat
VesperDownloadState
VesperDownloadPublicCollection
```

## Source lifecycle contract (0.8)

`createSourceSession` and `registerSource` produce opaque session/source
references. Preload methods retain task states independently of a player.
`activateSource` returns the matching source, activation ID and a positive native
playback epoch after readiness and initial intent are applied. Native channels
reject malformed options instead of truncating them into valid limits.

Sequence items and source-provider responses reference registrations. Native
hosts assign cache identity and source revisions; list mutation never starts
playback. Navigation returns a nullable activation at paging/end boundaries.
See the [source lifecycle contract](../../doc/source-lifecycle.md)
for the wire ownership, bounds and capability distinctions.

## Implementing A New Platform Package

Caller configuration decoders reject explicit unknown modes and malformed
collection elements. Optional fields retain their documented defaults when
omitted or null. Track and ABR modes, plugin pipeline modes, system playback
controls, resilience presets, external proxy policies, and external fallback
formats must use recognized tokens; an invalid token does not select an
automatic or disabled mode. Explicit external request-header collections keep
all string entries, including an empty collection; invalid elements do not
restore the default header set.

Download plans preserve every resource, segment, stream, and string identity
reference. A malformed element rejects the entire plan, including recovered
plans, instead of producing a shorter asset graph. Byte-range fields require
integers and never convert malformed values into zero offsets or lengths.
Native channels return decoding failures through their command or download
error path before starting the affected operation.

Download recovery distinguishes a declined or unavailable plan from a failed
provider or malformed response. Android returns provider and response errors
to the awaiting download operation. The iOS plugin exposes those failures
through its download error event while preserving the native
nonthrowing recovery-handler contract. Cancellation and the bounded recovery
timeout retain their existing contracts.

Diagnostic and capability models that define an `unknown` state continue to
preserve unknown wire values as documented. That compatibility contract applies
to observations and does not make invalid caller configuration valid.

Extend `VesperPlayerPlatform` and register your implementation in
`registerWith()`:

```dart
class VesperPlayerMyPlatform extends VesperPlayerPlatform {
  static void registerWith() {
    VesperPlayerPlatform.instance = VesperPlayerMyPlatform();
  }

  @override
  Future<VesperPlatformCreateResult> createPlayer({...}) async {
    // Platform implementation.
  }

  // Implement the remaining abstract members here.
}
```

Methods that remain unimplemented should report `VesperPlayerError` with
`code: VesperPlayerErrorCode.unsupported` and
`category: VesperPlayerErrorCategory.capability`. That keeps capability checks
explicit and lets apps branch on `VesperPlayerCapabilities` instead of
depending on exceptions.

Mobile implementations complete `selectSource`, `seekBy`, `seekToRatio`, and
`seekToLiveEdge` only after native confirmation. Structured failures map to
`VesperPlayerCommandException`; native command details such as `reason`,
`commandReason`, `commandId`, `sourceEpoch`, and boolean `obsolete` remain
available in `details`. An obsolete command must fail its own `Future` without
publishing a terminal error for the current player generation.

Snapshot payloads should also round-trip the backend's current
`VesperPlaybackResiliencePolicy`, `VesperTrackSelectionSnapshot`, and
best-effort `effectiveVideoTrackId`, plus raw `videoVariantObservation`
evidence when the backend can expose bitrate and rendered size directly.
Backends should also provide `fixedTrackStatus` when they can observe
fixed-track convergence directly, so Flutter UI can render the effective
runtime state instead of only optimistic local intent.

`createPlayer` also accepts `renderSurfaceKind` and `benchmarkConfiguration`.
Android platform packages should map `auto` to `SurfaceView` for Flutter 3.47.2+
native video playback and keep explicit `textureView` as the compatibility path
for overlay-heavy or animation-heavy host screens. Native implementations
should forward benchmark settings to the host kit and keep `consoleLogging`
disabled by default.

Mobile plugin configurations are intentionally conservative. SourceNormalizer
`diagnosticsOnly` and `preflightOnly` report plugin diagnostics without changing
the platform source. `preferNormalized` and `requireNormalized` are explicit
normalized-resource modes owned by the Android and iOS host kits; Flutter only
passes configuration and decodes diagnostics. `preferBundled()` and
`requireBundled()` emit the canonical SourceNormalizer
`VesperPluginReference`. The Android embedded registry and iOS host resolver map
that identity to the packaged native artifact. FrameProcessor `diagnosticsOnly`
must report availability without opening frame sessions or marking the plugin
as participated.

Coarse capability fields such as `supportsTrackSelection` or
`supportsAbrPolicy` should not be treated as implicit support for every
fine-grained mode. Platform plugins should populate fields like
`supportsVideoTrackSelection`, `supportsAbrFixedTrack`, and
`supportsAbrMaxResolution` explicitly.

## Related Packages

- `vesper_player`
- `vesper_player_android`
- `vesper_player_ios`

## Video presentation and portrait playback

Native display dimensions and per-view content rectangles are separate APIs.
The mobile renderer preserves aspect ratio with centered letterboxing.
See the [video presentation contract](doc/video-presentation.md)
for control layout, fullscreen state, geometry lifecycle, and PiP.
