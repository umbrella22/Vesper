# Changelog

## Unreleased

## 0.16.0 - 2026-12-28

- Avoid repeated preloads on Android by keeping sequence warmup IDs within the positive `Long` range.
- Reduce allocations when serializing queue snapshots and planning HLS downloads.

## 0.15.1 - 2026-12-27

- Update Media3 to 1.11.2, AndroidX Core to 1.20.0, Activity to 1.13.1 and MediaRouter to 1.9.1. The Compose example uses Fragment 1.9.2.
- Build the JNI bridge with Rust 1.101.0 and jni 0.22.5.

- Update Compose BOM to 2026.12.00, Gradle Wrapper to 9.9.4, and test dependency org.json:json to 20261213.

## 0.15.0 - 2026-12-06

## 0.14.0 - 2026-12-06

## 0.13.0 - 2026-12-03

- Build the AARs with Kotlin 2.4.21. Kotlin consumers need a compiler that reads Kotlin 2.4 metadata. The minimum Android API level is 26.
- Upgrade Cast to 23.0.0, MediaRouter to 1.9.0, and OkHttp to 5.5.1. The optional FFmpeg runtime uses the signed FFmpeg 9.1 release.

## 0.12.1 - 2026-12-03

- Preserve the previous download state when a snapshot write is interrupted.
- Package the matching Rust JNI library in Debug, Release, and Profile AARs during mixed-variant builds.
- Interleave separate audio and video tracks by decode timestamp in the optional FFmpeg remux plugin.
- Upgrade the Android SDK and Compose example builds to Gradle 9.9.2 with AGP 9.1.1.

## 0.12.0 - 2026-11-26

## 0.11.0 - 2026-11-23

## 0.10.0 - 2026-11-21

## 0.9.1 - 2026-10-12

- Synchronize relay resource-close and cancellation-isolation regression
  assertions with the server cleanup callback.
- Align native and optional-plugin publication versions with the 0.9.1 SDK.

## 0.9.0 - 2026-10-11

- Resolve the latest OpenSSL 3.5 LTS and libxml2 2.15 patches even with older
  archives cached. Download new versioned sources and invalidate dependency
  and FFmpeg build receipts on patch or source changes; retain offline cache
  fallback and explicit exact-version reproduction.
- Reject segmented download export when post-processing produces no single-file
  output, preserving the manifest and any existing destination.
- Propagate external-playback cancellation through native worker and wait
  boundaries, bind HLS/cache stream handles to the token lifetime, and retire
  every token before blocking teardown. Adapted input close is idempotent and
  native session leases reject stale generations.
- Configure Maven signing with an empty password for unencrypted keys when
  no passphrase is supplied.

## 0.8.0 - 2026-09-29

- Add independent source sessions, handle registration, bounded preloading and awaited activation with native epoch correlation.
- Break sequence item/provider APIs to use handles; list mutation and source acceptance no longer start playback.
- Preserve leases on ordinary close, reject expiry/invalidation, and bound physical preload work through cancellation.

## 0.7.0 - 2026-09-28

- Retain audio format, decoder and first-frame observations per playback attempt.
- Add configurable suspected-stall observations and profile-aware audio decoder probes.
- Reuse bounded DASH SegmentBase sequence startup bytes in the formal Media3 data source, respecting cache policy, credentials and source revisions.

## 0.6.5 - 2026-09-28

### Fixed

- Normalize buffer thresholds at the Media3 boundary so custom minimum
  buffers below playback thresholds no longer prevent initialization.
- Use bounded integer retry backoff to preserve zero and large delays
  without overflow, floating-point rounding, or NaN failures.

## 0.6.4 - 2026-09-21

- Add Compose `VesperPlayerStageSkin`, semantic vector/custom icon rendering,
  palette, button roles, timeline/HUD styling, and runtime switching. Public
  skinned action buttons preserve 48 dp bounds and SDK accessibility/actions.
- **Breaking binary change:** recompile consumers for the extended Stage
  signature. Existing source calls may omit `skin` for SDK defaults. See the
  [migration guide](../doc/stage-skins.md).

## 0.6.3 - 2026-09-20

### Fixed

- Reject unsupported Android ABIs and 32-bit processes before player JNI
  initialization, preserving actionable errors across repeated creation
  attempts. Errors include the required ABI and runtime architecture details.
- Clarified the arm64-only requirement in the Android package documentation.

## 0.6.2 - 2026-09-18

## 0.6.1 - 2026-09-18

## 0.6.0 - 2026-09-17

- Added native display dimensions and per-view picture rectangles, plus Compose
  geometry callbacks. Centered aspect fit remains the rendering contract.
- **Breaking:** Stage now requires independent `controlLayout` and `isFullscreen`;
  renamed `landscapeControlBarLeading` to `expandedControlBarLeading`.
- Cancelled Stage gestures on layout changes, exposed timeline accessibility
  adjustment, cleared detached geometry, and confined stop to the main thread.

