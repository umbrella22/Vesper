<p align="center">
  <img src="assets/branding/vesper-orbit-v5-lockup.svg" alt="Vesper Player SDK" width="520">
</p>

# Vesper Player SDK

<p align="center"><strong>面向 Android、iOS、HarmonyOS（鸿蒙预览版）、Flutter 与 Rust 宿主的原生优先播放 SDK。</strong></p>

<p align="center">
  <a href="README.md">English</a> ·
  <a href="lib/README.md">平台接入</a> ·
  <a href="CHANGELOG.md">更新日志</a>
</p>

Vesper 是一个 native-first 的多平台播放器 SDK，面向需要真实平台播放体验、
同时又不想在每个端重复实现产品能力的应用。Android 通过 Media3 ExoPlayer
播放，iOS 通过 AVPlayer 播放。鸿蒙原生预览版使用 Media Kit AVPlayer，
支持 HarmonyOS API 26+ 的 arm64 手机和平板。Flutter 移动端通过 federated
plugin 接入 Android 和 iOS，Rust 桌面宿主使用桌面播放后端。

共享 Rust 层负责对齐跨平台语义：runtime contract、timeline 与 live-DVR 状态、
播放韧性策略、ABR policy、playlist 协调、preload 与 download 规划、DASH bridge，
以及公开的 C ABI。各平台 host kit 负责渲染 surface、生命周期、原生媒体栈集成
和平台能力上报。

## 产品概览

![原生优先的跨平台播放架构](assets/marketing/vesper-sdk-marketing-01-native-first.png)

![Vesper Player SDK 能力概览](assets/marketing/vesper-sdk-marketing-02-capabilities.png)

![Android、iOS 与 Flutter 接入路径](assets/marketing/vesper-sdk-marketing-03-integration.png)

## 从这里开始

根据你的接入目标选择阅读路径。先读第一份文档了解公开 API 与打包模型，再用
示例应用作为可运行参考。

