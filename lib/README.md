# Platform Packages

`lib/` is the distribution layer for Vesper's platform host kits and Flutter
packages. It contains Kotlin, Swift, ArkTS, and Dart wrappers around the shared Rust
runtime. Rust crates live under [`../crates`](../crates/); no Rust crate belongs
in this directory.

## Runtime Flow

```text
Shared Rust runtime and models
  +-> JNI bridge -> Android host kit -> Media3 -> Android AARs
  +-> C / Swift bridge -> iOS host kit -> AVPlayer -> SwiftPM / XCFramework
  +-> Node-API bridge -> HarmonyOS host kit -> Media Kit AVPlayer -> preview HARs

Flutter Dart API
  +-> MethodChannel / EventChannel -> Android host kit
  +-> MethodChannel / EventChannel -> iOS host kit
  +-> macOS opt-in plugin -> Swift / VesperDesktop -> host-supplied libmpv
  +-> Linux / Windows opt-in plugin -> native Flutter texture / VesperDesktop -> host-supplied libmpv
```

The Rust layer defines shared source, timeline, track, policy, download, event,
error and diagnostic models. Flutter mobile calls the Android or iOS host kit.
On desktop, the native Flutter plugin connects the Rust/libmpv session to an
AppKit view on macOS or a Flutter texture on Linux and Windows.

## Package Selection

### Android

Android packages are Gradle modules under [`android/`](android/README.md) and
produce AAR artifacts.

| Module | Role |
| --- | --- |
| `vesper-player-kit` | Core controller, source and track APIs, download manager, Media3 host, and `libvesper_player_android.so` |
| `vesper-player-kit-external-playback` | Optional Google Cast, DLNA / UPnP, local relay, and route UI integration |
| `vesper-player-kit-ffmpeg-runtime` | Optional shared FFmpeg runtime for FFmpeg-backed Android extensions |
| `vesper-player-kit-decoder-mediacodec` | Experimental MediaCodec decoder plugin for the explicit SDK-managed native-frame route |
| `vesper-player-kit-source-normalizer-ffmpeg` | Experimental FFmpeg SourceNormalizer plugin and verified embedded registry metadata |
| `vesper-player-kit-remux-ffmpeg` | Optional FFmpeg-backed post-download MP4 remux plugin and verified embedded registry metadata |
| `vesper-player-kit-compose` | Optional Compose lifecycle and surface adapter without opinionated controls |
| `vesper-player-kit-compose-ui` | Optional Compose `VesperPlayerStage` controls built on the Compose adapter |

View-based hosts can depend on `vesper-player-kit` alone. Compose hosts add the
adapter, and add the UI module only when the packaged stage fits the product.
External playback and FFmpeg-backed extensions remain explicit dependencies.

GitHub release staging can produce the complete AAR set. Stable and prerelease
Maven publication contains seven coordinates: the core kit, both Compose
modules, external playback, the shared FFmpeg runtime, SourceNormalizer, and
post-download remux. SourceNormalizer and remux remain direct opt-in
dependencies and do not enter the core or main Flutter dependency closure.
The MediaCodec decoder remains a source-staged experimental artifact. The
Android package README and release workflow define the current published set.

### iOS

[`ios/VesperPlayerKit`](ios/VesperPlayerKit/README.md) is the core Swift package
and XCFramework project. The source-local package exposes three products:

| Product | Role |
| --- | --- |
| `VesperPlayerKit` | Public `@MainActor` controller, source, track, download, diagnostics, and AVPlayer host APIs |
| `VesperPlayerKitUI` | Optional SwiftUI `VesperPlayerStage` controls |
| `VesperPlayerFFI` | Low-level binary product consumed by the host kit and bridge shim |

