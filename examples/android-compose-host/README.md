# Vesper Android Host Demo

A runnable Jetpack Compose sample app that integrates the Vesper Player SDK
through the [`vesper-player-kit`](../../lib/android/) Android host kit.

Use this example as a reference for:

- Wiring `VesperPlayerController` and `VesperPlayerSurface` into a Compose UI
- Selecting local files via the Android document picker
- Playing HLS, DASH, or progressive HTTP streams
- Switching themes, sources, tracks, and ABR policies through bottom sheets
- Keeping the main playback queue separate from acceptance-test catalogs and
  diagnostics

## Features Demonstrated

- Three app workspaces: **Play**, **Diagnostics**, and **Downloads**
- System / Light / Dark theme modes
- Fullscreen stage
- Quality / audio / subtitle / playback-speed bottom sheets
- Double-tap seek, draggable scrubber
- Cast route selection and DLNA external playback
- Compose previews
- Built-in HLS demo source
- Built-in DASH demo source
- Generic remote URL field with `HLS / DASH / progressive` inference
- Compact playback queue for sources that should really play continuously
- In-app host event log for source changes, controller rebuilds, plugin mode
  switches, external playback events, HDR evidence results, and download
  preparation failures
- SourceNormalizer plugin diagnostics panel. The example defaults to
  `preflightOnly` and lets you switch among `disabled`, `diagnosticsOnly`,
  `preflightOnly`, `preferNormalized`, and `requireNormalized` at runtime.
- FrameProcessor diagnostic plugin logging. The example packages the diagnostic
  plugin and can run it in the explicit SDK-managed native-frame route.

## App Layout

The **Play** workspace is intentionally small: player stage, theme selector,
quick source actions, external playback / Picture in Picture tools, and the real
playback queue. The queue only contains media the user explicitly prepared for
continuous playback.

The **Diagnostics** workspace holds acceptance and troubleshooting surfaces:
session summary, bounded host event log, Dolby acceptance catalog, plugin / HDR
evidence controls, and resilience policy switching. Dolby presets default to
**Play now**, which loads the preset without changing the real queue. Use
**Add to queue** only when a preset should become part of the continuous
playback queue.

The **Downloads** workspace remains dedicated to foreground download-session
regression.

## Optional Plugin Diagnostics

The Android example packages the remux, SourceNormalizer FFmpeg, MediaCodec
decoder, and FrameProcessor diagnostic plugins into generated `jniLibs` during
Gradle builds. Gradle also generates embedded registry fragments from each
plugin manifest and final stripped binary. The app passes canonical
`VesperPluginReference` values; the host kit resolves binary locators from the
registry. FFmpeg runtime libraries come from the shared
`vesper-player-kit-ffmpeg-runtime` AAR and are not registry entries.

SourceNormalizer diagnostics and preflight modes do not change playback. In
`preferNormalized` and `requireNormalized`, the host may open a disk-backed
normalized resource session and hand the resulting fMP4 or short-window HLS
resource to ExoPlayer through a loopback `127.0.0.1` resource server with Range
support. `preferNormalized` falls back to the original source on failure;
`requireNormalized` reports a source error. Standard HLS and DASH stay
native-first unless normalization is explicitly required or forced. The plugin
diagnostics panel shows route, profile, cache usage, fallback reason, and
participation. FrameProcessor participation is reported only when the explicit
SDK-managed native-frame route opens a frame session.

## Cast and DLNA

The player page includes an **External Playback** section:

- Use the Cast route button to select a Google Cast receiver. The example uses
  Google's Default Media Receiver unless the app manifest provides
  `io.github.umbrella22.vesper.player.android.external.RECEIVER_APPLICATION_ID`.
- Use **Scan DLNA** to discover UPnP AV / DLNA renderers on the current LAN.
  Android 13+ prompts for `NEARBY_WIFI_DEVICES`; Cast does not require that
  permission.
- Connecting a route loads the active playlist item on the remote device,
  pauses local playback, and routes play / pause / seek controls to the remote
  session. Playback-rate controls stay local-only and are hidden while remote
  mode is active.

