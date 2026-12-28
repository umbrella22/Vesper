# Changelog

## Unreleased

## 0.16.0 - 2026-12-28

- Reduce allocations when serializing playback queues and planning HLS downloads in the shared Rust runtime.

## 0.15.1 - 2026-12-27

- Build the shared Rust libraries with Rust 1.101.0 and update the DASH manifest parser to quick-xml 0.43.

## 0.15.0 - 2026-12-06

## 0.14.0 - 2026-12-06

## 0.13.0 - 2026-12-03

- Build the optional remux and source normalizer frameworks against FFmpeg 9.1. The corresponding source archive and checksums ship with the release.

## 0.12.1 - 2026-12-03

- Keep Rust and C implementation symbols private in the core framework while preserving the public Swift interface.
- Bound socket reads and back off under write backpressure in the RTSP bridge.
- Interleave separate audio and video tracks by decode timestamp in the optional FFmpeg remux plugin.

## 0.12.0 - 2026-11-26

- Localize `VesperPlayerStage` text from `VesperPlayerKitUI` resources. The
  Stage follows the system language and ships English and Simplified Chinese;
  existing callers keep their signatures and now show Chinese on Chinese
  systems.
- Make `VesperPlayerStageStrings` a public value type with
  `localized()` / `localized(locale:)`. Override Stage text with the new
  `strings:` initializer argument or the `vesperPlayerStageStrings(_:)` modifier;
  an explicit argument takes precedence over the environment value.
- Align Stage text with Android and HarmonyOS: the live badge reads `LIVE`,
  the DVR badge reads `Live with DVR window`, a fixed quality reads `Locked`,
  and the live-edge summary uses `·` as its separator.

## 0.11.0 - 2026-11-23

## 0.10.0 - 2026-11-21

## 0.9.1 - 2026-10-12

- Preserve typed DASH resource failures when AVFoundation copies an SDK error
  into a plain `NSError`, retaining network classification, the original
  message, retry policy and DASH diagnostics under current-source ownership
  checks. Unrelated errors and stale source epochs keep their own classification.
- Run screen-sleep regressions in an application host and synchronize cache
  cleanup and route-error assertions with completion.

## 0.9.0 - 2026-10-11

- Propagate DASH rendition and download recovery failures, retain cancellation
  through preparation, and release native resources after failed registration.
- Reject segmented export when post-processing has not produced a single-file
  output, preserving the source and destination.

## 0.8.0 - 2026-09-29

- Add throwing source sessions, observable preload tasks and awaited handle activation with native epoch correlation.
- Break sequence item/provider APIs to use handles; navigation is explicit and paging boundaries return nil.
- Keep shared preloads independent of sequence observation, enforce monotonic expiry, and terminate sequence FFI JSON strings correctly.

## 0.7.0 - 2026-09-28

- Retain audio-selection evidence, first-frame observations and suspected-stall diagnostics per playback attempt.
- Return an explicit unknown result for unavailable AVPlayer audio decoder queries.
- Reuse bounded DASH SegmentBase sequence startup bytes through the native DASH bridge and local HTTP segment delivery. Preserve warmup task reports in sequence snapshots.

## 0.6.5 - 2026-09-28

### Fixed

- Prevent retry-delay conversion and sleep overflow, including zero-delay
  exponential retries and large explicit delays from native or Flutter hosts.
- Resolve DASH adaptation types from Representation MIME types and effective
  codecs before parsing segment templates.
- Preserve query strings, fragments, and empty path segments in DASH BaseURLs;
  accept day-based durations and decode XML character references once.

## 0.6.4 - 2026-09-21

- Add SwiftUI `VesperPlayerStageSkin`, semantic SF Symbols/custom icon views,
  palette, button roles, timeline/HUD styling, and runtime switching. Public
  skinned action buttons preserve 44 point bounds and SDK accessibility/actions.
- Exclude custom icon descendants from accessibility and preserve a single
  labeled SDK button action. Pass Stage gestures through decorative scrims,
  borders, and HUD content.
- Add separate Stage rendering and touch/accessibility regression test schemes.
- Rebuild consumers with the matching UI framework or Swift package after the
  Stage initializer change. Omitting `skin` restores SDK defaults. See the
  [migration guide](../../doc/stage-skins.md).

