# Vesper Player for macOS

This experimental federated implementation lets a Flutter macOS app use
`VesperPlayerController` and `VesperPlayerView` with the desktop libmpv
runtime. Add `vesper_player_macos` and `vesper_player` from pub.dev as direct
dependencies at the same release version. Flutter registers both its Dart
adapter and its Swift plugin automatically.

The player accepts local video paths, file URLs and clear HTTP(S) video URLs.
It supports play, pause, stop, seek, rate changes, session volume, mute,
video and audio track selection, embedded subtitles and external subtitle files.
The native view follows the controller across attachment,
window resize and display changes. The controller owns playback until disposal.
A second source selection supersedes an open in progress.

Read `controller.capabilities.supportsSessionVolume` before enabling audio
controls. `await controller.setVolume(0.4)` sets session gain between 0 and 1.
`await controller.setMuted(true)` keeps that gain for unmute. Both values
survive source replacement and are available as `snapshot.volume` and
`snapshot.muted`.

The preview covers clear local and progressive HTTP(S) video and the local
static DASH profile described below. Bandwidth-based adaptation, live DASH,
DRM, preload, system media controls and casting are outside its supported scope.

Create a macOS controller with the default playback policies. Cross-platform
hosts can check `controller.capabilities.supportsPlaybackStallPolicy` before
setting a native stall policy and `supportsSystemPlayback` before configuring a
system media session. Both flags are false on macOS. The permission query
returns `notRequired`. TV interfaces can disable Picture in Picture and clear
the system session during teardown.

The AppKit view presents frames using Core Image and Metal. PQ and HLG inputs
retain their encoded 16-bit channels and color primaries until color conversion.
The layer uses floating-point extended linear Display P3 on EDR displays and
sRGB on SDR displays. Output snapshots identify the current drawable and display
generation. The software-render route in the desktop runtime caps frame size at
1920 by 1080 in landscape or 1080 by 1920 in portrait.

For each source load, `snapshot.playbackDiagnostics.firstFrame` and
`VesperPlayerFirstFrameEvent` report `metalDrawablePresented` when Metal
confirms the first video drawable reached the display. The elapsed time starts
at the native open and includes time waiting for a view to attach. Reattaching
the view preserves this observation. Selecting a source starts a new epoch. On virtual displays that report a zero
Metal presentation timestamp, playback can advance while this observation remains
absent. Use the playback state and timeline for transport controls.

## Playback headers and external subtitles

```dart
final source = VesperPlayerSource.remote(
  uri: videoUrl,
  headers: {'Authorization': 'Bearer $videoToken'},
  externalSubtitles: [
    VesperExternalSubtitleSource(
      id: 'english',
      uri: captionUrl,
      mimeType: VesperExternalSubtitleSource.mimeWebvtt,
      language: 'en',
      label: 'English',
      headers: {'Authorization': 'Bearer $captionToken'},
      isDefault: true,
    ),
  ],
);
await controller.selectSource(source);
await controller.setSubtitleTrackSelection(const VesperTrackSelection.track('english'));
await controller.setSubtitleTrackSelection(const VesperTrackSelection.disabled());
```

Media and each remote subtitle use their own header map, including when they
share a URL. Same-origin redirects retain configured headers. A change of
scheme, host or effective port drops them for the rest of that redirect chain.
Progressive video streams while it opens and seeks with byte ranges when the
server supports them. The transport manages `Host`, `Connection`,
`Content-Length`, `Transfer-Encoding`, `Range` and `Accept-Encoding`.

Declare SRT, WebVTT or SSA/ASS tracks with a local path, file URL or HTTP(S)
URL. Each track can be up to 2 MiB. IDs must be unique within a source, and
at most one track can be the default. The preview loads up to eight in
declaration order, reserving a slot for the declared default. With more
tracks, playback continues and `snapshot.subtitleState` reports the
advertised and selectable counts and a catalog error. A playable, non-forced default is
selected at open and on an explicit `auto()` request. Select any available
track by its catalog ID. `disabled()` hides subtitles. The effective ID is in
`snapshot.trackSelection.effectiveSubtitleTrackId`.