The remote binary package at `umbrella22/VesperPlayerKit` exports
`VesperPlayerKit`, `VesperPlayerKitUI`,
`VesperPlayerSourceNormalizerFfmpeg`, and `VesperPlayerRemuxFfmpeg`. Its binary
`VesperPlayerKit` target already contains the native bridge closure; remote
consumers, including `vesper_player_ios`, must not request a separate
`VesperPlayerFFI` product. Each optional capability product closes over its
plugin and the three matching FFmpeg component targets.

For repository-local examples and archive verification,
[`ios/VesperPlayerOptionalPlugins`](ios/VesperPlayerOptionalPlugins/Package.swift)
exposes the three `VesperFFmpeg*` component frameworks and the remux,
SourceNormalizer and VideoToolbox decoder plugins. Remote apps can select remux
or source normalization through the SwiftPM products above.

### HarmonyOS preview

The [HarmonyOS host kit](harmony/README.md) targets API 26+ arm64 phones and
tablets. Media Kit AVPlayer renders to an ArkUI XComponent surface. ArkTS apps
can consume the core alone or add the binding and controls.

| Package | Release artifact | Role |
| --- | --- | --- |
| `@vesper/player-kit` | `vesper-player-kit.har` | Controller, source, download and diagnostic APIs with the arm64 native bridge |
| `@vesper/player-kit-arkui` | `vesper-player-kit-arkui.har` | XComponent surface and lifecycle binding over the core |
| `@vesper/player-kit-arkui-ui` | `vesper-player-kit-arkui-ui.har` | Optional Stage controls, settings and captions over the binding |

