<p align="center">
  <img src="assets/branding/vesper-orbit-v5-lockup.svg" alt="Vesper Player SDK" width="520">
</p>

# Vesper Player SDK

[简体中文](README.zh-CN.md) · [Platform packages](lib/README.md) · [Release downloads](#release-downloads) · [Changelog](CHANGELOG.md)

Vesper is a video playback SDK for native and Flutter apps. Android uses Media3, iOS uses AVPlayer and HarmonyOS uses Media Kit AVPlayer. One Flutter controller and video view cover Android, iOS, macOS, Linux and Windows. On desktop, Flutter and the Rust player share a libmpv backend.

<a name="platform-packages"></a><a name="product-boundary"></a>

## Start Here

| App target | Supported systems and CPUs | Install | Example or guide |
| --- | --- | --- | --- |
| Flutter for Android and iOS | Android API 26+ `arm64-v8a` · iOS 17+ arm64 device or Apple Silicon Simulator | [vesper_player on pub.dev](https://pub.dev/packages/vesper_player) registers both mobile adapters | [Flutter example](examples/flutter-host/README.md) |
| Flutter for macOS (preview) | macOS 12+ · Apple Silicon arm64 | Add [vesper_player_macos](https://pub.dev/packages/vesper_player_macos) for the SwiftPM bridge | [Set up libmpv and signing](lib/flutter/vesper_player_macos/README.md#consume-the-preview-from-another-app) |
| Flutter for Linux and Windows (preview) | Linux with glibc · Windows with MSVC · x64 and arm64 on both | Add [vesper_player_desktop](https://pub.dev/packages/vesper_player_desktop) for all four native bridges | [Linux and Windows runtime setup](lib/flutter/vesper_player_desktop/README.md#native-build-and-runtime) |
| Android in Kotlin or Compose | API 26+ · `arm64-v8a` | `vesper-player-kit` from Maven Central | [Android integration](lib/android/README.md#distribution) · [Compose example](examples/android-compose-host/README.md) |
| iOS in Swift or SwiftUI | iOS 17+ · arm64 device or Apple Silicon Simulator | `VesperPlayerKit` via SwiftPM or XCFramework | [iOS integration](lib/ios/VesperPlayerKit/README.md#installation) · [SwiftUI example](examples/ios-swift-host/README.md) |
| HarmonyOS in ArkTS or ArkUI (native preview) | API 26+ · arm64 phones and tablets | Core HAR with optional ArkUI binding and controls | [Install the HARs](lib/harmony/TESTING.md#integrate-the-hars) · [ArkUI example](examples/harmony-arkui-host/README.md) |

For a Rust desktop app, start with the [WGPUI player](#desktop-rust). C and C++ hosts can use the [C ABI](#c-abi). Flutter Web and Flutter on HarmonyOS have no playback adapter.

## Quick Start

<a name="flutter"></a>

### Flutter Packages

With Flutter 3.47.2 or later, add the entries for your targets to the app's `pubspec.yaml`. This example covers Android, iOS and all three desktop systems.

```yaml
dependencies:
  vesper_player: 0.15.0
  vesper_player_macos: 0.15.0
  vesper_player_desktop: 0.15.0
```

Run `flutter pub get`. A mobile-only app needs just `vesper_player`. On desktop, the app supplies a matching libmpv with client API 2.5 or later in the 2.x series. SwiftPM embeds the arm64 bridge on macOS. CMake selects the prebuilt bridge for the target architecture on Linux and Windows. A sandboxed Mac app playing a remote URL also needs the Outgoing Connections (Client) entitlement.

To open a video on any of the five targets, use a progressive MP4. Call `openVideo()` once when opening the player screen.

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

Display `VesperPlayerView(controller: controller)` in the widget tree and call `controller.dispose()` when the screen closes. For a ready-made overlay, add the optional [Flutter Stage controls](lib/flutter/vesper_player_ui/README.md). The [Flutter API guide](lib/flutter/vesper_player/README.md) covers source changes, events, tracks and downloads.

<a name="android"></a>

### Android Package

Add `mavenCentral()` to the app's dependency repositories. A View-based app uses the core. Compose apps can add the surface adapter and optionally the Stage controls.

```kotlin
dependencies {
    implementation("io.github.umbrella22.vesper:vesper-player-kit:0.15.0")
    // Add this for VesperPlayerSurface in Compose.
    implementation("io.github.umbrella22.vesper:vesper-player-kit-compose:0.15.0")
}
```

`VesperPlayerSurface` manages the controller lifecycle by default. The [Compose quick start](lib/android/README.md#minimal-compose-usage) shows how to attach a source and start playback.

<a name="ios"></a>

### iOS Package

In Xcode, add `https://github.com/umbrella22/VesperPlayerKit.git` with the exact version `0.15.0` and link the `VesperPlayerKit` product to the app target. Add `VesperPlayerKitUI` for the SwiftUI Stage controls. The [SwiftUI quick start](lib/ios/VesperPlayerKit/README.md#minimal-swiftui-usage) connects the controller to the view lifecycle.

<a name="harmonyos-preview"></a>

### HarmonyOS HARs

Download `vesper-player-kit.har` from the [SDK release](https://github.com/umbrella22/Vesper/releases/tag/v0.15.0). For an ArkUI video surface, add `vesper-player-kit-arkui.har`. The optional Stage controls use `vesper-player-kit-arkui-ui.har`. Use HARs from the same tag, declare them as local `file:` dependencies and run `ohpm install --all`. The [DevEco Studio setup](lib/harmony/TESTING.md#integrate-the-hars) gives the entry-module paths and root overrides.

<a name="what-you-get"></a>

## Capability Matrix

| Feature | Android and iOS, native or Flutter | HarmonyOS native preview | Flutter desktop preview |
| --- | --- | --- | --- |
| Local and progressive video | Local files and HTTP(S) | Sandbox files and HTTP range reads | Clear local files and progressive HTTP(S) with per-source headers |
| Streaming | HLS, live and DVR. Android plays DASH natively. iOS bridges supported fMP4 DASH to HLS. | Clear HLS VOD, rolling live HLS and supported single-period static H.264/AAC DASH | Local static SegmentBase DASH. HLS, live/DVR and adaptive bitrate are outside the preview. |
| Tracks and controls | Seek, speed, audio and subtitles. Video selection follows each native player. | Native track catalog and UTF-8 SRT/WebVTT captions | Seek, speed, per-player volume and mute, audio and embedded subtitles. macOS also supports external subtitle files. |
| Offline | Prepare, pause, restore and resume VOD downloads. Optional FFmpeg plugin exports MP4. | Progressive, clear HLS VOD and supported static DASH downloads | macOS restores and resumes clear progressive downloads. Linux and Windows have no Flutter download manager. |
| System playback and routing | Android MediaSession and optional Cast/DLNA. iOS Now Playing and AirPlay. | AVSession and ArkUI picture in picture | System media controls and casting are outside the preview. |

On desktop, check `controller.capabilities.supportsSessionVolume` before calling `setVolume()` or `setMuted()`. Linux and Windows present an 8-bit SDR Flutter texture. macOS uses an AppKit view backed by Metal. The [Flutter support table](lib/flutter/vesper_player/README.md#platform-support) and [HarmonyOS media profiles](lib/harmony/README.md#media-and-api-boundary) detail the formats and controls for each backend.

On Linux and Windows, all four x64 and arm64 Release apps installed the published packages, played 1280 × 720 video in an ordinary window and retained their volume after unmuting. The macOS release check builds a fresh Apple Silicon app, embeds the SwiftPM bridge and exercises playback and download recovery. [Linux and Windows results](https://github.com/umbrella22/Vesper/actions/runs/47625519154) · [macOS results](https://github.com/umbrella22/Vesper/actions/runs/47614210545/job/145972130060)

### DRM Boundary

Android integrates Widevine through Media3 and iOS integrates FairPlay through AVPlayer. Protected media stays inside the native playback route. Downloads, remux, the iOS DASH bridge and plugins reject protected sources. End-to-end DRM verification on physical devices is pending. [Android DRM](lib/android/README.md#drm-boundary) · [iOS DRM](lib/ios/VesperPlayerKit/README.md#drm-boundary)

## Desktop Rust

The native desktop player uses WGPUI, a community fork of GPUI, for the window and QuickTime-style controls. libmpv handles decoding, audio and playback timing. Install a compatible shared libmpv and use Rust 1.100 or newer for this example.

```sh
cargo run --release -p basic-player -- path/to/video.mp4
```

Drop files to start a queue, press `Q` to show it, or use **Paste link** to open an HTTP(S) URL. The **Audio & subtitles** menu selects tracks. Left and Right seek by five seconds, Up and Down adjust volume, and `M` toggles mute. Reopening a partially watched local video offers to resume from its saved position.

The Rust host also has a download library. Its WGPU renderer can present PQ/HLG video on a compatible HDR display or tone-map it to SDR. The [desktop build and window tests](scripts/README.md#desktop-ui) cover the queue, offline export and display output. See also the [WGPUI integration notes](third_party/wgpui/VESPER.md).

Set `VESPER_LIBMPV_PATH` to select a specific shared library. `RUST_LOG=info` reports the decoder chosen for a stream. Add `VESPER_PLAYBACK_DEBUG=1` to inspect the display refresh rate and frame submissions. The copy-back path fits frames within 1920 × 1080 in landscape or 1080 × 1920 in portrait.

<a name="c-abi-notes"></a>

## C ABI

Native hosts can probe a file, create a player and receive events through the [generated C header](include/player_ffi.h). The [C example](examples/c-host/README.md) demonstrates handle lifetimes and can be run from the checkout.

```sh
./scripts/vesper ffi c-host-smoke
```

## Plugin authoring

Install the published CLI and scaffold a Rust or C++17 plugin. The Rust scaffold uses the `vesper-player-plugin` crate under the dependency name `player-plugin`.

```sh
cargo install vesper-player-cli --version 0.15.0 --locked
vesper plugin new /tmp/vesper-gain --plugin-id dev.example.gain --language rust
```

```toml
[dependencies]
player-plugin = { package = "vesper-player-plugin", version = "=0.15.0" }
```

<a name="mobile-native-artifact-distribution"></a>

Android hosts embed the plugin library and registry fragment in an AAR. iOS hosts embed and sign an XCFramework carrying its registry. The application selects an installed capability with `VesperPluginReference`. [Plugin author API](lib/doc/plugin-author-api.md) · [CLI build and artifact checks](crates/tools/player-cli/README.md#plugin-author-workflow) · [Mobile registry examples](crates/tools/player-cli/README.md#mobile-native-artifact-distribution) · [ABI migration](lib/doc/native-plugin-migration.md)

<a name="current-status"></a>

## Release Downloads

The workspace and package metadata identify the `0.15.0` product version. The HarmonyOS HARs have their own preview version, `0.9.1-harmony.0`. The [SDK release](https://github.com/umbrella22/Vesper/releases/tag/v0.15.0) includes `SHA256SUMS.txt` for verifying the downloads.

| Target | Files in the SDK release |
| --- | --- |
| Android | `VesperPlayerKit-android-arm64-v8a.aar`, the Compose adapter and Stage AARs, and debug-signed Android and Flutter sample APKs |
| iOS | `VesperPlayerKit.xcframework.zip`, individual device and Simulator frameworks, and the [optional FFmpeg components and plugins](lib/ios/VesperPlayerKit/README.md#delivery) with their compliance bundle and corresponding FFmpeg source |
| HarmonyOS | `vesper-player-kit.har`, `vesper-player-kit-arkui.har`, `vesper-player-kit-arkui-ui.har` |
| Flutter macOS | `VesperDesktop.xcframework.zip` for Apple Silicon, also embedded in the pub.dev package |
| Flutter Linux and Windows | `vesper-flutter-linux-{x64,arm64}.zip` and `vesper-flutter-windows-{x64,arm64}.zip` for vendoring a single target. The hosted package contains all four bridges. |

Prebuilt plugin-author CLI tools and their checksums are in the separate [Plugin SDK release](https://github.com/umbrella22/Vesper/releases/tag/plugin-sdk-v0.15.0).

<a name="repository-layout"></a>

## Building From Source

The shared Rust runtime coordinates playback state, track selection and offline download planning. Its source lives under [crates/](crates/). The [platform package guide](lib/README.md) maps the host kits, optional controls and build commands. Runnable hosts live in [examples/](examples/).

```sh
cargo check --workspace
./scripts/vesper ffi verify
./scripts/vesper android aar
./scripts/vesper ios kit-xcframework
```

<a name="mobile-ffmpeg-profiles"></a><a name="desktop-ffmpeg"></a>

For source builds and release packaging, see the [build and verification commands](scripts/README.md#common-commands), [HarmonyOS HAR build](lib/harmony/README.md#build-and-verification) and [mobile FFmpeg profiles](scripts/README.md#mobile-ffmpeg-profiles). Rust targets that link FFmpeg can use the system installation or the repository-local macOS build. [Desktop FFmpeg setup](scripts/README.md#desktop-ffmpeg)

<a name="ffmpeg-license-compliance"></a>

## License

Vesper is licensed under [Apache-2.0](LICENSE). Optional FFmpeg artifacts and host-supplied libmpv runtimes carry the terms of their respective builds. [Project notices](NOTICE) · [Third-party notices and redistribution](THIRD_PARTY_NOTICES.md)
