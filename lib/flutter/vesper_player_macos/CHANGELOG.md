# Changelog

## Unreleased

## 0.16.0 - 2026-12-28

- Build the Apple Silicon bridge with the new Rust 1.101.0 minimum and remap source paths in release builds.

## 0.15.1 - 2026-12-27

- Build the Apple Silicon bridge with Rust 1.101.0 and Flutter 3.50.4.

## 0.15.0 - 2026-12-06

- Ship the SwiftPM bridge for Apple Silicon (arm64).

## 0.14.0 - 2026-12-06

- Add an opt-in macOS implementation for local and clear HTTP(S) video with an
  AppKit surface, playback rate, session volume and mute, and embedded track
  selection.
- Restore progressive HTTP download tasks across launches and play completed
  files offline.
- Support per-source HTTP playback headers and selectable SRT, WebVTT and
  SSA/ASS subtitles with independent request headers.
- Package the arm64 and x86_64 Vesper bridge for Swift Package Manager.
  The host supplies libmpv.
- Report the first Metal presentation for each load through playback diagnostics.
- Play local static SegmentBase DASH manifests with separate audio and video.
- Return system playback permission and Picture in Picture availability to
  shared hosts, and accept disabling Picture in Picture and clearing a session.