## 0.6.3 - 2026-09-20

## 0.6.2 - 2026-09-18

### Fixed

- Restored retained SwiftUI playback surfaces after a temporary fullscreen
  container is dismissed without allowing suspended containers to steal the
  active host.
- Added a device-gated portrait playback regression covering rotated video,
  fullscreen replacement, and inline-surface restoration.

## 0.6.1 - 2026-09-18

## 0.6.0 - 2026-09-17

- Added AVPlayer presentation dimensions and per-view AVPlayerLayer video
  rectangles, with source/host invalidation and SwiftUI geometry callbacks.
- **Breaking:** Stage replaces `isCompactLayout` with `controlLayout`; fullscreen
  state remains independent. Renamed the expanded control-row slot.
- Cancelled gestures on layout changes, restored temporary speed, and exposed
  adjustable timeline accessibility.

- Added controller HDR-output snapshots with independent source/output
  generations, native lifecycle invalidation and stale observation rejection.
  Current output remains `unknown` / `outputObservationUnavailable` until a
  reliable display-output observer is available.

## 0.5.6 - 2026-09-16

## 0.5.5 - 2026-09-16

### Fixed

- Moved playback EventHook disposal off the main thread and bounded Rust
  shutdown; callbacks that exceed the deadline retain their resources.
- Required verified embedded registry handles for mobile native plugins and
  reused loaded instances when opening SourceNormalizer, decoder, and
  FrameProcessor sessions.
- Rejected oversized DASH SegmentTemplate Number format widths before path
  allocation in the shared download planner.

## 0.5.4 - 2026-09-09

### Fixed

- Updated the optional-release policy-drift regression fixture for the FFmpeg
  9.0.1 source lock so the release gate tests the intended exact-version error.

## 0.5.3 - 2026-09-09

### Added

- Added a signed physical-device lifecycle target covering local 720p/1080p,
  network HLS/DASH, Live-DVR, source replacement, and surface recreation.

### Changed

- Moved optional FFmpeg-backed artifacts to the 9.0.1 source lock.

### Fixed

- Redirected DASH fMP4 resources to their HTTPS origins with source headers,
  avoiding AVFoundation custom-URL failures on physical devices.
- Fell back to the temporary directory when the Documents directory is
  unavailable while resolving download state and output paths.

## 0.5.2 - 2026-09-03

### Added

- Added per-player hot performance diagnostics sessions, CADisplayLink and
  AVPlayer pressure sampling, and the optional
  `VesperPlayerPerformanceDiagnostics` SwiftPM product.
- Added SwiftUI Stage slots for non-interactive host content and landscape
  controls, plus an optional state-labelled top-bar navigation action.

### Changed

- Host content renders between the player surface and Stage gestures, does not
  participate in hit testing or accessibility, and is omitted during Picture
  in Picture presentation.

## 0.5.1 - 2026-09-01

## 0.5.0 - 2026-08-29

### Changed

- Native-frame diagnostics now report `selected` until the first frame is
  presented, then transition to `participated`.

## 0.4.3 - 2026-08-17

### Added

- The remote binary Swift package now exports
  `VesperPlayerSourceNormalizerFfmpeg` and `VesperPlayerRemuxFfmpeg` as
  capability-level products over the verified plugin and FFmpeg component
  XCFrameworks.

### Changed

- Stable and prerelease tags are published to the Swift package repository
  after all required archives and checksums are verified.
- Remote consumers select a capability product instead of wiring the local
  seven-product optional package or requesting a nonexistent
  `VesperPlayerFFI` product.

### Fixed

- Private `VesperPlayerKitBridgeShim` imports are emitted as
  implementation-only imports, and the release verifier rejects a Swift ABI
  description that exposes the shim as a public dependency.

## 0.4.2 - 2026-08-16

- Prepared package metadata for the 0.4.2 release.

## 0.4.1 - 2026-08-14

### Breaking Changes

- First-party bundle, dispatch-label, and plugin identities now use the
  `io.github.umbrella22` reverse-DNS root instead of `io.github.ikaros`. The
  Swift package, products, and `VesperPlayerKit` module name are unchanged, but
  persisted `VesperPluginReference` values must be recreated.
- `VesperPlayerController.setSubtitleTrackSelection` is now `async throws` and
  completes only after AVPlayer or the external overlay confirms convergence.
