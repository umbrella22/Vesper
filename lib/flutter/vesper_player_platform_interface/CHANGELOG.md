# Changelog

## Unreleased

## 0.16.0 - 2026-12-28

- Align the platform interface with the 0.16.0 host packages. The Dart contracts are unchanged.

## 0.15.1 - 2026-12-27

- Test the shared contracts with Flutter 3.47.2 and 3.50.4.

## 0.15.0 - 2026-12-06

## 0.14.0 - 2026-12-06

- Add `supportsSessionVolume`, snapshot gain and mute state, and platform
  commands for controlling session audio.
- Expose native stall-policy and system playback support in player capabilities.
- Recognize `metalDrawablePresented` and `flutterTextureAcquired` in first-frame
  observations and expose desktop video texture IDs to the shared view.

## 0.13.0 - 2026-12-03

## 0.12.1 - 2026-12-03

## 0.12.0 - 2026-11-26

## 0.11.0 - 2026-11-23

## 0.10.0 - 2026-11-21

## 0.9.1 - 2026-10-12

- Align the platform-interface package version with the 0.9.1 SDK.

## 0.9.0 - 2026-10-11

- Align the platform-interface package version with the 0.9.0 SDK.

## 0.8.0 - 2026-09-29

- Add source session, registration, preload and activation channel contracts with opaque references and strict result decoding.
- Replace host-built sequence cache identities/resolved-source DTOs with accepted source references.
- Navigation returns correlated activation results; list mutation remains separate.

## 0.7.0 - 2026-09-28

- Add typed audio diagnostics, first-frame and suspected-stall observations, retained terminal-error context, and audio-decoder probe request/results.
- Preserve unknown capability and event values; old hosts without audio probing return an explicit unknown result.

## 0.6.5 - 2026-09-28

## 0.6.4 - 2026-09-21

## 0.6.3 - 2026-09-20

## 0.6.2 - 2026-09-18

## 0.6.1 - 2026-09-18

## 0.6.0 - 2026-09-17

- Added media-only `VesperVideoPresentation`, per-view
  `VesperVideoSurfaceGeometry`, and `VesperVideoRect` contracts.

- Added optional HDR output evidence to player snapshots, with independent
  dynamic-range state and format, observation identity, and unknown fallback.
  Capability probes retain their existing semantics.

## 0.5.6 - 2026-09-16

- Raised the minimum supported Flutter toolchain to 3.47.2.

## 0.5.5 - 2026-09-16

- Updated package metadata for the synchronized 0.5.5 Flutter release.

## 0.5.4 - 2026-09-09

- Updated package metadata for the synchronized 0.5.4 Flutter release.

## 0.5.3 - 2026-09-09

- Prepared package metadata for the 0.5.3 release.

## 0.5.2 - 2026-09-03

## 0.5.1 - 2026-09-01

## 0.5.0 - 2026-08-29

### Added

- Added typed plugin diagnostic playback routes and fallback fields through
  `VesperPluginPlaybackRoute`, while preserving unknown route values for
  forward-compatible host diagnostics.

## 0.4.3-rc.1 - 2026-08-17

- Prepared package metadata for the 0.4.3-rc.1 release.

## 0.4.2 - 2026-08-16

- Prepared package metadata for the 0.4.2 release.

## 0.4.1 - 2026-08-14

### Added

- Added `VesperSubtitleStyle`, `VesperExternalSubtitleSource`, canonical
  subtitle catalog/selection state, requested/confirmed/effective selection,
  `VesperSubtitleException`, and the `setSubtitleStyle` platform contract.
- Added `VesperTrackSupport`, catalog revision and playback-path fields, raw
  unknown-value preservation, and `VesperFixedTrackSelectionException`.
- Added RTMP, RTSP, and HTTP-FLV source protocol values. HTTP `.flv` inference
  remains progressive; explicit live sources use `VesperPlayerSource.flvLive`.
- Added `VesperPlayerCommandException` for structured mobile source and seek
  failures, including preserved native details and obsolete-command detection.

### Breaking Changes

- The shared platform interface now requires Flutter 3.44.0 or newer.
- Android platform implementations should treat `renderSurfaceKind: auto` as
  `SurfaceView` and reserve `textureView` for explicit compatibility opt-in.
- `requestPictureInPicture` now accepts a nullable configuration so a request
  without overrides preserves the previously applied Picture in Picture
  configuration.
- `VesperPlayerSource.externalSubtitles` is the canonical external subtitle
  field. `VesperSubtitleSideLoad` and `subtitleConfigurations` remain deprecated
  migration aliases.

### Added

- Added shared Picture in Picture configuration, availability, error, and event
  DTOs for system-player PiP integrations.

### Changed

- `setAbrPolicy` carries an optional expected catalog revision; fixed-track
  capability failures decode to a stable typed exception without treating
  missing support evidence as confirmed unsupported.
- Mobile source and seek platform methods now define native completion
  semantics. Obsolete commands fail only their originating future and must not
  publish a terminal error for the active generation.

## 0.3.0 - 2026-05-18

- Prepared package metadata for the 0.3.0 release.

## 0.2.0 - 2026-05-13

### Breaking Changes

- This package is now the single source for optional external-playback DTOs:
  `VesperExternalPlaybackRoute`, `VesperExternalPlaybackMediaItem`,
  `VesperExternalPlaybackResult`, and `VesperExternalPlaybackSessionEvent`.
  Platform packages must not publish duplicate public DTO definitions for those
  contracts.
