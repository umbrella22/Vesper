# Vesper Player desktop texture backend

This opt-in Flutter plugin plays clear SDR video on Linux and Windows through
the same Rust libmpv session used by the native desktop player. A native Flutter
texture displays the picture under Flutter controls. Video pixels stay inside
the native renderer. Source replacement keeps the player texture and cancels
commands belonging to the previous source.

## Use the release in a Flutter app

Add `vesper_player` from pub.dev and `vesper_player_desktop` from the matching
Git tag. The [desktop installation example](../vesper_player/README.md#desktop-playback)
shows both the tag and the package path. Run `flutter pub get` in the app.

## Run from the SDK checkout

Add the local package to a Flutter desktop host and resolve the controller and
platform interface from the same checkout. For example, with the host next to
the SDK repository:

```yaml
dependencies:
  vesper_player:
    path: ../rust-player-sdk/lib/flutter/vesper_player
  vesper_player_desktop:
    path: ../rust-player-sdk/lib/flutter/vesper_player_desktop
dependency_overrides:
  vesper_player_platform_interface:
    path: ../rust-player-sdk/lib/flutter/vesper_player_platform_interface
  vesper_player_android:
    path: ../rust-player-sdk/lib/flutter/vesper_player_android
  vesper_player_ios:
    path: ../rust-player-sdk/lib/flutter/vesper_player_ios
```

## Native build and runtime

After `flutter pub get`, build the host with `flutter build linux` or
`flutter build windows`. CMake builds the release Rust bridge with the
workspace toolchain and bundles it beside the executable on Windows or under
`lib/` in the Linux bundle. A build that stages the Rust bridge separately can
set `VESPER_DESKTOP_LIBRARY` to its absolute path. A Windows MSVC build also
needs the matching import library beside it as `vesper_desktop.dll.lib`.
For a Windows project under a deeply nested directory, set `CARGO_TARGET_DIR`
to a short absolute path before building the Rust bridge from source.

Install libmpv with client API major 2 on Linux (on Debian, `libmpv2`). On
Windows, place a matching-architecture `libmpv-2.dll` and its runtime
dependencies next to the host executable. The plugin does not redistribute
libmpv. Follow its distribution terms when shipping a runtime.

## Playback surface

Use the usual `VesperPlayerController` and `VesperPlayerView`. The texture
fits the video inside the available space and reports the picture rectangle for
overlays. The `flutterTextureAcquired` observation records when the engine
requests the first decoded pixels for that source. Transport, seek, session gain
and mute, speed, track selection, progressive headers, and local static DASH
manifests use the desktop runtime. The texture accepts 8-bit SDR RGBA. HDR
presentation, desktop downloads, PiP and system media controls are outside
this plugin's current scope.