- Added controller HDR-output snapshots with independent source/output
  generations, native lifecycle invalidation and stale observation rejection.
  Current output remains `unknown` / `outputObservationUnavailable` until a
  reliable display-output observer is available.

## 0.5.6 - 2026-09-16

### Fixed

- Treated unavailable display HDR capabilities as an empty capability set for
  compatibility with the Android 37 SDK annotations.

### Changed

- Raised compileSdk to 37 for Lifecycle 2.11 while retaining minSdk 26 and
  targetSdk 36 for Android 8.0 and newer device compatibility.

## 0.5.5 - 2026-09-16

### Fixed

- Routed mobile native plugins through verified embedded registries and
  retained the loaded instances throughout active sessions.
- Reported relay JNI errors and panics as failures instead of successful EOF.
- Moved DLNA callbacks outside route locks and preserved the final route
  snapshot during concurrent stop, reentrant callbacks, and listener errors.
- Bounded EventHook teardown and rejected oversized DASH Number format widths.

### Changed

- Updated Media3 to 1.11.1, Lifecycle to 2.11.0, AGP to 9.1.1, and consumer
  Kotlin tooling to 2.4.20. Published AAR metadata retains Kotlin 2.2.10.
- Retained the SDK 36-compatible Core, Compose BOM, and OkHttp versions.

## 0.5.4 - 2026-09-09

### Fixed

- Restored the Kotlin 2.2.10 compiler baseline for published AAR metadata,
  preserving compatibility with raw AGP 9.1 consumers and Flutter hosts.

## 0.5.3 - 2026-09-09

### Added

- Added physical-device lifecycle, background, process-recovery, Live-DVR, and
  bounded video-frame metadata diagnostics coverage.

### Changed

- Aligned Compose tooling on Kotlin 2.4.10, retained the SDK 36-compatible
  OkHttp 5.4.0 release, and moved
  optional FFmpeg-backed artifacts to the 9.0.1 source lock.

### Fixed

- Bypassed the media cache for live HLS manifest reloads and added bounded
  recovery when playback falls behind the live window.
- Persisted source, protocol, and download format values through explicit wire
  numbers instead of Kotlin enum ordinals.

## 0.5.2 - 2026-09-03

### Added

- Added per-player hot performance diagnostics sessions, Android FrameMetrics
  sampling, and the optional
  `vesper-player-kit-performance-diagnostics` Maven artifact.
- Added Compose Stage slots for non-interactive host content and landscape
  controls, plus an optional state-labelled top-bar navigation action.

### Changed

- Host content renders between the player surface and Stage gestures and is
  omitted during Picture in Picture presentation.

## 0.5.1 - 2026-09-01

## 0.5.0 - 2026-08-29

### Added

- Added physical-device acceptance coverage for timeline drag gestures, Dolby
  Vision playback, and Widevine playback routes.

### Changed

- Upgraded the library and Compose host toolchain to Gradle 9.7.1.
- Native-frame diagnostics now report participation only after presented frame
  counters advance.

### Fixed

- Made Compose timeline taps and drags use the current measured width and
  callbacks, avoiding stale gesture state during layout and recomposition.
- Scoped DLNA device-description caching and fetch coalescing to the active
  Android network binding, and made discovery abort when socket binding fails.
- Cleared transient retry status text when playback resumes successfully.

## 0.4.3 - 2026-08-17

### Added

- Added `vesper-player-kit-source-normalizer-ffmpeg` and
  `vesper-player-kit-remux-ffmpeg` to Maven Central publication. Both depend on
  the same-version core kit and shared FFmpeg runtime and carry only plugin
  glue, registry, and profile metadata.

### Changed

- Stable and prerelease tags publish the same seven-coordinate closure; an RC
  uses its exact `MAJOR.MINOR.PATCH-rc.N` Maven version.
- Android sample verification now requires SourceNormalizer, remux,
  FrameProcessor, relay, the shared FFmpeg runtime, matching profile receipts,
  plugin registries, and valid arm64 ELF payloads.

## 0.4.2 - 2026-08-16

### Fixed

- Stable Maven Central publication now includes
  `vesper-player-kit-external-playback` and its same-version
  `vesper-player-kit-ffmpeg-runtime` dependency instead of leaving the public
  external-playback coordinate unavailable.
- Maven staging now validates the complete internal dependency graph, uses
  LGPL metadata for the FFmpeg runtime POM, and builds a hosted Android
  application against the published external-playback coordinate.

SourceNormalizer, offline remux, Decoder, and FrameProcessor artifacts remain
opt-in and are not part of this default Maven dependency closure.

## 0.4.1 - 2026-08-14

### Breaking Changes

- Maven coordinates now use `io.github.umbrella22.vesper`, and all Kotlin,
  manifest, and JNI package identities moved from `io.github.ikaros` to
  `io.github.umbrella22`. There are no package aliases; update imports and
  manifest class names and rebuild `libvesper_player_android.so` with the host
  kit because JNI entry points encode the Kotlin package name.
