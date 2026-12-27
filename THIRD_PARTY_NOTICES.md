# Third-Party Notices

This file tracks third-party notice information for Vesper source releases and
binary distributions that bundle third-party components.

## Project License

The Vesper source repository is licensed under Apache-2.0.

- Copyright 2026 umbrella22
- Repository license: [LICENSE](LICENSE)
- Repository notice file: [NOTICE](NOTICE)

## Current Repository Status

At the source-repository level, Vesper does not currently ship generated
FFmpeg binaries or any other vendored third-party binary bundle inside the
repository root.

The checked-in FFmpeg source policy locks release source inputs
to FFmpeg **9.1** from
<https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz>. The archive SHA-256 is
`1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433`; local
source-build helpers reuse `third_party/_cache/ffmpeg-9.1.tar.xz` when it is
present. This source lock does not by itself constitute a redistributed FFmpeg
binary or satisfy the release obligations below.

Ordinary source builds resolve the latest patch in the configured FFmpeg series
(9.1 by default) independently of this release lock. Android DASH source builds
resolve the latest patch in the **libxml2 2.15** series, and optional Android
OpenSSL overlays resolve the latest patch in the **OpenSSL 3.5 LTS** series.
Release-index checks compare upstream and cached patches; missing versioned
archives are downloaded into the shared cache. An unavailable index falls back
to the highest matching cached patch. Exact-version overrides skip discovery.
Desktop source builds also compare the resolved version, source URL, and archive
digest with `vesper-ffmpeg-source.json` before reusing an installation. Existing
files alone do not bypass newer patch discovery. This receipt records the
actual build input and does not narrow the configured source series.