A failed subtitle fetch leaves the video and other readable tracks available.
`snapshot.subtitleState.catalogError` identifies the failed track. Selecting an
absent ID raises `VesperSubtitleException`. Selecting a new source retires the
previous source's credentials, subtitle catalog and pending subtitle requests.

## Local on-demand DASH playback

Use `VesperPlayerSource.localDash` for an app-generated MPD. The macOS
implementation reads a static, single-period manifest with a known duration.
Each video or audio representation must have a unique ID, a codec, a
self-contained MP4 resource on HTTP(S), and a `SegmentBase` with initialization
and index ranges. An audio-only MPD opens on the audio adaptation set marked
with the DASH `main` role, or the first audio representation when none is
marked. Playback, seeking and track selection work with an empty video catalog.
The first-frame observation stays empty until a video source presents a frame.
Alternate `BaseURL` elements on a representation are tried in order if the initial
HTTP open fails. The host applies the source's public media headers to each
declared location. An HTTP redirect to another origin drops those headers.

Local MPDs may provide `User-Agent`, `Accept`, `Accept-Language`, `Origin` and
`Referer`. The last two must contain only an HTTP(S) origin, with an optional
trailing slash. Keep account credentials in the app's media resolver.

After opening the source, check
`snapshot.capabilities.supportsDashManifestTrackCatalog`. The video and audio
catalogs retain the representation IDs from the MPD. Pass a catalog ID to
`setVideoTrackSelection` or `setAudioTrackSelection` and read
`snapshot.effectiveVideoTrackId` or `snapshot.trackSelection.audio.trackId`
to observe the selection. Automatic video selection restores the first video
representation. Selecting another source or disposing the controller cancels
a pending track open.

## Offline downloads

`VesperDownloadManager` stores tasks under
`~/Library/Application Support/<bundle identifier>/Downloads/` by default.
Pass an absolute `VesperDownloadConfiguration.baseDirectory` to use another
directory. Each directory permits one active manager. The `tasks/` directory
contains an atomically replaced record per task. Media files live in
`media/<asset ID>/`.

Opening the same directory restores completed tasks and marks interrupted
transfers as paused. Resume the task to continue. For progressive HTTP files
of known length larger than 1 MiB, a server that honors byte-range requests
can resume from the prefix on disk. A server that returns the whole file
requires a full transfer. After completion, open `assetIndex.completedPath`
as a local source for offline playback. Removing the task also removes its
managed media.

The preview download manager accepts clear sources with empty request headers.
The windowed download regression covers clear progressive video. The Flutter
bridge uses automatic download planning and packages the Vesper runtime
without the FFmpeg remux plugin.

## Build the example

Use Flutter 3.47.2 or newer, Xcode, the repository's Rust toolchain, cbindgen
and a shared libmpv with client API major 2, minor 5 or newer. The Swift
package sets a macOS 12 deployment target. The operating systems and CPU
architectures your app can run on also depend on the libmpv build you supply.
Run the following commands from the repository root.

```sh
rustup target add aarch64-apple-darwin
./scripts/flutter/build-macos-bridge.sh
./scripts/vesper flutter local-overrides --include-optional-plugins
cd examples/flutter-host
flutter pub get
flutter build macos --release
open build/macos/Build/Products/Release/flutter_host.app
```

