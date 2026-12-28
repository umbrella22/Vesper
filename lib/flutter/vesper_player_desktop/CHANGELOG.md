# Changelog

## Unreleased

## 0.16.0 - 2026-12-28

- Require Rust 1.101.0 for source builds of the Linux and Windows bridges and remap source paths in release builds.

## 0.15.1 - 2026-12-27

- Build the Linux and Windows bridges with Rust 1.101.0 and verify integration with Flutter 3.50.4.

## 0.15.0 - 2026-12-06

- Publish the Linux and Windows x64 and arm64 bridges together on pub.dev.
  GitHub Releases also provides an adapter ZIP for each target.

## 0.14.0 - 2026-12-06

- Add an opt-in Linux and Windows Flutter texture for clear SDR playback with
  host-supplied libmpv. The source package builds or accepts a staged Rust bridge.
- Support seeking, playback speed, per-player volume and mute, track selection,
  progressive HTTP headers and local static DASH.