The worker carries a known digest for **libxml2 2.15.4** from
[the official GNOME source archive](https://download.gnome.org/sources/libxml2/2.15/libxml2-2.15.4.tar.xz),
with SHA-256
`98087fd181d9070724f3fbc65c7377db03038eb92bd882374daff44940138821`.
It also carries a known digest for **OpenSSL 3.5.9** from
[the official OpenSSL release archive](https://github.com/openssl/openssl/releases/download/openssl-3.5.9/openssl-3.5.9.tar.gz),
with SHA-256
`603f5602e2eef00d77fbd429d34dcd5822bb301757a1bc9cdb24c670f1eb859a`.
These digests verify their corresponding archives without fixing ordinary
builds to those patches. Explicit source checksum overrides remain supported;
newly resolved patches without a checked-in digest record the actual archive
SHA-256 in their build receipts.
The standard profiles remain local-only and keep OpenSSL disabled; libxml2 is
included where DASH is enabled. Dependency install receipts and Android FFmpeg
metadata record exact source identity and installed-file digests for rebuild
decisions. These source choices are build inputs, not evidence that generated
artifacts have been rebuilt or redistributed. When distributing those libraries,
retain libxml2's MIT license and OpenSSL's Apache-2.0 license and notices alongside
the FFmpeg obligations below.

An OpenSSL 3.x FFmpeg overlay built with `--enable-version3` uses the
LGPL-3.0-or-later configuration. Preserve the corresponding FFmpeg
`COPYING.LGPLv3` and referenced `COPYING.GPLv3` texts when distributing that
overlay; the standard no-OpenSSL profiles keep their separate license flags.

Release gate:

- if any Android, iOS, desktop, Flutter, or other shipped artifact bundles
  FFmpeg or any other third-party binary, update this file before cutting that
  release
- helper commands such as `scripts/vesper ffmpeg --platform android`,
  `scripts/vesper ffmpeg --platform ios`, or `scripts/vesper desktop ensure-ffmpeg`
  create local build inputs only; running them does not satisfy redistribution
  notice, source, or relinking obligations by itself
- Android artifacts that bundle `vesper-player-kit-ffmpeg-runtime` must be
  reviewed as FFmpeg redistribution artifacts. The Android
  `player-remux-ffmpeg` plugin, `player-source-normalizer-ffmpeg` plugin, and
  `vesper-player-kit-external-playback` relay FFmpeg JNI layer must not carry
  their own `libav*` copies; they depend on the shared runtime profile selected
  by the host
- stable and prerelease Maven releases publish
  `vesper-player-kit-external-playback`,
  `vesper-player-kit-source-normalizer-ffmpeg`, and
  `vesper-player-kit-remux-ffmpeg` with the one shared
  `vesper-player-kit-ffmpeg-runtime`. SourceNormalizer and remux remain direct
  opt-in dependencies and do not enter the core closure. The matching tagged
  GitHub Release carries the verified FFmpeg compliance archive and exact
  corresponding FFmpeg source archive
- iOS core `VesperPlayerKit.xcframework` must not embed FFmpeg. Optional iOS
  FFmpeg-backed remux and SourceNormalizer support uses the sibling signable
  `VesperFFmpegAVCodec.xcframework.zip`,
  `VesperFFmpegAVFormat.xcframework.zip`, and
  `VesperFFmpegAVUtil.xcframework.zip` components plus plugin XCFrameworks such
  as `VesperPlayerRemuxFfmpegPlugin.xcframework.zip` and
  `VesperPlayerSourceNormalizerFfmpegPlugin.xcframework.zip`. The FFmpeg
  component frameworks remain under FFmpeg's own redistribution boundary, and
  every FFmpeg-backed sibling's `profile-hash.txt` must match before release
- tagged iOS releases publish the three FFmpeg component frameworks, the two
  FFmpeg-backed plugins, the VideoToolbox decoder plugin, and the diagnostic
  FrameProcessor plugin as seven sibling XCFramework archives. The release is
  rejected unless it also contains
  `VesperPlayerOptionalPlugins-FFmpeg-Compliance.zip` and exactly one
  `VesperPlayerOptionalPlugins-FFmpeg-<version>-source.tar.xz` asset matching
  the framework build metadata and checksum
- mobile FrameProcessor diagnostic artifacts do not bundle FFmpeg and must stay
  outside the FFmpeg redistribution boundary unless a future implementation adds
  an FFmpeg-backed dependency
- offline MP4 export support for HLS, DASH, and FLV inputs uses the existing
  optional remux-plugin boundary and does not by itself add a repository-bundled
  FFmpeg binary

## Third-Party Runtime Tracking Requirements

The opt-in Flutter macOS package carries the Vesper desktop bridge. The
application supplies its libmpv build and any non-system libraries that build
loads. The windowed release rehearsal copies a local Homebrew runtime into a
temporary consumer app. Only the Vesper XCFramework ZIP passes to the pub
publisher.

The progressive HTTP playback transport links reqwest, rustls and AWS-LC
into the Vesper bridge. The framework includes the resolved dependency versions
and their upstream license files in `Resources/HTTP-LICENSES.txt`.

The HarmonyOS preview core HAR bundles the unmodified arm64
`libc++_shared.so` supplied by HarmonyOS Command Line Tools 26.0.0 Release,
Native SDK package `26.0.0.105`. It is dynamically linked by the official
C++ Node-API bridge. The runtime is part of the
[LLVM Project](https://llvm.org/), under Apache-2.0 WITH LLVM-exception and the
additional notices reproduced in the SDK's `native/llvm/NOTICE`. The HAR
preserves that complete file as `NOTICE-libcxx.txt`; distributors must retain
it with the binary. `build-report.json` records the runtime SHA-256, approved
dynamic dependencies and exact working source identity. The SDK runtime is
copied without rebuilding or changing its configuration. The HarmonyOS
artifacts delegate media execution to system AVPlayer and do not bundle FFmpeg.
These notices describe locally staged previews; production signing and OHPM
publication require their own release verification.

The desktop player's visual regression tests embed the unmodified Ubuntu Light
font, copyright 2011 Canonical Ltd., under the Ubuntu Font Licence 1.0. The
test font and its full licence are in `examples/basic-player/assets/fonts/`.
The player executable uses the operating system's UI font and fallback fonts.

The desktop executable statically links the WGPUI 0.4.1 framework with its
default features. It retains the original 2022–2025 Zed Industries, Inc.
copyright notice, the framework's Apache-2.0 terms and scoped MIT
notices for the Microsoft Terminal and smithay-clipboard adaptations. The
upstream aggregate license also identifies a CC-BY-SA-3.0 example illustration,
which is excluded from the vendored sources and executable. Desktop CI artifacts
include the framework license and both MIT notices.
See [framework provenance and local modifications](third_party/wgpui/VESPER.md).

The Linux desktop examples use [zbus 5.19.0](https://github.com/z-galaxy/zbus/)
for D-Bus accessibility and file dialogs. The [local backport](third_party/zbus/VESPER.md)
handles header extensions. Retain the [MIT license and copyright notice](third_party/zbus/LICENSE)
with binaries that include this code.

The original overlay's visual regression tests use skrifa 0.50.0 (MIT OR
Apache-2.0) and ab_glyph_rasterizer 0.1.10 (Apache-2.0).

When a release artifact bundles a third-party runtime, add an entry here with:

1. component name
2. exact version
3. upstream project URL
4. exact license identifier and license text location
5. whether the component is dynamically or statically linked
6. any required attribution, source-offer, or relinking obligations
7. the exact build configuration or feature flags used

## FFmpeg / LGPL Compliance Policy

This section is release guidance, not legal advice. It is based on the FFmpeg
project's public license guidance and the same boundary model used by media
SDKs such as libVLC: Vesper's SDK license is separate from the license of the
media runtime libraries redistributed with a host application.

Important boundary:

- FFmpeg is not covered by Vesper's Apache-2.0 license and is not relicensed by
  this repository
- any bundled FFmpeg binaries must keep their own license text, notices,
  copyright attribution, source availability, and relinking rights
- the exact obligations depend on the shipped FFmpeg configure flags, enabled
  external libraries, and whether the artifact uses dynamic or static linkage

Default Vesper scripts are intended to stay on the LGPL-oriented side:

- `scripts/vesper ffmpeg --platform android|ios --profile <name>` is the public
  FFmpeg build entrypoint. The `download-remux`, `relay-remux`, and `default`
  profiles validate local-only, no-OpenSSL builds and do not pass
  `--enable-gpl` or `--enable-nonfree`.
- Android and iOS `download-remux` add `--enable-decoder=aac` for local AAC format
  probing before stream-copy remuxing; their `default` and
  `source-normalizer` inherit this override. It enables FFmpeg's built-in AAC
  decoder without adding external libraries or enabling encoders, networking,
  or OpenSSL. The iOS override covers device and Apple Silicon Simulator
  slices. Media3 and AVPlayer hardware playback, video decoder selection,
  desktop FFmpeg profiles and LGPL-oriented license flags are unchanged.
- Android and Apple FFmpeg implementation scripts still support private
  lower-level arguments for Gradle/Xcode integration, but release workflows and
  public documentation should use the root `ffmpeg` command.
- Every generated ABI / slice writes `vesper-ffmpeg-build-metadata.txt`; use
  that file as the source of truth for the declared profile, profile hash,
  external dependencies, license-sensitive flags, build-time source archive
  SHA-256, full configure line, and any platform linker override in release
  notices. Apple shared-library builds record the Darwin linker flags used to
  replace FFmpeg's obsolete, no-op `-single_module` default without patching
  the corresponding upstream source.
- The scripts block `--enable-gpl` and `--enable-nonfree` unless the caller
  passes `--acknowledge-gpl-nonfree`. Passing that acknowledgement does not
  resolve licensing obligations; it only records an intentional release-owner
  decision.
- `scripts/vesper desktop ensure-ffmpeg` creates a repository-local static
  desktop fallback for development; desktop releases should prefer system or
  dynamic FFmpeg when possible, and any statically linked redistributed binary
  must include an LGPL-compliant way to relink against a modified FFmpeg build
- `scripts/vesper android remux-plugin`,
  `scripts/vesper android source-normalizer-plugin`,
  `scripts/vesper ios ffmpeg-runtime-release`, and
  `scripts/vesper ios stage-remux-plugin-release`, and
  `scripts/vesper ios stage-source-normalizer-plugin-release` are lower-level
  optional artifact commands. Repository hosts use
  `scripts/vesper ios stage-optional-plugins-release`; that command also stages
  the compliance archive and exact corresponding source archive, then verifies
  the full release set. Bundling any resulting FFmpeg component or plugin
  artifact in an app is an explicit host decision and triggers the same FFmpeg
  redistribution review

Before shipping any artifact that includes FFmpeg libraries:

1. Confirm that the final FFmpeg configure flags do not include
   `--enable-gpl` or `--enable-nonfree` unless the release intentionally moves
   to GPL terms or accepts that a nonfree FFmpeg binary may be
   non-redistributable.
2. Record the exact FFmpeg version, upstream source archive URL, source archive
   checksum, local patches, and full configure line.
3. Distribute the corresponding FFmpeg source for the exact binary being
   shipped, including any local changes and build instructions.
4. Include the applicable LGPL license text and FFmpeg copyright notices in
   the app, package, website download page, or release notes where users obtain
   the binary.
5. Preserve user relinking rights. Dynamic libraries are preferred. If FFmpeg
   is statically linked into a redistributed artifact, publish relinkable
   object files or another documented mechanism that allows relinking against a
   modified LGPL FFmpeg build.
6. Do not remove or obscure FFmpeg library names, notices, or attribution.
7. Review external libraries compiled into FFmpeg. The mobile `default` profile
   currently uses libxml2 for DASH and validates that OpenSSL stays disabled;
   overlays may add or remove dependencies, and their notices and source
   obligations must be tracked alongside FFmpeg.
8. Keep the host app's EULA, about screen, and download page consistent with
   FFmpeg's separate license and avoid terms that prohibit reverse engineering
   where LGPL relinking/debugging rights apply.

## FFmpeg Release Entry Template

Use a block like this for every Vesper release artifact that ships FFmpeg:

```text
Component: FFmpeg
Version: <fill in>
Upstream source: <URL>
Source checksum: <sha256>
Local changes: <none|patch file / diff URL>
License mode: <LGPLv2.1-or-later|LGPLv3-or-later|GPL|nonfree>
Linkage: <dynamic|static|mixed>
Build command: <scripts/vesper ...>
Configure flags: <full configure line>
Artifact scope: <Android FFmpeg runtime / Android SourceNormalizer plugin / iOS FFmpeg component frameworks / iOS remux plugin / iOS SourceNormalizer plugin / desktop app / other>
Bundled FFmpeg libraries: <libavcodec, libavformat, ...>
Bundled external libraries: <OpenSSL, libxml2, ...>
FFmpeg source location: <same release download URL / source bundle URL>
Relinking materials: <not required for dynamic-only|object files / relink docs>
User-facing notice location: <about screen / release notes / download page>
Notes: <additional attribution, patent, or platform-specific details>
```

## Android HTTP Transport Dependencies

The optional `vesper-player-kit-external-playback` Android artifact uses the
following libraries for its private relay HTTP transport:

- OkHttp 5.5.1, Copyright 2019 Square, Inc., Apache License 2.0,
  <https://square.github.io/okhttp/>.
- Okio 3.18.1, Copyright 2013 Square, Inc., Apache License 2.0,
  <https://square.github.io/okio/>.

These libraries are packaged under their own Apache-2.0 terms. Their upstream
license and notice materials must remain present in any redistributed Android
artifact that bundles them.

## Maintenance Note

This file is intentionally conservative. Do not treat it as a substitute for
checking the exact license terms of the third-party binaries that are actually
distributed in a release.