| 目标                     | 先读                                                                                                             | 再运行 / 查看                                                                      | 适用场景                                                     |
| ------------------------ | ---------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- | ------------------------------------------------------------ |
| Android Kotlin / Compose | [lib/android/README.md](lib/android/README.md)                                                                   | [examples/android-compose-host/README.md](examples/android-compose-host/README.md) | 直接在 Android app 中接入 AAR modules。                      |
| iOS Swift / SwiftUI      | [lib/ios/VesperPlayerKit/README.md](lib/ios/VesperPlayerKit/README.md)                                           | [examples/ios-swift-host/README.md](examples/ios-swift-host/README.md)             | 在 UIKit / SwiftUI app 中消费 Swift Package 或 XCFramework。 |
| HarmonyOS ArkTS / ArkUI（预览） | [鸿蒙原生包](lib/harmony/README.md) | [ArkUI 宿主示例](examples/harmony-arkui-host/README.md) | 通过 HAR 接入核心播放器、XComponent 绑定或 Stage 控件。 |
| Flutter                  | [lib/flutter/vesper_player/README.md](lib/flutter/vesper_player/README.md)                                       | [examples/flutter-host/README.md](examples/flutter-host/README.md)                 | 当前用一套 Dart API 覆盖 Android / iOS；Flutter 桌面端暂缓。 |
| Flutter 平台包作者       | [lib/flutter/vesper_player_platform_interface/README.md](lib/flutter/vesper_player_platform_interface/README.md) | [lib/flutter/vesper_player_ui/README.md](lib/flutter/vesper_player_ui/README.md)   | 需要扩展 federated plugin，或接入可选 Flutter UI package。   |
| C / C++ via FFI          | [include/player_ffi.h](include/player_ffi.h)                                                                     | [examples/c-host/README.md](examples/c-host/README.md)                             | 需要从原生 host 或 plugin runtime 调用生成的 C ABI。         |
| Desktop Rust             | [examples/basic-player](examples/basic-player)                                                                   | [Desktop FFmpeg](#desktop-ffmpeg)                                                  | 试用桌面 demo，或接入 Rust 播放管线。                        |

## 你会获得什么

- 每个平台走原生播放路径：Android 使用 Media3，iOS 使用 AVPlayer，鸿蒙预览版使用 Media Kit AVPlayer，桌面端使用
  Rust backend。
- timeline、live edge、live DVR、track catalog、ABR、resilience policy、preload
  policy 和 download orchestration 的共享语义。
- 针对点播 HLS、静态 DASH 和 FLV 输入的离线下载规划：对清单获取、大小探测、分片传输以及可选通过重封装插件以 MP4 流拷贝导出的过程，统一应用源 HTTP 头。
- 由 SDK 管理的离线任务恢复与断点区间传输，适用于 Android 和 iOS；同时提供适用于 macOS、Windows 和 Linux 的共享桌面端下载服务。
  该服务包括：当 HTTP 服务器忽略续传区间时按资源单独重启；针对已知大小的 HTTP 资源使用有边界的 Range 分块；
  以及资源过期错误处理——通过宿主提供的恢复钩子处理过期或被拒的媒体 URL。
- Android 可选外部播放能力：Google Cast 控制、DLNA / UPnP AV 发现与控制，
  以及面向带鉴权 headers、本地文件和 `content://` source 的本地 HTTP relay。
- 在 Android、iOS 和 Flutter 移动端播放处于活动状态时，支持可配置的屏幕常亮处理。
- 移动端使用平台原生 surface，而不是通过帧拷贝方式回传画面。
- 类型化 plugin 架构，包含 catalog、依赖解析、调用计划、有界 runtime scope，
  以及下载后 remux、native-frame decoder、FrameProcessor、SourceNormalizer 和
  Native AudioProcessor 等稳定或实验能力。
- Native AudioProcessor 支持保留音调与随速变调两种处理策略；WASM 仍只接收
  有界结构化事件，不接收媒体字节。
- 面向 FFI host 的 generation-checked C value handles。
- Android、iOS、HarmonyOS、Flutter、Desktop Rust 和 C 的可运行 host 示例。

## 能力矩阵

下面是粗粒度能力概览。每个平台 README 会说明更精确的行为、fallback 规则和 host app
在暴露高级控制前应检查的 capability flags。

| 能力                   | Android (Media3)                  | iOS (AVPlayer)                                | HarmonyOS 原生预览版 | 桌面 Rust                                                                                                                             | Flutter 移动端                                  |
| ---------------------- | --------------------------------- | --------------------------------------------- | --- | ------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------- |
| 本地文件               | ✅                                | ✅                                            | 沙箱文件 | ✅                                                                                                                                    | ✅ Android / iOS                                |
| 渐进式 HTTP/HTTPS      | ✅                                | ✅                                            | Range 读取 | ✅                                                                                                                                    | ✅ Android / iOS                                |
| HLS (`.m3u8`)          | ✅                                | ✅                                            | 未加密点播、滚动直播 | ✅ FFmpeg demuxer，暂不支持桌面 ABR 切换                                                                                              | ✅ Android / iOS                                |
| DASH (`.mpd`)          | ✅ 原生                           | ✅ 面向 VOD / live fMP4 的 DASH-to-HLS bridge | 单 Period 静态 H.264/AAC | ⚠️ 取决于 backend 的 FFmpeg demuxer                                                                                                   | ✅ Android 原生 / iOS bridge                    |
| 直播 / DVR             | ✅                                | ✅                                            | 滚动 HLS，暂不支持直播 seek | ✅                                                                                                                                    | ✅ Android / iOS                                |
| 轨道选择               | ✅ 视频 / 音频 / 字幕             | ✅ 音频 / 字幕                                | 系统轨道目录、外挂字幕 | ✅                                                                                                                                    | ✅ 遵循各平台语义                               |
| 外部文本字幕           | ⚠️ Media3 SRT / WebVTT / SSA      | ⚠️ 有界 SRT / WebVTT / SSA 原生 overlay      | UTF-8 SRT / WebVTT | ❌ 不属于实验桌面契约                                                                                                                 | ✅ Android / iOS channel                        |
| ABR `constrained` 策略 | ✅                                | ✅ HLS + DASH bridge 变体目录                 | 系统码率和分辨率过滤 | ⚠️ 桌面 FFmpeg HLS 仅保留 policy DTO，不执行 ABR 切换                                                                                 | ✅ 遵循各平台语义                               |
| ABR `fixedTrack` 策略  | ✅ 精确                           | ✅ iOS 15+ 上尽力进行 HLS/DASH 固定           | 系统提供可选 HLS 视频轨时支持 | ⚠️ 桌面 FFmpeg HLS 仅保留 policy DTO，不执行 ABR 切换                                                                                 | ✅ 遵循各平台语义                               |
| 韧性策略               | ✅                                | ✅                                            | 缓冲参数和资源请求重试 | ✅                                                                                                                                    | ✅ Android / iOS                                |
| 预加载预算             | ✅                                | ✅                                            | 渐进式前缀、静态 SegmentBase DASH | ⚠️ 仅共享 policy / planner；`player-host-desktop` 当前仍是 noop executor，不做端到端 warmup                                             | ✅ Android / iOS                                |
| 下载管理器             | ✅ VOD prepare + restore + export | ✅ VOD prepare + restore + export             | 离线点播，按资源类型导出 | ✅ public `player-host-desktop::download` service                                                                                     | ✅ Android / iOS                                |
| DRM 直接播放           | ✅ Media3 / Widevine              | ✅ AVPlayer / FairPlay                        | 未纳入预览版 | ⛔ 不支持                                                                                                                             | ✅ 仅 Android / iOS 原生路径                    |
| 外部播放               | ✅ Cast / DLNA 可选               | ✅ AirPlay route picker                       | 未纳入预览版 | ❌                                                                                                                                    | ✅ Android Cast / DLNA、iOS AirPlay             |
| 硬件解码探测           | `VesperDecoderBackend`            | `VesperCodecSupport`                          | 能力预检，实际解码器未知 | macOS VideoToolbox native-frame 可选启用；Windows D3D11 roadmap；Linux 当前 software-only                                             | 通过移动端 capability 上报体现                  |
| Plugin 启动诊断        | 内部 runtime diagnostics          | 内部 runtime diagnostics                      | 未纳入预览版 | macOS / Windows decoder diagnostics；macOS FrameProcessor chain；Linux 对已配置 plugin path 报告 unsupported diagnostics              | 在支持的平台通过 create-result diagnostics 暴露 |
| Native 音频处理        | ⛔ Media3 直接路径                | ⛔ AVPlayer 直接路径                          | 未纳入预览版 | ⚠️ 实验 `AudioProcessor`，支持 preserve-pitch / follow-rate                                                                          | ⛔ 移动端未暴露                                 |

Flutter 当前仅覆盖移动端；Flutter 桌面端目标暂不随包发布。产品 UI
应以运行时能力标记为准，而不是假设上表能力在每个后端上都可用。

## 仓库结构

```text
crates/      Rust workspace：共享 core、runtime、FFI、backend、render 与平台桥接代码
lib/         可分发的平台集成层
  android/   Android AAR modules：core kit、external playback、FFmpeg runtime、Compose adapter、可选 Compose UI
  ios/       VesperPlayerKit Swift Package / XCFramework 项目
  harmony/   鸿蒙原生预览版 HAR：核心包、ArkUI 绑定和 Stage 控件
  flutter/   Federated Flutter packages：主 API、平台包、可选 UI
examples/    Android、iOS、HarmonyOS、Flutter、桌面 Rust 与 C 的可运行 host app
include/     生成的 C header：player_ffi.h
scripts/     构建、打包、验证与发布辅助脚本
third_party/ 仓库内置依赖与生成的预构建媒体库
```

公开接入面主要集中在 [lib/](lib/)、[examples/](examples/) 和 [include/](include/)。
[crates/](crates/) 下的 Rust crates 支撑共享 runtime 与平台 bridge。

## 快速开始

### Android 包

```kotlin
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import io.github.umbrella22.vesper.player.android.VesperPlayerSource
import io.github.umbrella22.vesper.player.android.VesperPlaybackResiliencePolicy
import io.github.umbrella22.vesper.player.android.compose.VesperPlayerSurface
import io.github.umbrella22.vesper.player.android.compose.rememberVesperPlayerController

@Composable
fun PlayerScreen() {
    val controller = rememberVesperPlayerController(
        initialSource = VesperPlayerSource.hls(
            uri = "https://devstreaming-cdn.apple.com/videos/streaming/examples/img_bipbop_adv_example_ts/master.m3u8",
            label = "Sample",
        ),
        resiliencePolicy = VesperPlaybackResiliencePolicy.resilient(),
    )

    VesperPlayerSurface(controller = controller)
    LaunchedEffect(controller) { controller.play() }
}
```

`VesperPlayerSurface` 默认负责 controller 的 initialize / dispose。若 host 自己管理
lifecycle，请设置 `manageControllerLifecycle = false` 并显式调用这些方法。

Android host kit 指南见 [lib/android/README.md](lib/android/README.md)，完整 Compose app
示例见 [examples/android-compose-host/README.md](examples/android-compose-host/README.md)。

### iOS 包

```swift
import Foundation
import SwiftUI
import VesperPlayerKit

struct PlayerView: View {
    @StateObject private var controller = VesperPlayerControllerFactory.makeDefault(
        initialSource: VesperPlayerSource.hls(
            url: URL(string: "https://devstreaming-cdn.apple.com/videos/streaming/examples/img_bipbop_adv_example_ts/master.m3u8")!,
            label: "Sample"
        ),
        resiliencePolicy: .resilient()
    )

    var body: some View {
        PlayerSurfaceContainer(controller: controller)
            .onAppear { controller.initialize() }
            .onDisappear { controller.dispose() }
    }
}
```

iOS host kit 指南见 [lib/ios/VesperPlayerKit/README.md](lib/ios/VesperPlayerKit/README.md)，
SwiftUI 示例见 [examples/ios-swift-host/README.md](examples/ios-swift-host/README.md)。

### Flutter 包

```dart
import 'package:vesper_player/vesper_player.dart';

final controller = await VesperPlayerController.create(
  initialSource: VesperPlayerSource.hls(
    uri: 'https://devstreaming-cdn.apple.com/videos/streaming/examples/img_bipbop_adv_example_ts/master.m3u8',
  ),
);

await controller.initialize();
await controller.play();
// 在 build 方法中返回这个 widget。
return VesperPlayerView(controller: controller);
```

`create()` 和 `VesperPlayerView` 不会代替 host 管理 controller 的初始化或释放；
请按 Flutter 主包指南中的 lifecycle 示例显式调用这些方法。

Flutter 主包指南见 [lib/flutter/vesper_player/README.md](lib/flutter/vesper_player/README.md)，
跨平台 host 示例见 [examples/flutter-host/README.md](examples/flutter-host/README.md)。

### Desktop Rust

```sh
cargo run -p basic-player
```

桌面 demo 默认显示空舞台。拖入文件、点击 "Open Local File"，或在 playlist tab
中粘贴远程 URL 后才会开始播放。桌面构建需要 demux / decode 支持时如何解析 FFmpeg，
见 [Desktop FFmpeg](#desktop-ffmpeg)。

桌面 plugin 实验需要显式选择启用。`basic-player` 可以通过环境变量配置的动态库路径
加载 native-frame decoder plugin、frame processor diagnostic plugin，以及
packet-stream source normalizer plugin。这些路径用于 SDK 开发和诊断，不属于
Android / iOS 公开 host kit API。

推荐的 SourceNormalizer smoke command：

```sh
VESPER_SOURCE_NORMALIZER_PLUGIN_PATHS=target/debug/libvesper_source_normalizer_ffmpeg.dylib \
VESPER_SOURCE_NORMALIZER_MODE=prefer-normalized \
cargo run -p basic-player
```

推荐的 macOS native-frame closed-loop smoke command：

```sh
VESPER_SOURCE_NORMALIZER_PLUGIN_PATHS=target/debug/libvesper_source_normalizer_ffmpeg.dylib \
VESPER_SOURCE_NORMALIZER_MODE=prefer-normalized \
VESPER_DECODER_PLUGIN_PATHS=target/debug/libvesper_decoder_videotoolbox.dylib \
VESPER_DECODER_PLUGIN_VIDEO_MODE=native-frame \
VESPER_FRAME_PROCESSOR_PLUGIN_PATHS=target/debug/libvesper_frame_processor_diagnostic.dylib \
VESPER_FRAME_PROCESSOR_MODE=prefer-processed \
VESPER_FRAME_PROCESSOR_DEBUG=1 \
cargo run -p basic-player
```

这条路径中 SourceNormalizer 在 packet stream 交给 VideoToolbox native-frame
decoder 和 presenter 之前应显示为 `selected`；真正交接成功后才应在
diagnostics 中标记为 `participated`。

FrameProcessor 默认仍建议作为 diagnostics / debug 路径使用，除非你在桌面端显式选择
更严格的处理模式：

```sh
VESPER_FRAME_PROCESSOR_PLUGIN_PATHS=target/debug/libvesper_frame_processor_diagnostic.dylib \
VESPER_FRAME_PROCESSOR_MODE=diagnostics \
cargo run -p basic-player
```

桌面 `wgpu` software-render shader path 当前按 SDR 场景校准，主要覆盖 Rec.709 limited
range。HDR、Dolby Vision、wide-gamut，以及桌面 shader color-management 仍不是稳定
对外能力面。

### C ABI

先从生成的头文件 [include/player_ffi.h](include/player_ffi.h) 开始，再运行
[examples/c-host/README.md](examples/c-host/README.md) 中的 smoke example。

```sh
scripts/vesper ffi c-host-smoke
```

### 插件开发

插件 CLI 和 Rust author SDK 使用统一的 `0.12.1` 版本。CLI 可直接从 crates.io
安装：

```sh
cargo install vesper-player-cli --version 0.12.1 --locked
vesper --version
```

Native 插件的 Cargo 依赖写法如下：

```toml
[dependencies]
player-plugin = { package = "vesper-player-plugin", version = "=0.12.1" }
```

其中 `vesper-player-plugin` 是 crates.io 上的分发包名，依赖 key
`player-plugin` 继续对应 Rust 中的 `player_plugin` import，因此现有源码不需要采用
更长的品牌化 import 名。

随后可用 `vesper plugin new` 创建 Native 项目，并通过 `build`、
`inspect` 和 `check` 完成构建与验证。[Native plugin migration](lib/doc/native-plugin-migration.md)。预编译 CLI 与
`SHA256SUMS.txt` 发布在对应的 `plugin-sdk-v<version>` GitHub Release 中；Rust
用户的规范安装来源仍是 crates.io。

## 平台包

### Android

Android 以 AAR modules 分发：

- `vesper-player-kit`：core controller、source model、JNI bridge、download manager
  和 native video surface selection。
- `vesper-player-kit-external-playback`：可选 Google Cast、DLNA / UPnP AV
  与本地 relay 集成。
- `vesper-player-kit-ffmpeg-runtime`：供 remux 与 relay 工作流使用的可选
  FFmpeg runtime package。
- `vesper-player-kit-source-normalizer-ffmpeg`：依赖 core kit 与共享 FFmpeg
  runtime 的可选 SourceNormalizer plugin。
- `vesper-player-kit-remux-ffmpeg`：依赖 core kit 与共享 FFmpeg runtime 的
  可选下载后 MP4 remux plugin。
- `vesper-player-kit-compose`：Compose adapter，提供 `VesperPlayerSurface` 和
  controller / state helpers。
- `vesper-player-kit-compose-ui`：可选的 opinionated Compose player stage。

详细的模块列表（含 external playback 与 FFmpeg runtime）及各模块 API 文档见
[lib/android/README.md](lib/android/README.md)。

最低要求：Android API 26+、Kotlin 2.x；发布的移动端产物需要 arm64 device 或 emulator。

### iOS

iOS 以 `VesperPlayerKit` 分发，可作为 local Swift Package 进行源码集成，也可作为
XCFramework 进行 release packaging。公开 API 以 Swift 为主，面向 UIKit / SwiftUI host。

最低要求：iOS 17.0+、Xcode 16+；发布产物面向 arm64 device / Apple Silicon Simulator。

### HarmonyOS（鸿蒙原生预览版）

ArkTS 应用可单独使用核心 HAR，也可加上 ArkUI 绑定和 Stage 控件。[鸿蒙宿主指南](lib/harmony/README.md)列出了预览版支持的媒体类型，[ArkUI 示例](examples/harmony-arkui-host/README.md)展示了三个包的用法。

### Flutter

Flutter 是 federated plugin family：

- `vesper_player`：公开 Dart API 与 `VesperPlayerView`。
- `vesper_player_platform_interface`：共享 DTO 与平台契约。
- `vesper_player_android`：基于 Android host kit 的 Android 实现。
- `vesper_player_ios`：基于 `VesperPlayerKit` 的 iOS 实现。
- `vesper_player_external_playback`：可选 Android Cast / DLNA 统一控制器，支持本地
  HTTP relay 和系统 Cast route button。
- `vesper_player_source_normalizer_ffmpeg`：可选 SourceNormalizer 原生依赖包。
- `vesper_player_remux_ffmpeg`：可选下载后 MP4 remux 原生依赖包。
- `vesper_player_ui`：可选 Flutter 控件与 player stage widgets。

Flutter package family 已发布到 pub.dev。SourceNormalizer 与 remux 仍需宿主
显式直接依赖，默认 `vesper_player` 不会把它们拉入应用。

## 从源码构建

常用验证命令如下。平台特定的环境配置和工具链说明请阅读
[从这里开始](#从这里开始) 中链接的各平台 README。

```sh
# Rust workspace check
cargo check --workspace

# Generate / verify the C header
./scripts/vesper ffi generate
./scripts/vesper ffi verify

# Android AAR build
./scripts/vesper android aar

# iOS XCFramework build
./scripts/vesper ios kit-xcframework

# Desktop end-to-end remux integration test
./scripts/vesper desktop verify-remux
```

Android helper scripts 在本地开发时使用项目内已经缓存的 Gradle distribution，
在 GitHub Actions 中使用 CI provisioned `gradle` executable。这样本地开发工作
不会触发在线 wrapper 下载，同时 CI 仍可通过 `gradle/actions/setup-gradle`
安装 Gradle。

## 移动端 FFmpeg Profiles

Android 和 iOS FFmpeg 构建使用根 profile CLI。公共入口为
`./scripts/vesper ffmpeg --platform android|ios|all --profile <name>`。
`download-remux`、`relay-remux` 和 `default` 均为本地 remux profile：仅启用本地
file/pipe 协议，并验证网络与 OpenSSL 均已禁用。default profile 合并了 download
和 relay remux 的能力。

```sh
./scripts/vesper ffmpeg --platform android --profile default --abi arm64-v8a
./scripts/vesper ffmpeg --platform ios --profile default --slice ios-arm64 --slice ios-simulator-arm64
```

Source normalization 使用独立的 runtime profile 文件
`scripts/source-normalizer-profiles.toml`。这些 profiles 描述非常规 source 或
容器不兼容 source 在运行时如何被识别和标准化；它们不会替代上面的构建期
FFmpeg packaging profiles。

调用方可通过 `--extra-libraries`、`--extra-demuxers`、`--extra-muxers`、
`--extra-protocols`、`--extra-parsers`、`--extra-bsfs` 以及可重复使用的
`--extra-configure-arg` 添加受控 overlay。如果 overlay 违反所选 profile 策略，
验证将失败。生成的 ABI 和 slice 会记录 `vesper-ffmpeg-build-metadata.txt`，包含
声明的 profile、profile hash、源码压缩包 SHA-256、许可敏感标志及完整 configure
命令，供 release 审查。

## Desktop FFmpeg

链接 FFmpeg 的 Desktop Rust 构建会按以下顺序解析库：

1. 如果 `third_party/ffmpeg/desktop` 下已经存在仓库本地 desktop FFmpeg install，
   优先使用它。
2. 否则使用通过 `pkg-config` 或 Homebrew `ffmpeg` 暴露的最新系统 FFmpeg。
3. 如果两者都不存在，则以常规 `pkg-config` 诊断失败。

Desktop 构建前需要显式 provision 仓库本地的 macOS fallback：

```sh
./scripts/vesper desktop ensure-ffmpeg
```

Rust CLI 会解析所配置 FFmpeg 系列中的最高可用 patch，下载或复用已审计的源码
压缩包，并以原子方式把静态库安装到 `third_party/ffmpeg/desktop`。Cargo 不再从
build-script wrapper 自动启动 provision 逻辑。

本地源码压缩包默认缓存到 `third_party/_cache`。当前 FFmpeg source policy 锁定为
9.0.1；FFmpeg、OpenSSL 和 libxml2
源码压缩包会先从该目录复用；缺失时，构建 helper 会从上游 release URL 下载到该目录。

可用覆盖变量：

| 变量                                   | 用途                                          |
| -------------------------------------- | --------------------------------------------- |
| `VESPER_DESKTOP_FFMPEG_DIR`            | 覆盖仓库本地 desktop FFmpeg install 目录。    |
| `VESPER_FFMPEG_SERIES`                 | 覆盖共享默认 FFmpeg source 系列。             |
| `VESPER_FFMPEG_VERSION`                | 精确覆盖共享 FFmpeg source 版本。             |
| `VESPER_DESKTOP_FFMPEG_SERIES`         | 覆盖 desktop fallback FFmpeg source 系列。    |
| `VESPER_DESKTOP_FFMPEG_VERSION`        | 精确覆盖 desktop fallback FFmpeg source 版本。 |
| `VESPER_DESKTOP_FFMPEG_SOURCE_ARCHIVE` | 指向已经预下载的 FFmpeg source archive。      |
| `VESPER_DESKTOP_FFMPEG_SOURCE_URL`     | 覆盖源码下载 URL。                            |
| `VESPER_THIRD_PARTY_SOURCE_CACHE_DIR`  | 覆盖共享源码压缩包缓存目录。                  |

如果 `VESPER_DESKTOP_FFMPEG_DIR` 指向默认仓库路径以外的目录，还需要为后续 Cargo
命令把该目录的 `lib/pkgconfig` 子目录加入 `PKG_CONFIG_PATH`。

### FFmpeg 许可合规

Vesper 采用 Apache-2.0 许可，但 FFmpeg 仍受其自身 FFmpeg 许可条款约束。仓库
默认不提交生成后的 FFmpeg 二进制；仅在宿主应用明确选择启用时，可选的 Android、
iOS 与桌面工作流才会构建或打包带 FFmpeg 的产物。

默认的 Vesper FFmpeg 脚本会避免 `--enable-gpl` 与
`--enable-nonfree`；除非调用方显式确认，脚本将拒绝这些标志。移动端
`download-remux`、`relay-remux` 和 `default` profiles 验证构建不含网络与
OpenSSL。桌面 fallback 构建默认偏向 LGPL，但静态方式分发桌面产物仍需要提供
可重新链接材料，或等效的 LGPL 合规机制。

在发布任何包含 FFmpeg 的 app 或 SDK 产物前，需要附上 FFmpeg 声明与许可文本，
提供精确对应的 FFmpeg 源码与 configure flags，保留用户重新链接权利，并在
打包 OpenSSL / libxml2 时同步跟踪它们的声明。发布检查清单与条目模板见
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

## C ABI 说明

- `player-ffi` 在 [include/player_ffi.h](include/player_ffi.h) 中暴露
  generation-checked value handles。该头文件由 cbindgen 生成，应通过下面的脚本
  重新生成，而不是手动编辑。
- 零初始化 handle 是 invalid sentinel，可用于普通 C stack storage。
- stale、consumed 或 double-destroyed handle 会返回
  `PLAYER_FFI_ERROR_CODE_INVALID_STATE`，避免依赖 raw-pointer undefined behavior。
- 返回 status 的 `player_ffi_*` 调用由 `catch_unwind` 包裹，因此 panic 会转换成
  结构化 backend / platform error，而不会跨 C 边界 unwind。
- DASH/HLS bridge 入口 `player_ffi_dash_bridge_execute_json` 由
  `player-ffi-ios` Apple bundle 提供，不在生成的 C header 中。

```sh
./scripts/vesper ffi generate
./scripts/vesper ffi verify
```

## Release 下载

GitHub Releases 会以 `VesperPlayerKit` 产品名发布移动端下载产物：

- Android 核心包：`VesperPlayerKit-android-<abi>.aar`
- Android Compose 适配层：`VesperPlayerKitCompose-android-<abi>.aar`
- Android Compose UI：`VesperPlayerKitComposeUi-android-<abi>.aar`
- Android Compose 示例 APK：`VesperPlayerAndroidComposeHost-android-<abi>-debug-signed.apk`
- Flutter Android 示例 APK：`VesperPlayerFlutterHost-android-<abi>-debug-signed.apk`
- iOS framework 切片：`VesperPlayerKit-ios-*.framework.zip`
- iOS XCFramework：`VesperPlayerKit.xcframework.zip`
- iOS 可选 FFmpeg components：`VesperFFmpegAVCodec.xcframework.zip`、
  `VesperFFmpegAVFormat.xcframework.zip`、`VesperFFmpegAVUtil.xcframework.zip`
- iOS 可选 plugins：`VesperPlayerRemuxFfmpegPlugin.xcframework.zip`、
  `VesperPlayerSourceNormalizerFfmpegPlugin.xcframework.zip`、
  `VesperPlayerDecoderVideoToolboxPlugin.xcframework.zip`、
  `VesperPlayerFrameProcessorDiagnosticPlugin.xcframework.zip`、
  `VesperPlayerPerformanceDiagnosticsPlugin.xcframework.zip`
- iOS FFmpeg 合规与源码：`VesperPlayerOptionalPlugins-FFmpeg-Compliance.zip`、
  `VesperPlayerOptionalPlugins-FFmpeg-<version>-source.tar.xz`
- 鸿蒙 API 26+ arm64 预览包包括 `vesper-player-kit.har`、`vesper-player-kit-arkui.har`
  和 `vesper-player-kit-arkui-ui.har`。从同一 tag 获取所需 HAR，按[本地接入指南](lib/harmony/TESTING.md#integrate-the-hars)配置依赖。
- 用于校验 release artifact 的 `SHA256SUMS.txt`

Android 打包当前仅提供 `arm64-v8a`。iOS 二进制打包仅提供 arm64 iPhoneOS
device 与 Apple Silicon Simulator。Tagged Release 会把八个 iOS 可选 framework
与 FFmpeg 合规包、唯一一份精确对应源码作为一个通过校验的完整集合发布；额外顶层
asset、额外 XCFramework slice 或与源码不一致的许可材料都会使发布失败。同一 tag
重跑时会对账 GitHub Release asset 并移除已经退役的产物。
iOS 核心 `VesperPlayerKit.xcframework` 不嵌入 FFmpeg；可选 package 由 App
target 将三个 FFmpeg component framework 与五个 plugin framework 签名并平铺为
`Frameworks/` 下的兄弟项。plugin library path 只传 plugin framework
executable，不传 FFmpeg component。所有 FFmpeg-backed 兄弟 framework 必须
来自同一个 FFmpeg profile，保证 `profile-hash.txt` 一致。

可选 SourceNormalizer、decoder 和 FrameProcessor 产物用于 diagnostics 与显式 opt-in
工作流。移动端默认播放仍以平台系统播放器优先。HDR / Dolby Vision 保持走平台系统播放；
SDK-managed native-frame 路线当前是 SDR-only，不作为 HDR-ready 路径对外声明。

桌面 plugin 支持目前是非对称的：macOS 路径覆盖 VideoToolbox native-frame 和
FrameProcessor 验证；Windows 路径以 D3D11 native-frame presenter / decoder 为
roadmap，当前没有 FrameProcessor chain；Linux 仍走 FFmpeg software path，没有
loader-backed plugin execution、native-frame presentation 或 FrameProcessor 支持。
如果配置了尚未接线的 Windows FrameProcessor 或 Linux plugin path，startup
diagnostics 会明确报告 unsupported platform capability，而不是让它看起来像已经接线。

Release AAR / XCFramework 是完全打包的二进制产物。消费这些下载物的 host app
在其自身 Gradle / Xcode 构建中不会运行本仓库的 JNI 或 FFmpeg 生成任务。

## 当前状态

当前工作区版本为 `0.12.1`，鸿蒙 HAR 独立使用预览版本 `0.9.1-harmony.0`。Android、iOS、Flutter、plugin archive 与可选
FFmpeg-backed 产物均具备面向现代 arm64 平台的受检发布路径；当前发布证据由
`CURRENT-CHECKLIST.md` 维护。

移动端生产播放仍使用 Media3 与 AVPlayer。桌面播放、SDK-managed native-frame、Native
AudioProcessor、decoder plugin、VideoFilter 与 SourceNormalizer 仍属于实验或显式
opt-in 能力。Flutter 桌面端不在当前发布集合内。

## 许可

Vesper 使用 Apache License, Version 2.0 授权。见 [LICENSE](LICENSE)。
带 FFmpeg 的可选产物受 FFmpeg 自身 LGPL/GPL 条款约束，具体取决于实际构建配置，
并单独进行跟踪。Tagged Release 中的 iOS FFmpeg-backed frameworks 必须同时附带
合规包与唯一一份精确对应源码；这些材料不属于 Vesper 的 Apache-2.0 授权范围。

额外署名与捆绑二进制说明见：

- [NOTICE](NOTICE)
- [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
