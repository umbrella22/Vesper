# Changelog

## Unreleased

## 0.16.0 - 2026-12-28

- Update the optional source normalizer to the 0.16.0 Android and SwiftPM artifacts.

## 0.15.1 - 2026-12-27

- Align Android and SwiftPM source normalizer dependencies with the updated native kits.

## 0.15.0 - 2026-12-06

## 0.14.0 - 2026-12-06

## 0.13.0 - 2026-12-03

- Use the shared FFmpeg 9.1 runtime for Android and iOS source normalization.

## 0.12.1 - 2026-12-03

## 0.12.0 - 2026-11-26

- Add an opt-in `VESPER_FLUTTER_IOS_LOCAL_KIT` environment variable for repository
  development. When set to a local `VesperPlayerKit` package path, the SwiftPM
  manifest resolves that package instead of the remote binary release; published
  builds leave it unset and are unchanged.

## 0.11.0 - 2026-11-23

## 0.10.0 - 2026-11-21

## 0.9.1 - 2026-10-12

- Align native SourceNormalizer and Flutter dependencies with the 0.9.1 SDK.

## 0.9.0 - 2026-10-11

- Align native SourceNormalizer dependencies with the 0.9.0 SDK.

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

- Updated native SourceNormalizer constraints to 0.5.5 with retained verified
  plugin instances; Android consumer Kotlin tooling now uses 2.4.20.

## 0.5.4 - 2026-09-09

- Updated the native source-normalizer plugin constraints to 0.5.4 with the
  FFmpeg 9.0.1 source lock.

## 0.5.3 - 2026-09-09

- Prepared package metadata for the 0.5.3 release.

## 0.5.2 - 2026-09-03

- Prepared package metadata for the 0.5.2 release.

## 0.5.1 - 2026-09-01

- Prepared package metadata for the 0.5.1 release.

## 0.5.0 - 2026-08-29

- Prepared package metadata for the 0.5.0 release.

## 0.4.3-rc.1 - 2026-08-17

### Changed

- Android now resolves the hosted SourceNormalizer AAR with its same-version
  core and shared FFmpeg runtime closure.
- iOS now resolves the exact remote
  `VesperPlayerSourceNormalizerFfmpeg` capability product; pub staging no
  longer copies local optional XCFrameworks.
- The iOS SwiftPM product is dynamic so optional FFmpeg frameworks remain
  discoverable by the native plugin loader instead of being linked by the host
  executable.

## 0.4.2 - 2026-08-16

- Prepared package metadata for the 0.4.2 release.

## 0.4.1 - 2026-08-14

- The Android plugin package and bundled SourceNormalizer plugin identity now
  use the `io.github.umbrella22` reverse-DNS root. Existing serialized plugin
  references using `io.github.ikaros` must be recreated.
- Aligned package and Android plugin metadata with the Vesper 0.4 package
  family.
- Android build tooling now uses Kotlin 2.4.10.
- Changed the iOS SPM package to depend on the canonical
  `VesperPlayerSourceNormalizerFfmpegPlugin` product. Flutter App targets embed
  and sign its framework and the FFmpeg component frameworks as top-level
  siblings.
- Tagged iOS releases now publish the SourceNormalizer framework as part of the
  seven-XCFramework optional set, gated on the FFmpeg compliance archive and
  exact corresponding source archive.

## 0.3.0

- Adds optional native dependency wiring for the FFmpeg SourceNormalizer plugin.
