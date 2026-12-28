# Changelog

## Unreleased

## 0.16.0 - 2026-12-28

- Align the external playback plugin with the 0.16.0 player and platform interface packages.

## 0.15.1 - 2026-12-27

- Update material_ui to ^1.14.0 and the Android MediaRouter integration to 1.9.1.

## 0.15.0 - 2026-12-06

## 0.14.0 - 2026-12-06

## 0.13.0 - 2026-12-03

- Upgrade Android casting to Google Cast 23.0.0 and MediaRouter 1.9.0. The relay uses OkHttp 5.5.1 and the shared FFmpeg 9.1 runtime.

## 0.12.1 - 2026-12-03

## 0.12.0 - 2026-11-26

- Raise `material_ui` to `^1.11.1`.

## 0.11.0 - 2026-11-23

## 0.10.0 - 2026-11-21

## 0.9.1 - 2026-10-12

- Align the Android external-playback and Flutter dependencies with the 0.9.1 SDK.

## 0.9.0 - 2026-10-11

- Align the Android external-playback dependency with the 0.9.0 SDK.
- Propagate external-playback cancellation through native worker and wait
  boundaries, bind HLS/cache stream handles to the token lifetime, and retire
  every token before blocking teardown. Adapted input close is idempotent and
  native session leases reject stale generations.

## 0.8.0 - 2026-09-29

- Align mobile host and Flutter dependencies with the 0.8.0 source lifecycle contract.

## 0.7.0 - 2026-09-28

## 0.6.5 - 2026-09-28

## 0.6.4 - 2026-09-21

## 0.6.3 - 2026-09-20

## 0.6.2 - 2026-09-18

## 0.6.1 - 2026-09-18

## 0.6.0 - 2026-09-17

## 0.5.6 - 2026-09-16

- Raised the minimum supported Flutter toolchain to 3.47.2 and compileSdk to
  37 while retaining minSdk 26.

## 0.5.5 - 2026-09-16

### Changed

- Updated material_ui to 1.3.0 and Android consumer Kotlin tooling to 2.4.20.

### Fixed

- Included Android relay error propagation and DLNA callback ordering fixes.

## 0.5.4 - 2026-09-09

- Updated the Android external-playback host-kit constraint to 0.5.4 while
  retaining the SDK 36-compatible OkHttp 5.4.0 dependency.

## 0.5.3 - 2026-09-09

- Prepared package metadata for the 0.5.3 release.

## 0.5.2 - 2026-09-03

- Prepared package metadata for the 0.5.2 release.

## 0.5.1 - 2026-09-01

- Prepared package metadata for the 0.5.1 release.

## 0.5.0 - 2026-08-29

- Prepared package metadata for the 0.5.0 release.

## 0.4.3-rc.1 - 2026-08-17

- Prepared package metadata for the 0.4.3-rc.1 release.

## 0.4.2 - 2026-08-16

### Fixed

- The matching Android `vesper-player-kit-external-playback` coordinate and
  transitive FFmpeg runtime are now included in stable Maven Central
  publication, so a hosted Flutter application can resolve the package without
  a Vesper source checkout.

## 0.4.1 - 2026-08-14

### Breaking Changes

- The Android plugin package and all external-playback channels now use the
  `io.github.umbrella22` reverse-DNS root. No old channel aliases are
  registered.
- The external playback Flutter package now requires Flutter 3.44.0 or newer.

### Changed

- Material widgets are imported through the official `material_ui` package.
- The `material_ui` dependency now uses the stable 1.0 release.
- Android build tooling now uses Kotlin 2.4.10 and kotlinx.coroutines 1.11.0;
  the native external-playback host uses AndroidX AppCompat 1.8.0 and OkHttp
  5.4.0.

### Fixed

- Android resource merging no longer contributes an unused route-theme alias
  that could resolve through an inheritance cycle with the native host kit.

## 0.3.0 - 2026-05-18

### Changed

- Android now calls the consolidated
  `vesper-player-kit-external-playback` Kotlin facade while keeping the Dart API
  unchanged.
- The Android route button platform view now uses
  `VesperExternalRouteButton` from the external-playback AAR.

## 0.2.0 - 2026-05-13

### Breaking Changes

- External playback DTOs are now defined by
  `vesper_player_platform_interface`. Import
  `package:vesper_player/vesper_player.dart` or
  `package:vesper_player_platform_interface/vesper_player_platform_interface.dart`
  for `VesperExternalPlaybackRoute`, `VesperExternalPlaybackMediaItem`,
  `VesperExternalPlaybackResult`, and `VesperExternalPlaybackSessionEvent`.
- The external-playback package no longer owns duplicate public DTO
  definitions.
- The Android plugin manifest no longer enables app-wide cleartext traffic.
  Hosts that use DLNA discovery or local relay URLs must declare their own
  manifest or network-security cleartext policy.