Use HARs from the same build. Tagged mobile release builds attach all three
files and list their hashes in `SHA256SUMS.txt`. The
[local integration guide](harmony/TESTING.md#integrate-the-hars) shows the
`file:` dependencies and root overrides for DevEco Studio.

### Flutter

Flutter is a federated package family. The main package registers Android and
iOS. Desktop hosts add `vesper_player_macos` for Apple Silicon or
`vesper_player_desktop` for Linux and Windows (x64 and arm64) from pub.dev.
The [desktop installation example](flutter/vesper_player/README.md#desktop-playback)
lists the dependencies for an app targeting all three platforms.

| Package | Role |
| --- | --- |
| [`vesper_player`](flutter/vesper_player/README.md) | Public Dart controller, source, snapshot, event, download, and native view API |
| [`vesper_player_platform_interface`](flutter/vesper_player_platform_interface/README.md) | Shared public DTOs and federated platform contract |
| [`vesper_player_android`](flutter/vesper_player_android/README.md) | Android MethodChannel / EventChannel adapter over the Android host kit |
| [`vesper_player_ios`](flutter/vesper_player_ios/README.md) | iOS MethodChannel / EventChannel adapter over `VesperPlayerKit` |
| [`vesper_player_macos`](flutter/vesper_player_macos/README.md) | Apple Silicon preview with an AppKit/Metal view, per-player audio controls and persistent progressive downloads |
| [`vesper_player_desktop`](flutter/vesper_player_desktop/README.md) | Linux and Windows preview with a native SDR texture and per-player audio controls. One hosted package includes x64 and arm64 for both systems. |
| [`vesper_player_external_playback`](flutter/vesper_player_external_playback/README.md) | Optional Android Cast / DLNA and relay integration |
| [`vesper_player_source_normalizer_ffmpeg`](flutter/vesper_player_source_normalizer_ffmpeg/README.md) | Experimental optional Android/iOS SourceNormalizer artifact package |
| [`vesper_player_remux_ffmpeg`](flutter/vesper_player_remux_ffmpeg/README.md) | Optional Android/iOS post-download MP4 remux artifact package |
| [`vesper_player_ui`](flutter/vesper_player_ui/README.md) | Experimental optional controls, Stage UI, and AirPlay route UI |

The platform interface is the only home for public cross-platform Dart DTOs.
Platform packages serialize and adapt those DTOs without introducing parallel
public models.

## Supported Platform Floor

| Platform | Minimum | Distributed architecture |
| --- | --- | --- |
| Android | API 26+, Kotlin 2.x | `arm64-v8a` |
| iOS | iOS 17+, Xcode 16+ | arm64 device and Apple Silicon Simulator |
| HarmonyOS (native preview) | API 26+ | arm64 phones and tablets |
| Flutter mobile | Dart 3.6+, Flutter 3.47.2+ | Android and iOS through the native host kits |
| Flutter macOS preview | Flutter 3.47.2+, SwiftPM, macOS 12+ and compatible libmpv | Apple Silicon arm64 bridge. The app supplies arm64 libmpv. |
| Flutter Linux / Windows preview | Flutter 3.47.2+, host-supplied libmpv with client API 2.5+ (2.x) | x64 and arm64 for both systems. CMake selects the prebuilt bridge from pub.dev. Single-target ZIPs are also available. |

Older mobile OS versions, 32-bit Android, Intel Android ABIs, and Intel iOS
Simulator are outside the current product boundary.

## Build and Release Entry Points

Run these packaging commands from the repository root.
Local Android commands use the selected Android project's cached Gradle
distribution and service home; repository-root `.gradle/` state is not used.

```sh
# Android core and optional release staging
./scripts/vesper android aar
./scripts/vesper android stage-release
VESPER_ANDROID_INCLUDE_OPTIONAL_PLUGINS=1 \
  ./scripts/vesper android stage-release

# iOS core package and verified release staging
./scripts/vesper ios ffi
./scripts/vesper ios kit-xcframework
./scripts/vesper ios stage-release /tmp/vesper-ios-release
./scripts/vesper ios verify-release /tmp/vesper-ios-release --scope core

# HarmonyOS preview HARs with the API 26 Command Line Tools
python3 scripts/harmony/build-kit.py --tools "$VESPER_HARMONY_TOOLS" --offline
python3 scripts/harmony/verify-artifacts.py --directory target/harmony-kit/dist

# Flutter local development and publish staging
./scripts/vesper flutter local-overrides
./scripts/vesper flutter stage-pub /tmp/vesper-flutter-pub
./scripts/vesper flutter pub-dry-run /tmp/vesper-flutter-pub

# Opt-in macOS preview rehearsal
./scripts/flutter/build-macos-bridge.sh
./scripts/vesper flutter pub-dry-run /tmp/vesper-flutter-preview --include-macos
./scripts/flutter/verify-macos-consumer.sh /tmp/vesper-flutter-preview
```

Optional FFmpeg-backed artifacts retain FFmpeg's license, notices,
corresponding source, configure metadata, and LGPL relinking obligations. They
are not relicensed as part of the Apache-2.0 Vesper source distribution.

## Player Stage UI

The optional Stage UI packages provide the controls overlay, timeline,
fullscreen and menu entry points, auto-hide behavior, playback surface
composition, and gestures inside the player area:

- Android: `vesper-player-kit-compose-ui`
- iOS: `VesperPlayerKitUI`
- HarmonyOS preview: `@vesper/player-kit-arkui-ui`
- Flutter: `vesper_player_ui`

The Android, iOS, and Flutter `VesperPlayerStageSheet` APIs report five sheet destinations: menu, quality, audio,
subtitle, and speed. The host supplies the actual sheet content and page-level
business logic.

### Stage Skins

All four optional UI modules accept `VesperPlayerStageSkin` with semantic icons,
colors, metrics, and platform-native custom icon content. Null/nil selects the
Stage default. The [Stage skin contract](doc/stage-skins.md) covers
the public button changes, standalone control scopes, and platform boundaries.

### Gesture Contract

- Tap toggles the control overlay.
- Double tap toggles play and pause.
- Horizontal drag previews and commits a timeline seek.
- Vertical drag on the left adjusts brightness through host callbacks.
- Vertical drag on the right adjusts volume through host callbacks.
- Long press temporarily selects 2x playback and restores the previous rate on
  release or cancellation.

Brightness and volume remain host capabilities. Missing callbacks disable the
corresponding gesture. `pictureInPicturePresentation` hides the custom overlay
and disables Stage gestures while system Picture in Picture controls are
active.

### Host Layer And Control Contract

The Stage paint order is the playback surface, `contentOverlay`, Stage
gestures, control chrome, and host drawers or dialogs. `contentOverlay` is
clipped to the Stage, excluded from pointer and accessibility input, and hidden
during `pictureInPicturePresentation`. It is suitable for captions, annotations,
and normal or advanced danmaku that must remain below playback controls.

`landscapeControlBarLeading` renders immediately after the landscape play
button and before live, speed, quality, and fullscreen controls. A missing slot
adds no child, spacing, or semantics. The slot is a direct row child, so the
host can provide a fixed width or participate in the row's flexible layout.
Controls that are not available should return no slot content.

`onNavigateBack` adds a leading top-bar action. A missing callback removes the
button. The host supplies a state-specific accessibility label and implements
navigation, fullscreen exit, or mode exit behavior.

Flutter hosts set `keepControlsVisible` while an input field is focused or a
host drawer is open. Releasing it restarts the Stage auto-hide interval. Compose
and SwiftUI hosts apply the same rule through their existing
`controlsVisible` state binding. Host drawers and dialogs render outside the
Stage so they remain above all Stage layers.

The UI packages isolate the host content layer from Stage repaint work. The
host bounds parsing, layout, caching, animation, and drawing cost for its
content. Performance telemetry may report frame pressure while the layer is
active; that overlap does not identify the layer as the cause.

### Android Stage

The UI module depends on the Compose adapter, which depends on the core kit.
Register the source modules in `settings.gradle.kts`:

```kotlin
include(":vesper-player-kit")
include(":vesper-player-kit-compose")
include(":vesper-player-kit-compose-ui")
```

Add the UI dependency in the consuming module's `build.gradle.kts`:

```kotlin
dependencies {
    implementation(project.dependencies.project(":vesper-player-kit-compose-ui"))
}
```

```kotlin
VesperPlayerStage(
    controller = controller,
    uiState = uiState,
    controlsVisible = controlsVisible,
    pendingSeekRatio = pendingSeekRatio,
    isPortrait = isPortrait,
    trackCatalog = controller.trackCatalog,
    trackSelection = controller.trackSelection,
    onControlsVisibilityChange = { controlsVisible = it },
    onPendingSeekRatioChange = { pendingSeekRatio = it },
    onOpenSheet = { sheet -> activeSheet = sheet },
    onToggleFullscreen = { toggleFullscreen() },
    currentBrightnessRatio = { deviceControls.currentBrightnessRatio() },
    onSetBrightnessRatio = { deviceControls.setBrightnessRatio(it) },
    currentVolumeRatio = { deviceControls.currentVolumeRatio() },
    onSetVolumeRatio = { deviceControls.setVolumeRatio(it) },
    contentOverlay = { HostContentOverlay() },
    landscapeControlBarLeading = { HostLandscapeControls() },
    onNavigateBack = { exitCurrentPresentation() },
    navigateBackContentDescription = "Exit fullscreen",
)
```

Android `VesperPlayerStage` creates `VesperPlayerSurface` internally. A host
must not place another player surface behind it.

### iOS Stage

The local Swift package provides both the core and UI products. Add the package
dependency to the host package definition:

```swift
.package(path: "lib/ios/VesperPlayerKit")
```

Add both products to the consuming target dependencies:

```swift
.product(name: "VesperPlayerKit", package: "VesperPlayerKit")
.product(name: "VesperPlayerKitUI", package: "VesperPlayerKit")
```

```swift
import SwiftUI
import VesperPlayerKit
import VesperPlayerKitUI

VesperPlayerStage(
    surface: AnyView(PlayerSurfaceContainer(controller: controller)),
    uiState: controller.uiState,
    trackCatalog: controller.trackCatalog,
    trackSelection: controller.trackSelection,
    effectiveVideoTrackId: controller.effectiveVideoTrackId,
    fixedTrackStatus: controller.fixedTrackStatus,
    controlsVisible: $controlsVisible,
    pendingSeekRatio: $pendingSeekRatio,
    isCompactLayout: isCompactLayout,
    isFullscreen: isFullscreen,
    onSeekBy: { controller.seek(by: $0) },
    onTogglePause: { controller.togglePause() },
    onSeekToRatio: { controller.seek(toRatio: $0) },
    onSeekToLiveEdge: { controller.seekToLiveEdge() },
    onSetPlaybackRate: { controller.setPlaybackRate($0) },
    onToggleFullscreen: { toggleFullscreen() },
    onOpenSheet: { sheet in activeSheet = sheet },
    currentBrightnessRatio: deviceControls.currentBrightnessRatio,
    onSetBrightnessRatio: deviceControls.setBrightnessRatio,
    currentVolumeRatio: deviceControls.currentVolumeRatio,
    onSetVolumeRatio: deviceControls.setVolumeRatio,
    contentOverlay: AnyView(HostContentOverlay()),
    landscapeControlBarLeading: AnyView(HostLandscapeControls()),
    onNavigateBack: { exitCurrentPresentation() },
    navigateBackAccessibilityLabel: "Exit fullscreen"
)
```

iOS receives the playback surface as `AnyView`; the host constructs that
surface and retains controller lifecycle responsibility.

### HarmonyOS Stage

Retain one `VesperPlayerBinding` across layout or fullscreen changes. Use
`VesperPlayerSurface` for a surface-only host or pass the binding to
`VesperPlayerStage` for controls and settings. The host handles fullscreen
window changes and retry requests. See the [ArkUI binding](harmony/vesper-player-kit-arkui/README.md)
and [Stage controls](harmony/vesper-player-kit-arkui-ui/README.md).

### Flutter Stage

Repository development first generates the package-family path overrides. This
command updates repository packages and `examples/flutter-host`; it does not
modify an external host:

```sh
./scripts/vesper flutter local-overrides
```

The repository host then depends on the main package and optional UI package:

```yaml
dependencies:
  vesper_player:
    path: ../../lib/flutter/vesper_player
  vesper_player_ui:
    path: ../../lib/flutter/vesper_player_ui
```

An external host must also provide root-level overrides for the federated
package family as documented in
[`flutter/vesper_player/README.md`](flutter/vesper_player/README.md#installation).

```dart
import 'package:vesper_player/vesper_player.dart';
import 'package:vesper_player_ui/vesper_player_ui.dart';

VesperPlayerStage(
  controller: controller,
  snapshot: snapshot,
  isPortrait: isPortrait,
  sheetOpen: activeSheet != null,
  keepControlsVisible: activeSheet != null || composerHasFocus,
  contentOverlay: const HostContentOverlay(),
  landscapeControlBarLeading: const HostLandscapeControls(),
  onNavigateBack: exitCurrentPresentation,
  navigateBackSemanticLabel: 'Exit fullscreen',
  onOpenSheet: (sheet) => activeSheet = sheet,
  onToggleFullscreen: toggleFullscreen,
  deviceControls: deviceControls,
)
```

`VesperPlayerStage` contains `VesperPlayerView`. The host supplies an
implementation of `VesperPlayerDeviceControls` when brightness and volume
gestures are required.

## Host Responsibilities

- Create and dispose the player controller.
- Apply fullscreen state, orientation policy, and system bar behavior.
- Render menu, quality, audio, subtitle, and speed sheets.
- Bridge brightness and volume reads and writes, including platform permission
  handling.
- Implement page-level autoplay, playlist, download, and resilience behavior.

Runnable integration examples live under
[`../examples/android-compose-host`](../examples/android-compose-host),
[`../examples/ios-swift-host`](../examples/ios-swift-host),
[`../examples/harmony-arkui-host`](../examples/harmony-arkui-host), and
[`../examples/flutter-host`](../examples/flutter-host).