- `VesperPlayerController.setSubtitleTrackSelection` is now suspending and
  completes only after Media3 confirms the requested selection.
- External subtitle declarations now use `VesperExternalSubtitleSource` and
  `VesperPlayerSource.externalSubtitles`; the previous names are deprecated
  aliases.

### Added

- Added side-loaded SRT, WebVTT, and SSA/ASS subtitle configurations, Media3 cue
  rendering in the native surface host, and `VesperSubtitleStyle` visibility /
  font scaling.
- Added explicit RTMP, RTSP, and HTTP-FLV source protocol DTOs; RTMP remains an
  explicit unsupported operation in the stable host kit.
- Added canonical catalog/selection subtitle state, requested/confirmed/effective
  selection, structured errors, source/command generation fencing, and isolated
  per-subtitle request headers.
- Added per-track support status and bounded diagnostics, catalog revisions, and
  playback-path identifiers to the native track catalog.
- Added structured fixed-track rejection errors with optional expected catalog
  revision evidence.

### Changed

- Android host modules now build with Kotlin 2.2.10, matching the compiler
  embedded in Android Gradle Plugin 9.1, plus Media3 1.11.0,
  kotlinx.coroutines 1.11.0, AndroidX AppCompat 1.8.0, Lifecycle 2.10.0,
  Compose BOM 2026.06.01, and OkHttp 5.4.0.
- HTTP `.flv` URLs infer progressive playback; use `VesperPlayerSource.flvLive`
  when the source is explicitly an HTTP-FLV live stream.
- Fixed-track requests revalidate the current Media3 track support before
  creating an override and leave playback state unchanged when rejected.
- Only fixed-track rejections use `VesperFixedTrackSelectionException`;
  generic ABR command failures retain their runtime error taxonomy.
- Subtitle selection waits for the exact stable-id TEXT track and confirms the
  applied selection within one bounded deadline.

### Fixed

- Instrumentation JNI libraries now stage under the host-kit project directory
  even when a Flutter consumer redirects Gradle build outputs, keeping the Rust
  CLI's module-owned publication boundary intact.
- External-playback theme attributes that require API 29 are now isolated in
  `values-v29`, so resource validation remains compatible with the API 26 floor.
- Pausing during an in-flight source load now cancels pending autoplay.
- Async source and seek commands now complete only after Media3 publishes
  command readiness or seek completion for the current source generation;
  superseded commands return structured obsolete failures without changing the
  active `lastError`.
- Delayed Media3 TEXT-track visibility no longer produces an early
  `subtitle_track_not_found` result when the target becomes selectable within
  the command deadline.
- Fixed-track capability details are retained when native errors cross the
  JNI and host-kit boundaries.

## 0.3.0 - 2026-05-18

### Breaking Changes

- Cast, DLNA, relay, and relay FFmpeg modules were consolidated into
  `vesper-player-kit-external-playback`. Public APIs now live under
  `io.github.ikaros.vesper.player.android.external`.

### Added

- Added release AAR staging for `vesper-player-kit-compose-ui`,
  `vesper-player-kit-external-playback`, and
  `vesper-player-kit-ffmpeg-runtime`.
- Added `VesperExternalPlaybackController` with `StateFlow` routes and
  `SharedFlow` events for unified external playback integration.

## 0.2.0 - 2026-05-13

### Breaking Changes

- JNI, bridge, and `Native*` payload types are internal implementation details.
  Host apps should use `VesperPlayerController`, `VesperPlayerSource`,
  `VesperTrackSelection`, `VesperVideoSurfaceKind`, and the download/preload
  facades.
- `VesperPlayerController.backend` has been removed. Use
  `VesperPlayerController.backendFamily` and `VesperPlayerBackendFamily` when
  code needs to distinguish the Android host-kit backend from the fake preview
  backend.
- The Gradle `check` lifecycle now includes `checkPublicApiSurface`, which fails
  if bridge, JNI, or `Native*` implementation declarations are made public again.
- `NativeVideoSurfaceKind` was replaced by `VesperVideoSurfaceKind` in public
  controller and Compose factory APIs.
- The DLNA and relay AARs no longer enable global cleartext traffic. Hosts that
  relay local-network HTTP URLs must opt in explicitly in their app manifest or
  network security configuration.
- `vesper-player-kit-compose` no longer applies rounded corners, black
  backgrounds, or outlines to the player surface. Use
  `vesper-player-kit-compose-ui` or host-side Compose styling for visuals.

### Fixed

- DLNA discovery publishes route updates only while the current discovery
  generation is active. A device description fetch that completes after `stop()`
  or after a restart is ignored.
- The SSDP NOTIFY listener prefers port 1900 with address reuse enabled. If
  another process already owns that port, discovery records a diagnostic and
  continues with an ephemeral listener while active M-SEARCH polling remains
  available.
