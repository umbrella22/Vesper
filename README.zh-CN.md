<p align="center">
  <img src="assets/branding/vesper-orbit-v5-lockup.svg" alt="Vesper Player SDK" width="520">
</p>

# Vesper Player SDK

[English](README.md) · [平台接入指南](lib/README.md) · [Release 下载](#release-下载) · [更新日志](CHANGELOG.md)

Vesper 是面向原生和 Flutter 应用的视频播放 SDK。Android 使用 Media3，iOS 使用 AVPlayer，鸿蒙使用 Media Kit AVPlayer。Flutter 应用可以用同一套 Dart 控制器和视频组件接入 Android、iOS、macOS、Linux 和 Windows。三个桌面平台与 Rust 桌面播放器共用 libmpv 后端。

<a name="平台包"></a>

## 从这里开始

| 接入方式 | 系统与架构 | 安装什么 | 指南与示例 |
| --- | --- | --- | --- |
| Flutter 移动端 | Android API 26+ `arm64-v8a`，iOS 17+ arm64 真机或 Apple Silicon 模拟器 | [pub.dev 上的 vesper_player](https://pub.dev/packages/vesper_player) 自动注册两端实现 | [Flutter 示例](examples/flutter-host/README.md) |
| Flutter macOS（预览） | macOS 12+，Apple Silicon arm64 | 添加 [vesper_player_macos](https://pub.dev/packages/vesper_player_macos)，由 SwiftPM 嵌入桥接库 | [配置 libmpv 与签名](lib/flutter/vesper_player_macos/README.md#consume-the-preview-from-another-app) |
| Flutter Linux 和 Windows（预览） | Linux 使用 glibc，Windows 使用 MSVC，两端均提供 x64 和 arm64 | 添加 [vesper_player_desktop](https://pub.dev/packages/vesper_player_desktop)，一个包包含四种目标的桥接库 | [两端运行时配置](lib/flutter/vesper_player_desktop/README.md#native-build-and-runtime) |
| Android 原生 Kotlin / Compose | API 26+，`arm64-v8a` | 从 Maven Central 获取 `vesper-player-kit` | [Android 接入](lib/android/README.md#distribution) · [Compose 示例](examples/android-compose-host/README.md) |
| iOS 原生 Swift / SwiftUI | iOS 17+，arm64 真机或 Apple Silicon 模拟器 | 通过 SwiftPM 或 XCFramework 接入 `VesperPlayerKit` | [iOS 接入](lib/ios/VesperPlayerKit/README.md#installation) · [SwiftUI 示例](examples/ios-swift-host/README.md) |
| 鸿蒙原生 ArkTS / ArkUI（预览） | HarmonyOS API 26+，arm64 手机和平板 | 核心 HAR 可独立使用，按需添加 ArkUI 绑定和播放器控件 | [HAR 接入](lib/harmony/TESTING.md#integrate-the-hars) · [ArkUI 示例](examples/harmony-arkui-host/README.md) |

Rust 桌面应用可从 [WGPUI 播放器](#desktop-rust) 开始，C 和 C++ 宿主可使用 [C ABI](#c-abi)。Flutter Web 和 Flutter 鸿蒙目前没有播放适配器。

## 快速开始

<a name="flutter"></a>

### Flutter 包

使用 Flutter 3.47.2 或更高版本，在应用的 `pubspec.yaml` 中按目标平台添加依赖。下面的配置覆盖两个移动平台和三个桌面平台。

```yaml
dependencies:
  vesper_player: 0.15.0
  vesper_player_macos: 0.15.0
  vesper_player_desktop: 0.15.0
```

执行 `flutter pub get`。只做移动端时，保留 `vesper_player` 即可。桌面应用还需提供同架构的 libmpv，客户端 API 须为 2.x 且至少为 2.5。macOS 由 SwiftPM 嵌入 arm64 桥接库，Linux 和 Windows 由 CMake 自动选取目标架构的预编译库。启用沙箱的 Mac 应用播放网络视频时，还需要开启 Outgoing Connections (Client) 权限。

这段代码打开一个渐进式 MP4，五个 Flutter 目标都支持这种片源。进入播放页时调用一次 `openVideo()`。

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

在页面中放入 `VesperPlayerView(controller: controller)`，离开页面时调用 `controller.dispose()` 释放控制器。需要现成的播放浮层时，可添加 [Flutter Stage 控件](lib/flutter/vesper_player_ui/README.md)。切换片源、订阅事件、选择轨道和管理下载的用法见 [Flutter API 指南](lib/flutter/vesper_player/README.md)。

<a name="android"></a>

### Android 包

在应用的依赖仓库中添加 `mavenCentral()`。使用 View 的应用可以只接入核心包，Compose 应用可按需加入视频组件和 Stage 控件。

```kotlin
dependencies {
    implementation("io.github.umbrella22.vesper:vesper-player-kit:0.15.0")
    // 使用 Compose 的 VesperPlayerSurface 时添加。
    implementation("io.github.umbrella22.vesper:vesper-player-kit-compose:0.15.0")
}
```

`VesperPlayerSurface` 默认管理控制器生命周期。绑定片源和开始播放的完整写法见 [Compose 快速开始](lib/android/README.md#minimal-compose-usage)。

<a name="ios"></a>

### iOS 包

在 Xcode 中添加包依赖 `https://github.com/umbrella22/VesperPlayerKit.git`，选择精确版本 `0.15.0`，将 `VesperPlayerKit` 链接到应用 target。使用 SwiftUI Stage 控件时，再链接 `VesperPlayerKitUI`。播放器如何跟随视图初始化和释放，见 [SwiftUI 快速开始](lib/ios/VesperPlayerKit/README.md#minimal-swiftui-usage)。

<a name="harmonyos鸿蒙原生预览版"></a>

### 鸿蒙 HAR

从 [SDK Release](https://github.com/umbrella22/Vesper/releases/tag/v0.15.0) 下载核心包 `vesper-player-kit.har`。使用 ArkUI 视频表面时添加 `vesper-player-kit-arkui.har`，需要 Stage 控件时再添加 `vesper-player-kit-arkui-ui.har`。从同一标签取包，在工程中声明本地 `file:` 依赖，再执行 `ohpm install --all`。模块路径和工程根目录的 overrides 写法见 [DevEco Studio 接入步骤](lib/harmony/TESTING.md#integrate-the-hars)。

<a name="你会获得什么"></a>

## 能力矩阵

| 能力 | Android 和 iOS（原生或 Flutter） | 鸿蒙原生预览 | Flutter 桌面预览 |
| --- | --- | --- | --- |
| 本地及渐进式视频 | 本地文件、HTTP(S) | 沙箱文件、HTTP Range 读取 | 本地及渐进式 HTTP(S) 明文视频，可按片源传入请求头 |
| 串流与直播 | HLS、直播和 DVR。Android 原生播放 DASH，iOS 将支持的 fMP4 DASH 转为 HLS。 | 未加密 HLS 点播、滚动 HLS 直播，以及符合条件的单 Period 静态 H.264/AAC DASH | 支持本地静态 SegmentBase DASH。HLS、直播/DVR 和自适应码率尚未纳入预览。 |
| 轨道与控制 | 定位、倍速、音轨和字幕，视频轨选择遵循各自系统播放器的能力。 | 系统轨道目录，UTF-8 SRT/WebVTT 字幕 | 定位、倍速、每个播放器独立调音量和静音、切换音轨及内嵌字幕。macOS 另支持外挂字幕文件。 |
| 下载与离线 | 点播任务准备、暂停、恢复和续传，可用 FFmpeg 插件导出 MP4。 | 渐进式视频、未加密 HLS 点播及符合条件的静态 DASH 下载 | macOS 支持渐进式下载，重启后可以恢复并续传。Linux 和 Windows 尚未接入 Flutter 下载管理器。 |
| 系统控制与投播 | Android 提供 MediaSession，可选 Cast/DLNA。iOS 提供 Now Playing 和 AirPlay。 | AVSession 和 ArkUI 画中画 | 系统媒体控制和投播尚未纳入预览。 |

桌面端可读取 `controller.capabilities.supportsSessionVolume`，再通过 `setVolume()` 和 `setMuted()` 操作当前播放器。Linux 和 Windows 使用 8 位 SDR Flutter 纹理，macOS 通过 AppKit 视图与 Metal 显示画面。各平台接受的片源和控制项见 [Flutter 平台对照表](lib/flutter/vesper_player/README.md#platform-support)及[鸿蒙媒体支持范围](lib/harmony/README.md#media-and-api-boundary)。

Linux 和 Windows 的 x64、arm64 四种组合均从 pub.dev 正式包构建了全新的 Flutter 应用，在 Release 普通窗口播放了 1280 × 720 视频，取消静音后保留了设定的播放器音量。macOS 发布验证则在新的 Apple Silicon 应用里嵌入 SwiftPM 桥接库，检查播放和下载恢复。[Linux 与 Windows 验证记录](https://github.com/umbrella22/Vesper/actions/runs/47625519154) · [macOS 验证记录](https://github.com/umbrella22/Vesper/actions/runs/47614210545/job/145972130060)

### DRM 播放

Android 通过 Media3 接入 Widevine，iOS 通过 AVPlayer 接入 FairPlay。受保护媒体只进入系统播放路径，下载、重封装、iOS DASH 转换和插件都会拒绝受保护片源。DRM 的端到端真机验证仍待完成。[Android DRM](lib/android/README.md#drm-boundary) · [iOS DRM](lib/ios/VesperPlayerKit/README.md#drm-boundary)

## Desktop Rust

Rust 桌面播放器使用 GPUI 的社区分支 WGPUI 绘制窗口和 QuickTime 风格浮层，libmpv 负责解码、音频与播放时钟。使用 Rust 1.100 或更高版本，并安装兼容的 libmpv 动态库。

```sh
cargo run --release -p basic-player -- path/to/video.mp4
```

拖入文件即可开始队列播放，按 `Q` 收放队列，也可以用 **Paste link** 打开 HTTP(S) 媒体地址。**Audio & subtitles** 可切换轨道，左右方向键快退或快进五秒，上下方向键调节音量，`M` 切换静音。再次打开未看完的本地视频时，可以从上次的位置继续。

Rust 宿主自带下载库。WGPU 渲染器可在兼容的 HDR 屏幕上呈现 PQ/HLG 视频，在 SDR 屏幕上进行色调映射。队列、离线导出和显示效果的验证方式见[桌面构建与窗口测试](scripts/README.md#desktop-ui)。[WGPUI 集成说明](third_party/wgpui/VESPER.md)

可用 `VESPER_LIBMPV_PATH` 指定动态库路径。设置 `RUST_LOG=info` 可查看当前片源使用的解码器，加上 `VESPER_PLAYBACK_DEBUG=1` 可查看屏幕刷新率和实际提交的视频帧数。回读路径的帧尺寸限制为横屏 1920 × 1080、竖屏 1080 × 1920。

<a name="c-abi-说明"></a>

## C ABI

原生宿主可通过[生成的 C 头文件](include/player_ffi.h)探测媒体、创建播放器并读取事件。在仓库根目录运行 [C 示例](examples/c-host/README.md)即可查看句柄的使用和释放。

```sh
./scripts/vesper ffi c-host-smoke
```

## 插件开发

插件 CLI 和 Rust author SDK 使用统一的 `0.15.0` 版本。安装 CLI 后可创建 Rust 或 C++17 插件。Rust 模板将 `vesper-player-plugin` 以 `player-plugin` 为依赖名引入。

```sh
cargo install vesper-player-cli --version 0.15.0 --locked
vesper plugin new /tmp/vesper-gain --plugin-id dev.example.gain --language rust
```

```toml
[dependencies]
player-plugin = { package = "vesper-player-plugin", version = "=0.15.0" }
```

Android 将动态库和注册描述打入 AAR，iOS 将带注册描述的 XCFramework 嵌入应用并签名。应用使用 `VesperPluginReference` 选择已安装的插件能力。[插件开发 API](lib/doc/plugin-author-api.md) · [CLI 构建与产物检查](crates/tools/player-cli/README.md#plugin-author-workflow) · [移动端注册文件示例](crates/tools/player-cli/README.md#mobile-native-artifact-distribution) · [ABI 迁移](lib/doc/native-plugin-migration.md)

<a name="当前状态"></a>

## Release 下载

[SDK `v0.15.0`](https://github.com/umbrella22/Vesper/releases/tag/v0.15.0) 附带 `SHA256SUMS.txt`，可用于核对下载文件。鸿蒙 HAR 单独使用预览版本号 `0.9.1-harmony.0`。

| 目标 | Release 中的文件 |
| --- | --- |
| Android | `VesperPlayerKit-android-arm64-v8a.aar`、Compose 适配层及 Stage AAR，以及使用调试签名的 Android 和 Flutter 示例 APK |
| iOS | `VesperPlayerKit.xcframework.zip`、独立的真机与模拟器 framework，以及[可选 FFmpeg 组件和插件](lib/ios/VesperPlayerKit/README.md#delivery)、对应的合规包和 FFmpeg 源码 |
| 鸿蒙 | `vesper-player-kit.har`、`vesper-player-kit-arkui.har`、`vesper-player-kit-arkui-ui.har` |
| Flutter macOS | Apple Silicon 版 `VesperDesktop.xcframework.zip`，pub.dev 包内也含该桥接库 |
| Flutter Linux 和 Windows | `vesper-flutter-linux-{x64,arm64}.zip` 和 `vesper-flutter-windows-{x64,arm64}.zip` 可供单一目标自行集成。pub.dev 包已包含四个目标的桥接库。 |

插件开发者使用的预编译 CLI 和校验和见独立的 [Plugin SDK Release](https://github.com/umbrella22/Vesper/releases/tag/plugin-sdk-v0.15.0)。

<a name="仓库结构"></a>

## 从源码构建

共享的 Rust 核心负责播放状态、轨道选择和离线下载规划，源码位于 [crates/](crates/)。[平台包指南](lib/README.md)列出了各端 SDK、可选控件与构建命令，可运行的宿主位于 [examples/](examples/)。

```sh
cargo check --workspace
./scripts/vesper ffi verify
./scripts/vesper android aar
./scripts/vesper ios kit-xcframework
```

<a name="移动端-ffmpeg-profiles"></a><a name="desktop-ffmpeg"></a>

各端的完整步骤见[构建与验证命令](scripts/README.md#common-commands)、[鸿蒙 HAR 构建](lib/harmony/README.md#build-and-verification)及[移动端 FFmpeg 构建配置](scripts/README.md#mobile-ffmpeg-profiles)。需要链接 FFmpeg 的 Rust 目标可以使用系统安装的库，在 macOS 上也可以构建仓库本地版本。[桌面 FFmpeg 构建配置](scripts/README.md#desktop-ffmpeg)

<a name="产品概览"></a>

<details>
<summary>移动端架构、能力与接入图示</summary>

![原生播放架构](assets/marketing/vesper-sdk-marketing-01-native-first.png)

![移动端能力概览](assets/marketing/vesper-sdk-marketing-02-capabilities.png)

![Android、iOS 与 Flutter 接入路径](assets/marketing/vesper-sdk-marketing-03-integration.png)

</details>

<a name="ffmpeg-许可合规"></a>

## 许可

Vesper 采用 [Apache-2.0 许可证](LICENSE)。可选 FFmpeg 产物和由宿主提供的 libmpv 使用各自构建对应的许可条款。[项目声明](NOTICE) · [第三方声明与再分发要求](THIRD_PARTY_NOTICES.md)