To open a video at launch, append `--args "/absolute/path/to/video.mkv"` to
the `open` command when starting a new instance. An HTTP(S) URL also works.
The [example host](../../../examples/flutter-host/README.md#macos-window)
includes a file picker, file drops, recent media and a download library.

The release script builds and signs the arm64 bridge. For a local source
build, `--host-only` selects the build machine's architecture. Xcode embeds the bridge via Swift Package Manager.

The example loads libmpv from the host. Its runner uses a local development
configuration without App Sandbox so it can load the Homebrew installation
and its dependencies. The runtime searches the app's `Contents/Frameworks`
first, followed by Homebrew and the system loader. `VESPER_LIBMPV_PATH` can
select a particular library when set for the app process. A self-contained
distributor must supply a compatible libmpv and its complete, signed dependency
set, with the notices and source required by that build. The bridge staging
script builds only Vesper code.

## Consume the preview from another app

Run `flutter pub get` with the [desktop dependencies](https://github.com/umbrella22/Vesper/blob/main/lib/flutter/vesper_player/README.md#desktop-playback).
SwiftPM embeds the Apple Silicon bridge included in the hosted macOS package.
For Flutter projects that still request both Mac architectures, add
`EXCLUDED_ARCHS[sdk=macosx*] = x86_64` to `macos/Runner/Configs/AppInfo.xcconfig`.
Version 0.14.0 includes the last universal macOS package.
For SDK development, stage the packages and point the app's root
`pubspec_overrides.yaml` at the matching staged directories for those two
packages, `vesper_player_platform_interface`, `vesper_player_android` and
`vesper_player_ios`.

For a sandboxed host, embed your libmpv as
`Contents/Frameworks/libmpv.2.dylib`, relocate its non-system library
references into the app, and sign the nested code before signing the app.
Enable the outgoing network entitlement for remote media and downloads.
Installing Homebrew mpv on the developer's Mac alone does not supply the
runtime to a sandboxed application.

Run the release rehearsal on macOS with Python 3 and Homebrew ffmpeg and mpv.
It creates a fresh Flutter app in a temporary directory, supplies
libmpv to that app, verifies the signed Release bundle against the staged
bridge, and runs the Release executable to observe a presented frame and
session audio state. Windowed integration tests also cover media and subtitle
authorization, redirects, track changes, source replacement and download
recovery. On the verification host (macOS 14.4+), the consumer reads the text
displayed in its own window to verify subtitle rendering, switching and hiding.

```sh
./scripts/flutter/build-macos-bridge.sh
./scripts/vesper flutter pub-dry-run /tmp/vesper-flutter-preview --include-macos
./scripts/flutter/verify-macos-consumer.sh /tmp/vesper-flutter-preview
```

To run the same consumer against pub.dev, pass `--hosted` and the published
version to `verify-macos-consumer.sh`.

## Windowed integration tests

Supply a seekable local video containing two audio tracks and one embedded
subtitle track. From `examples/flutter-host`, run:

```sh
flutter test -d macos \
  --dart-define="VESPER_MACOS_TRACK_FIXTURE=/absolute/path/to/tracks.mkv" \
  integration_test/macos_playback_test.dart integration_test/macos_source_options_test.dart \
  integration_test/macos_download_test.dart
```

The playback test checks that viewport updates preserve the sampled playback
position and that a paused frame appears after its view is reattached. It also
covers track changes, cancellation of a delayed HTTP open and disposal with
a source request in flight. For the download test, use a fixture larger than
1 MiB. The test serves it over loopback, pauses and reopens the collection,
checks the resumed bytes, then stops the server and plays the saved file.

The DASH regressions use fragmented video and audio MP4 files with global
segment indexes. They cover mirror fallback, redirect header scope, opaque
track IDs, cancellation during track selection, audio-only playback and
returning to video on the same controller.

```sh
ffmpeg -f lavfi -i testsrc2=size=320x180:rate=12 -t 8 -c:v libx264 \
  -g 24 -movflags +dash+global_sidx /tmp/vesper-dash-fixture.mp4
ffmpeg -f lavfi -i sine=frequency=330:sample_rate=48000:duration=10 -c:a aac \
  -frag_duration 1000000 -movflags +dash+global_sidx /tmp/vesper-dash-audio.m4a
flutter test -d macos \
  --dart-define=VESPER_MACOS_DASH_FIXTURE=/tmp/vesper-dash-fixture.mp4 \
  --dart-define=VESPER_MACOS_DASH_AUDIO_FIXTURE=/tmp/vesper-dash-audio.m4a \
  integration_test/macos_dash_test.dart
```