The external playback module may use a local HTTP relay for local files,
request-header sources, and DLNA DASH adaptation. The example enables cleartext
traffic at the app layer so LAN device descriptions and relay URLs can be read.
Remote progress is currently estimated by the example because the SDK does not
yet expose Cast/DLNA status polling.

The demo URLs are owned by the example app. The reusable library under
[`lib/android/vesper-player-kit`](../../lib/android/) does not embed demo URLs
and only accepts generic `VesperPlayerSource` values.

## Requirements

- Android Studio with Android Gradle Plugin 9.1 support
- JDK 21 for Gradle
- Android SDK 37, Build Tools 37.0.0, and minSdk 26
- NDK `30.0.16248370`
- Rust toolchain with `aarch64-linux-android` target
- arm64 device or arm64 emulator

The example application ID is
`io.github.umbrella22.vesper.example.androidcomposehost`, and copied host-kit
imports should use `io.github.umbrella22.vesper.player.android` (plus
`.compose`, `.compose.ui`, or `.external` where applicable).

## Run

1. From the repository root, prepare the host kit and shared FFmpeg runtime for
   the sample. Repeat after changing the FFmpeg version or profile.

   ```sh
   ./scripts/vesper android aar --include-optional-plugins
   ```

   If the script fails, install missing tooling:

   ```sh
   rustup target add aarch64-linux-android
   ```

   Override the NDK with `ANDROID_NDK_ROOT=...` when needed.

2. Open `examples/android-compose-host` in Android Studio and sync Gradle.

3. Run the app on an arm64 emulator or physical device.

## Build From CLI

After preparing the host kit and FFmpeg runtime, build the release variant.

```sh
cd examples/android-compose-host
GRADLE_USER_HOME=$PWD/.gradle/gradle-user-home ./gradlew \
  -Pvesper.player.android.abis=arm64-v8a \
  assembleRelease
```

## Test

```sh
./scripts/vesper android jni release arm64-v8a
cd examples/android-compose-host
GRADLE_USER_HOME=$PWD/.gradle/gradle-user-home ./gradlew \
  -Pvesper.player.android.abis=arm64-v8a \
  :app:testDebugUnitTest
```

## Toolchain Pinning

The project is pinned to:

- Android Gradle Plugin `9.1.1`
- Gradle Wrapper `9.9.3`
- Gradle runtime JDK `21`
- Java / Kotlin bytecode target `17`
- Kotlin `2.5.0` in the example host. The SDK builds its Android AARs with Kotlin `2.4.21`
- Compose BOM `2026.09.00`
- Android compile SDK `37` (CI installs Build Tools `37.0.0`)
- Android NDK `30.0.16248370`

With AGP 9.x, the `org.jetbrains.kotlin.android` plugin is built in and is not
applied separately.

Gradle storage is project-local and does not affect any shared global Gradle
cache:

- wrapper distributions: `examples/android-compose-host/.gradle/wrapper/dists`
- Gradle service home: `.gradle/gradle-user-home`

The wrapper is the user-facing CLI entry point. Repository automation and
offline agent work resolve an already cached distribution that matches
`gradle-wrapper.properties` through the Rust CLI's shared Gradle resolver.

References:

- [AGP release notes](https://developer.android.com/build/releases/agp-9-1-0-release-notes)
- [Gradle release notes](https://docs.gradle.org/current/release-notes.html)
- [Kotlin releases](https://kotlinlang.org/docs/releases.html)
- [Compose setup](https://developer.android.com/develop/ui/compose/setup-compose-dependencies-and-compiler)
- [Compose BOM](https://developer.android.com/develop/ui/compose/bom)
- [Media3 / ExoPlayer](https://developer.android.com/media/media3/exoplayer/hello-world)

## Layout

- `app/src/main/java/.../MainActivity.kt` — Android entrypoint
- `app/src/main/java/.../PlayerHostApp.kt` — Compose host UI

Reusable host kit (separate project):

- [`lib/android/vesper-player-kit`](../../lib/android/) — `VesperPlayerController`, `VesperPlayerSource`, JNI bridge
- [`lib/android/vesper-player-kit-compose`](../../lib/android/) — Compose helpers, reusable surface host
- [`lib/android/vesper-player-kit-external-playback`](../../lib/android/) — Cast, DLNA, and local relay helpers