- External subtitle declarations now use `VesperExternalSubtitleSource` and
  `VesperPlayerSource.externalSubtitles`; the previous names are deprecated
  aliases.

### Added

- Added bounded side-loaded SRT, WebVTT, and SSA/ASS parsing with UTF-8, 2 MiB,
  eight-track, and 10,000-cue limits, plus a native subtitle overlay integrated
  with track selection.
- Added `VesperSubtitleStyle` visibility and font scaling for side-loaded and
  embedded AVPlayer subtitles.
- Added canonical catalog/selection subtitle state, requested/confirmed/effective
  selection, structured command errors, and source/item epoch fencing.
- Added per-track support status, bounded diagnostics, catalog revisions, and
  playback-path identifiers to the AVPlayer track catalog.
- Added structured fixed-track selection errors with optional expected catalog
  revision evidence.
- Added tagged-release staging for the seven optional sibling XCFrameworks.
  FFmpeg-backed artifacts are now gated on a compliance archive and the exact
  corresponding versioned FFmpeg source archive in the same release, matched to
  the SHA-256 recorded when each FFmpeg slice was built.

### Changed

- RTMP, RTSP, and HTTP-FLV direct playback fail with explicit capability errors.
- HTTP `.flv` URLs remain progressive unless the protocol is set explicitly.
- Fixed-track requests accept an expected catalog revision and retain
  best-effort variant pinning when AVPlayer cannot prove exact support.
- Subtitle selection uses stable track identities and bounded source/item epoch
  coordination for native confirmation.
- Bundled SourceNormalizer discovery now resolves its signed sibling framework
  executable. The flat-dylib compatibility path was removed.

### Fixed

- Flutter SPI source selection now waits across retries for a stable VOD, live
  DVR, or non-seekable live timeline within one total deadline.
- Flutter SPI seek commands now succeed only after AVPlayer reports a finished
  exact seek for the current command and source epoch. Superseded source and
  seek commands return structured obsolete errors without changing
  `lastError`, and pause cancels pending autoplay during source loading without
  collapsing a zero-position paused snapshot back to ready.
- Playback diagnostics now remove credentials, query parameters, and fragments
  from current-source details, lifecycle and retry logs, HDR evidence, DASH
  network errors, and AVPlayer error-log URLs.
- Foreground-download errors now redact diagnostic URLs while retaining complete
  stale-resource URIs for recovery callbacks and retried requests.
- Release framework archives now hide the static BridgeShim module from public
  and private textual interfaces, share the canonical XCFramework slices, omit
  AppleDouble metadata, and pass an isolated import and link smoke.
- Optional-plugin release verification now rejects undeclared Mach-O dynamic
  dependencies, extra archives and XCFramework slices, empty or altered FFmpeg
  compliance files, cross-slice metadata mismatches, and retired assets left by
  a same-tag release rerun. FFmpeg release staging always rebuilds from source.
- Local audio-only playback no longer waits forever for an AVPlayerLayer video
  frame before starting.
- Explicit automatic subtitle selection can use a default track even when the
  startup policy leaves subtitles disabled by default.
- Native-frame initialization now reports its pending surface state before
  asynchronous plugin diagnostics, so attaching the surface cannot race the
  command readiness contract.

## 0.3.0 - 2026-05-18

### Added

- Added release staging for the optional
  `VesperPlayerFfmpegRuntime.xcframework.zip` and
  `VesperPlayerRemuxFfmpegPlugin.xcframework.zip` artifacts.

### Changed

- The core `VesperPlayerKit.xcframework` remains FFmpeg-free; FFmpeg-backed
  remux support is distributed as separate signable runtime and plugin
  XCFrameworks.

## 0.2.0 - 2026-05-13

### Breaking Changes

- `player-ffi-ios` now reports the same error code and category taxonomy as the
  desktop FFI. Regenerate any downstream native bindings before integrating this
  release.
- `AVAudioSession` activation is shared across Vesper controllers. Disposing one
  controller no longer deactivates the process audio session while another
  Vesper owner is active.
- System audio interruptions and route changes are now reflected in
  `PlayerHostUiState.isInterrupted`; hosts should treat that field as the source
  of truth for interruption UI.
