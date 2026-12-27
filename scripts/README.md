# scripts Directory

`scripts/` contains the thin `scripts/vesper` launcher and checked-in data used by
the Rust CLI. Most build, verification, packaging, and release behavior lives in
the `player-cli` binary so local and CI execution share one implementation. The
credential-bound crates.io publisher remains a standalone shell entrypoint so it
cannot accidentally expose registry credentials through CLI arguments.

## Layout

```text
scripts/
  vesper      Unified task entrypoint
  bump-rust-version.sh       Toolchain and MSRV pin bump and consistency check
  plugin-sdk-release.sh     Rust plugin SDK verification and crates.io publisher
  ffmpeg-profiles.toml       FFmpeg profile declarations
  ffmpeg-source-policy.toml  FFmpeg source and license policy
  ios/bridge-shim/            Generated C bridge fragments and manifest
```

## Common Commands

```sh
./scripts/vesper ffi generate
./scripts/vesper ffi sync
./scripts/vesper ffi verify
./scripts/vesper ffi c-host-smoke

./scripts/vesper ffmpeg --list-profiles
./scripts/vesper ffmpeg --platform android --profile default --abi arm64-v8a
./scripts/vesper ffmpeg --platform ios --profile default --slice ios-arm64 --slice ios-simulator-arm64
./scripts/vesper android jni release arm64-v8a
./scripts/vesper android aar
./scripts/vesper android source-normalizer-plugin /tmp/vesper-android-source-normalizer release --profile default
./scripts/vesper android decoder-mediacodec-plugin /tmp/vesper-android-decoder release
./scripts/vesper android stage-release
VESPER_ANDROID_INCLUDE_OPTIONAL_PLUGINS=1 ./scripts/vesper android stage-release
./scripts/vesper android sample-apks /tmp/vesper-android-samples arm64-v8a
./scripts/vesper android publish-maven-central vMAJOR.MINOR.PATCH --dry-run

./scripts/vesper harmony --command-line-tools /path/to/command-line-tools doctor
./scripts/vesper harmony audit-dependencies --offline
./scripts/vesper harmony check-shared --offline
./scripts/vesper harmony --command-line-tools /path/to/command-line-tools kit-host-contracts
./scripts/vesper harmony --command-line-tools /path/to/command-line-tools kit-har --offline
./scripts/vesper harmony --command-line-tools /path/to/command-line-tools kit-consumer --har target/harmony-kit/dist/vesper-player-kit.har
./scripts/vesper harmony --command-line-tools /path/to/command-line-tools kit-consumer --har target/harmony-kit/dist/vesper-player-kit.har --ui
./scripts/vesper harmony --command-line-tools /path/to/command-line-tools kit-consumer --har target/harmony-kit/dist/vesper-player-kit.har --no-internet
./scripts/vesper harmony --command-line-tools /path/to/command-line-tools kit-consumer --har target/harmony-kit/dist/vesper-player-kit.har --example
./scripts/vesper harmony kit-verify --hap target/harmony-kit/dist/vesper-harmony-ui-consumer-unsigned.hap

./scripts/vesper ios ffi release
./scripts/vesper ios bootstrap-bridge-shim
./scripts/vesper ios sync-bridge-shim
./scripts/vesper ios verify-bridge-shim
./scripts/vesper ios stage-optional-plugins-release /private/tmp/vesper-ios-release --profile source-normalizer ios-arm64 ios-simulator-arm64
./scripts/vesper ios verify-optional-plugins-release /private/tmp/vesper-ios-release
./scripts/vesper ios verify-optional-plugins-device /private/tmp/vesper-ios-release \
  --device <UDID> \
  --development-team <TEAM_ID> \
  --output-directory /private/tmp/vesper-ios-device-evidence \
  --allow-provisioning-updates
./scripts/vesper ios verify-playback-lifecycle-device \
  --device <UDID> \
  --development-team <TEAM_ID> \
  --output-directory /private/tmp/vesper-ios-playback-lifecycle \
  --allow-provisioning-updates
./scripts/vesper ios verify-app-store-layout /path/to/App.app
VESPER_IOS_OPTIONAL_RELEASE_FIXTURE=/private/tmp/vesper-ios-release \
  cargo test -p vesper-player-cli --test ios_release_regressions \
  ios_optional_release_real_fixture_rejects_policy_drift \
  -- --ignored --exact --nocapture --test-threads=1
./scripts/vesper ios kit-xcframework
./scripts/vesper ios stage-release /private/tmp/vesper-ios-release
./scripts/vesper ios verify-release /private/tmp/vesper-ios-release --scope core
./scripts/vesper ios stage-release /private/tmp/vesper-ios-release --include-optional-plugins
./scripts/vesper ios verify-release /private/tmp/vesper-ios-release --scope complete
./scripts/vesper ios publish-spm-index \
  vMAJOR.MINOR.PATCH \
  /private/tmp/vesper-ios-release/VesperPlayerKit.xcframework.zip \
  --source-repository umbrella22/Vesper \
  --dry-run

./scripts/vesper desktop ensure-ffmpeg
./scripts/vesper desktop verify-decoder-videotoolbox loader
./scripts/vesper desktop verify-remux

./scripts/vesper mobile verify-no-remux android
./scripts/vesper mobile verify-no-remux ios
./scripts/vesper mobile verify-binary-names
./scripts/vesper flutter stage-pub /tmp/vesper-flutter-pub
./scripts/vesper flutter pub-dry-run /tmp/vesper-flutter-pub
VESPER_FLUTTER_INCLUDE_OPTIONAL_PLUGINS=1 ./scripts/vesper flutter pub-dry-run /tmp/vesper-flutter-pub
./scripts/vesper release set-version MAJOR.MINOR.PATCH --date YYYY-MM-DD
./scripts/vesper release prepare-from-tag vMAJOR.MINOR.PATCH
./scripts/vesper release tag-channel vMAJOR.MINOR.PATCH
./scripts/vesper release verify-current
./scripts/vesper release notes <tag> [output-path]

./scripts/plugin-sdk-release.sh verify MAJOR.MINOR.PATCH
./scripts/plugin-sdk-release.sh status MAJOR.MINOR.PATCH
./scripts/plugin-sdk-release.sh publish MAJOR.MINOR.PATCH
```

`release set-version` atomically aligns the Rust workspace, standalone
first-party plugin Cargo manifests and lockfiles, plugin compatibility ranges,
Android/iOS bundle metadata, Flutter packages, and changelog headings.
`release verify-current` checks the same version surface.

`release notes` reads the requested tag's root `CHANGELOG.md`, not the working
copy or Git commit subjects. Each new version entry must contain
`<!-- release-notes:en -->` and `<!-- release-notes:zh-CN -->` blocks with the
same release changes in English and Simplified Chinese. Keep category headings,
lists, and other Markdown inside those blocks; the generator preserves them in
the corresponding GitHub Release summary. Missing, empty, or duplicate version
or locale sections fail generation. Prerelease tags require their exact version
entry. `release set-version` moves these blocks from `Unreleased` into the new
version along with the rest of its changelog content.

## Rust Toolchain

The build toolchain is pinned in `rust-toolchain.toml`; CI jobs read that file
through `.github/actions/setup-rust` and do not carry their own version pins.
The workspace MSRV is declared by `rust-version` in `Cargo.toml` and may stay
below the build toolchain until a language, library, or dependency requirement
forces it to move. Generated plugin manifests inherit the workspace MSRV at
build time. Cross-compilation targets are installed by each platform build
setup rather than required for every checkout.

Update the pins with:

```sh
./scripts/bump-rust-version.sh bump 1.100.0          # toolchain only
./scripts/bump-rust-version.sh bump 1.100.0 --msrv   # toolchain and MSRV
./scripts/bump-rust-version.sh msrv 1.100.0          # MSRV only
./scripts/bump-rust-version.sh check                 # verify every pin agrees
```

A directory-level `rustup override` takes precedence over the toolchain file.
`rustup show active-toolchain` reports the selected toolchain and its source;
`rustup override unset` from the repository root removes an obsolete override
without changing the global default toolchain.

Cargo 1.100 desktop plugin verification reads the selected `compiler-artifact`
path from the build's JSON output. Custom target/build directories and target
triples therefore follow Cargo's configuration. Explicit plugin-path environment
overrides continue to select an existing artifact without rebuilding it.

The repository configures a three-day minimum publication age for newly resolved
registry dependencies. Existing lockfile entries remain usable. Registries must
provide publication timestamps for this policy to apply; `cargo install` does
not apply it. For a reviewed urgent update, use
`CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update -p <crate> --precise <version>`.
The build toolchain enforces this resolver policy; the older MSRV is retained
for source compatibility checks.

## Rust Plugin SDK Release

The public Rust packages use `vesper-player-*` crates.io identities while their
library targets and downstream dependency keys remain `player_*` / `player-*`.
The standalone publisher encodes the dependency order from the raw ABI and
macros through the author SDK, packaging and host layers, loader, and CLI.

Run `plugin-sdk-release.sh verify` before pushing the release commit. The
command tests all public packages and creates their `.crate` archives in an
isolated source snapshot, so local Git submodule metadata and working-tree build
artifacts cannot affect the package contents. The script invokes the toolchain
pinned in `rust-toolchain.toml` through `rustup`, independent of the caller's
default or local directory override. Pre-publication archives resolve
same-release dependencies through temporary Cargo config patches; those patches
are not written into the source tree or published manifests. After the release commit is on `main` and
its CI checks are green, create and push the annotated
`plugin-sdk-v<version>` tag on that same commit. The dedicated workflow enters
the protected `cargo.io` GitHub Environment, maps its `CARGOTOKEN` secret to
Cargo's standard registry environment variable, and publishes the crates in
dependency order. It also rebuilds the CLI on Linux and Windows (x64 and arm64) and Apple Silicon
macOS. The independent GitHub Release is published with
`SHA256SUMS.txt` only after both crates.io publication and all five CLI builds
succeed.

The publisher does not accept a token argument, skips versions already visible
on crates.io only when their registry checksums match the locally generated
archives, waits for registry indexing between dependency layers, retries only
explicit crates.io HTTP 429 responses with bounded backoff, and can be rerun
after an interrupted upload. For manual recovery, configure Cargo's
credential with an interactive `cargo login`, run `plugin-sdk-release.sh
publish`, and confirm the complete package set with `plugin-sdk-release.sh
status`. A partially published tag can instead be resumed in the protected
GitHub Environment by dispatching the release workflow from `main` with its
existing `plugin-sdk-v<version>` tag. Recovery requires the current `origin/main`
commit and an ancestor release tag. It checks that the Plugin SDK production
sources, manifests, lockfile, toolchain, public plugin resources, and CLI archive
documents match the tag; CLI integration tests and unrelated platform wrappers
may contain fixes. The workflow validates the repaired checkout, publishes the
Rust package set, rebuilds all five CLI archives, and completes the GitHub
Release. Release notes record both the original tag commit and the commit used
to build the artifacts. Existing registry archives must still match their
published checksums before publication can resume.
Product tags such as `v0.5.0` are never moved or reused for this distribution.

`ios bootstrap-bridge-shim` is an explicit migration/import command. It
reconstructs the checked-in bridge manifest and C fragments from the current
`VesperPlayerKitBridgeShim.c/.h`; it does not regenerate the final C/H output.
Run it when an API was added to the generated bridge before its manifest and
fragments were recorded, then run `ios sync-bridge-shim` and
`ios verify-bridge-shim`. Ordinary sync refuses to remove public bridge
functions unless `--allow-public-api-removal` is passed explicitly.

### Desktop FFmpeg

Rust targets that link FFmpeg use the repository-local installation under
`third_party/ffmpeg/desktop` when present, or discover a system build through
`pkg-config` or Homebrew. `./scripts/vesper desktop ensure-ffmpeg` provisions
the local installation on macOS. When overriding its location, also add its
`lib/pkgconfig` directory to `PKG_CONFIG_PATH` for subsequent Cargo builds.

| Setting | Effect |
| --- | --- |
| `VESPER_DESKTOP_FFMPEG_DIR` | Select a different installation directory. |
| `VESPER_FFMPEG_SERIES` or `VESPER_DESKTOP_FFMPEG_SERIES` | Select a release series. The desktop-specific setting takes precedence. |
| `VESPER_FFMPEG_VERSION` or `VESPER_DESKTOP_FFMPEG_VERSION` | Pin an exact version. The desktop-specific setting takes precedence. |
| `VESPER_DESKTOP_FFMPEG_SOURCE_ARCHIVE` or `VESPER_DESKTOP_FFMPEG_SOURCE_URL` | Supply a local archive or an upstream source URL. |
| `VESPER_THIRD_PARTY_SOURCE_CACHE_DIR` | Override the shared source cache, normally `third_party/_cache`. |

### Desktop UI

`cargo run --release -p basic-player -- path/to/video.mp4` starts the GPUI
player. The workspace-pinned compiler builds the example, which requires Rust
1.100 or newer. The SDK crates retain their workspace MSRV. Linux desktop
builds need the Pango 1.50+, Cairo 1.18+, HarfBuzz, Fontconfig and FreeType
development packages alongside X11, Wayland and FFmpeg. The Linux CI package
list is in [.github/actions/install-linux-desktop-deps](../.github/actions/install-linux-desktop-deps/action.yml).

The opt-in integration test opens ordinary windows on a graphical desktop.
It exercises ordered file drops, append during playback, natural queue
advance, stop, session volume and local resume. It also downloads local HLS,
checks the exported MP4 with `ffprobe`, and closes and reopens the player.
Resume bookmarks for the test live in its temporary directory. Supply a local
seekable H.264 MP4 of at least ten seconds, with an optional AAC audio track.
The test uses `ffmpeg` to generate its HLS fixture and requires shared libmpv.

```sh
VESPER_WINDOW_TEST_MEDIA="/absolute/path/to/test.mp4" \
  cargo test --locked -p basic-player --features window-tests --test desktop-window
```

Set `VESPER_WINDOW_TEST_HDR` to a PQ or HLG fixture for final-drawable readback.
On macOS, `VESPER_WINDOW_TEST_DISPLAY` selects the zero-based screen index.
`VESPER_WINDOW_TEST_REQUIRE_EDR=1` checks for above-white video in the float
drawable. `VESPER_WINDOW_TEST_REQUIRE_SDR=1` checks for tone-mapped video in
an 8-bit drawable. `VESPER_WINDOW_TEST_CAPTURE_DIR` saves the GPUI controls
and the original overlay rendered from the same paused state.

## Gradle Resolution

The Rust CLI resolves Gradle through the same policy in local and CI runs.
GitHub Actions installs Gradle with `gradle/actions/setup-gradle`; local runs
use a cached project distribution under `.gradle/wrapper/dists/**/bin/gradle`
and fail clearly when that cache is absent. Each Android project also keeps its
Gradle service home under `<project>/.gradle/gradle-user-home`; the repository
root does not contain shared Gradle state. An explicit non-empty
`GRADLE_USER_HOME` override still takes precedence. Invoke Android commands
through `./scripts/vesper`; no shell helper is required.

The Android library and Compose host pin Gradle 9.9.4. The Flutter Android
host pins Gradle 9.3.1 for compatibility with Flutter 3.47.2. Release jobs
use Flutter 3.50.4. Shared package CI tests both Flutter versions, and Android
CI builds APKs with Flutter 3.47.2 on Gradle 9.3.1 and Flutter 3.50.4 on
Gradle 9.5.0. All builds use AGP 9.1.1.

## GitHub Actions

Every workflow that invokes `./scripts/vesper` first runs the local
`.github/actions/setup-vesper-cli` composite action. The action installs the
toolchain pinned in `rust-toolchain.toml`, builds `player-cli` once with
`cargo build --locked --release`, and exports the resulting executable through
`VESPER_CLI`. The thin `scripts/vesper` launcher then executes that prebuilt
binary instead of running Cargo for every command. On Windows, CLI steps that use the launcher explicitly
select Bash while the setup action exports `vesper.exe`.

The workflow split is intentional:

- `boundary-ci.yml` verifies repository contracts and boundary invariants.
- `desktop-ci.yml` runs Rust lint/test gates plus desktop plugin, FFI, and remux
  checks across Linux, macOS, and Windows.
- `mobile-hosts-ci.yml` builds and tests the Android and iOS host integrations;
  its iOS job verifies archives and Simulator behavior without claiming a
  signed physical-device result.
- `flutter-ci.yml` analyzes, tests, and packages the federated Flutter hosts.
- `mobile-lib-release.yml` stages and verifies tagged Android/iOS release
  assets, publishes the GitHub Release, then publishes stable or prerelease
  Android coordinates to Maven Central and the matching iOS binary package
  through its SwiftPM index repository. The Maven set contains eight
  coordinates, including the opt-in SourceNormalizer, remux, and performance
  diagnostics plugins.
- `flutter-pub-release.yml` publishes stable or prerelease Flutter packages
  after applying tag-derived version metadata and waiting for all hosted Maven
  and SwiftPM dependencies.

The signed iOS physical-device acceptance command remains a release-owner gate
because it requires a connected device, a current Apple Development identity,
and device trust. A successful archive-only CI job does not replace its retained
device evidence and XCResult.

Stable GitHub Releases are assembled as drafts. The workflow reconciles and
hash-verifies every draft asset before making the release public. A published
stable release is immutable: reruns validate its remote asset names and its
published `SHA256SUMS.txt`, then continue any interrupted Maven Central or
SwiftPM publication without replacing release files.

## Flutter Pub Publishing

Repository `pubspec.yaml` files use publish-ready hosted constraints. Local
development uses generated, ignored `pubspec_overrides.yaml` files:

```sh
./scripts/vesper flutter local-overrides --include-optional-plugins
```

Flutter CI generates the same overrides before resolving package or example
dependencies. Source validation therefore does not depend on the checkout's
package version already being available from pub.dev.

The pub helpers stage temporary packages, copy the root license, remove any
local-only publication metadata, and normalize internal package constraints for
the selected version. If no version argument is passed, the staging helper uses
the current `vesper_player` package version.

Default Flutter pub staging, dry-run, and publish commands include only the
main package family. Optional native dependency packages such as
`vesper_player_source_normalizer_ffmpeg` are skipped unless
`VESPER_FLUTTER_INCLUDE_OPTIONAL_PLUGINS=1` is set.

The tag workflow publishes the default six-package Flutter family followed by
`vesper_player_source_normalizer_ffmpeg` and
`vesper_player_remux_ffmpeg`. The two optional packages are published only
after their matching native artifacts, FFmpeg compliance archive, exact
corresponding source archive, seven Maven coordinates, and capability-level
SwiftPM products are available.

The macOS preview has a separate opt-in path. On a Mac, build the bridge with
`./scripts/flutter/build-macos-bridge.sh`, then pass `--include-macos` to
`flutter stage-pub`, `flutter pub-dry-run` or `flutter pub-publish`.
The pub package contains the arm64 Vesper XCFramework ZIP. The consuming
app supplies libmpv. Run `./scripts/flutter/verify-macos-consumer.sh STAGE`
against a staged family to exercise playback and offline downloads in a new
macOS application. The same script accepts `--hosted VERSION` after publication.

Each product tag builds and tests the arm64 bridge and publishes
`VesperDesktop.xcframework.zip` with `SHA256SUMS.txt` on GitHub Releases.
After the matching mobile Flutter packages are available, the macOS pub
publisher downloads that ZIP, checks its SHA-256 and embeds it in
`vesper_player_macos`. A fresh macOS consumer exercises the published package.
Enable trusted publishing for the macOS package and set the GitHub repository
variable `VESPER_FLUTTER_PUBLISH_MACOS=true` to run these two jobs.

For publication with the package owner's Dart credentials, download and
verify the same GitHub Release ZIP, then place it in
`lib/flutter/vesper_player_macos/macos/vesper_player_macos/` in the matching
tag checkout. Run `flutter pub-publish` with `--include-macos` and the
tagged publication version after the mobile Flutter packages are available.

Linux and Windows share the opt-in `vesper_player_desktop` package on pub.dev.
The tag workflow downloads all four `vesper-flutter-{linux,windows}-{x64,arm64}.zip`
files and `SHA256SUMS.txt` from the GitHub Release. Pass their directory to
`flutter stage-pub`, `flutter pub-dry-run` or `flutter pub-publish` with
`--desktop-archives DIR`. The CLI checks each archive's SHA-256 and package
version and stages the four bridges, both MSVC import libraries and the
per-target license notices. The host supplies libmpv.

Enable trusted publishing for `vesper_player_desktop` and set the GitHub
repository variable `VESPER_FLUTTER_PUBLISH_DESKTOP=true`. After publication,
four native runners build a fresh Release app with dependencies from pub.dev,
compare its bundled bridge to the hosted package and verify windowed playback,
the first video texture and session audio state. For an existing release,
dispatch **Flutter desktop SDK archives** with its `hosted_version` input or
run `scripts/flutter/verify-texture-consumer.py --hosted VERSION --play`
on a matching host (use `xvfb-run -a python3` on headless Linux).

Release workflows do not hardcode product versions. They derive the numeric
product version and full publication version from the pushed tag, apply them to
the CI workspace with
`./scripts/vesper release prepare-from-tag "$RELEASE_TAG"`, and verify the
updated metadata before packaging. Stable tags publish `MAJOR.MINOR.PATCH`;
prerelease tags publish the full version such as `MAJOR.MINOR.PATCH-rc.1` to
Maven Central, SwiftPM, and pub.dev while Cargo and platform bundle versions
retain the numeric base.

pub.dev accepts GitHub OIDC publication only from a tag-push workflow. The
first version of each package must be published interactively by its initial
uploader; after that, configure each package for repository
`umbrella22/Vesper`, tag pattern `v{{version}}`, and GitHub environment
`pub.dev` before relying on stable-tag automation.

Publish the first version of the default six-package family from the release
checkout with the final owner account:

```sh
./scripts/vesper flutter pub-publish \
  /tmp/vesper-flutter-pub-MAJOR.MINOR.PATCH \
  MAJOR.MINOR.PATCH \
  --include-optional-plugins=false
```

The publish helper checks the exact package version on pub.dev before every
upload. Re-running the same command after a network, authentication, or
pub.dev rate-limit failure skips versions that were already accepted and
continues in dependency order. During one uninterrupted first publication it
also respects pub.dev's new-package burst window before creating a fifth
package. If pub.dev reports that the account-level creation limit is already
exhausted by an earlier process, wait for the reported window and rerun the
same command.

The release workflow runs `dart-lang/setup-dart` before Flutter so the Dart pub
client receives the short-lived GitHub OIDC credential. It does not use a
long-lived `PUB_TOKEN` secret.

## Mobile FFmpeg Profiles

The public mobile FFmpeg entrypoint is the root command:
`./scripts/vesper ffmpeg --platform android|ios|all --profile <name>`.
Profiles are declared in `scripts/ffmpeg-profiles.toml`. The resolver supports
profile inheritance, platform overrides, validation policy, and command-line
overlays. `download-remux`, `relay-remux`, and `default` keep local remux
semantics by validating `--disable-network` and `--disable-openssl`.

On Android and iOS, `download-remux` enables `--enable-decoder=aac` for format probing
of raw AAC and its AudioSpecificConfig in local FLV files. This lets
`avformat_find_stream_info` determine the AAC sample rate and frame size before
stream-copy remuxing. Their `default` and `source-normalizer` profiles inherit this
override. Encoders remain disabled, networking and OpenSSL remain forbidden,
and the Media3 and AVPlayer hardware playback paths are unchanged. The iOS
override applies to both device (`ios-arm64`) and Apple Silicon Simulator
(`ios-simulator-arm64`) slices. It enables only the built-in AAC probe decoder;
video decoding and desktop FFmpeg profiles are unchanged.

```sh
./scripts/vesper ffmpeg \
  --platform android \
  --profile default \
  --abi arm64-v8a

./scripts/vesper ffmpeg \
  --platform ios \
  --profile download-remux \
  --slice ios-arm64 \
  --slice ios-simulator-arm64
```

Android FFmpeg runtime packaging is split from consumers. The root command builds
`vesper-player-kit-ffmpeg-runtime` by default; pass `--android-artifact prebuilts`
only when a private flow needs raw prebuilts. Default standalone Android release
staging publishes the host kit and Compose AARs only. Stable and prerelease
Maven publication adds external playback, the shared FFmpeg runtime,
SourceNormalizer, and remux as hosted coordinates. SourceNormalizer and remux
remain direct opt-ins; their POMs close over the same-version core and runtime.
Set `VESPER_ANDROID_INCLUDE_OPTIONAL_PLUGINS=1`, or run the dedicated plugin
build commands, to produce the complete source-staged set with the MediaCodec
decoder AAR. `player-remux-ffmpeg`,
`player-source-normalizer-ffmpeg`, and the external-playback relay FFmpeg JNI
library must package only their own plugin/JNI libraries and depend on the
shared runtime AAR.

```sh
./scripts/vesper ffmpeg --platform android --profile default --abi arm64-v8a
./scripts/vesper android remux-plugin /tmp/vesper-android-remux release --profile download-remux
./scripts/vesper android source-normalizer-plugin /tmp/vesper-android-source-normalizer release --profile default
```

The external-playback relay FFmpeg JNI library is built by the Android
`vesper-player-kit-external-playback` Gradle module through its private
`buildRelayFfmpegAndroidJni` task. Release and example builds use the `default`
profile so the shared runtime and relay JNI profile hashes match.

iOS core kit packaging does not include FFmpeg. Local `stage-release` calls are
core-only unless `--include-optional-plugins` is passed or the lower-priority
`VESPER_IOS_INCLUDE_OPTIONAL_PLUGINS=1` environment setting is present. Tagged
release CI enables that option and publishes the optional FFmpeg runtime, remux,
SourceNormalizer, and decoder XCFrameworks. Repository native
and Flutter hosts use one canonical optional staging entrypoint:

```sh
./scripts/vesper ios stage-optional-plugins-release /tmp/vesper-ios-release \
  --profile source-normalizer \
  ios-arm64 ios-simulator-arm64
```

This produces three FFmpeg component XCFrameworks (`VesperFFmpegAVCodec`,
`VesperFFmpegAVFormat`, and `VesperFFmpegAVUtil`) plus Remux,
SourceNormalizer, and VideoToolbox decoder plugin XCFrameworks. The App target
embeds and signs them as six top-level sibling frameworks. Flat dylibs, nested frameworks, and the legacy umbrella runtime are
not distributable layouts. The release verifier also requires exactly one
device framework slice and one Simulator framework slice, each with exactly one
`arm64` architecture and matching bundle, SDK, and Mach-O platform metadata.
Extra top-level release assets and extra XCFramework slices fail verification.
Optional staging also emits
`VesperPlayerOptionalPlugins-FFmpeg-Compliance.zip` and exactly one versioned
corresponding-source tarball. Verification compares the packaged LGPL and
FFmpeg license files with that source, compares the Vesper notices with the
checkout, and checks the rebuild and relinking instructions. Release staging
forces a fresh FFmpeg source build instead of reusing cached dylibs. Run the
verifier or its release regressions directly with:

```sh
./scripts/vesper ios verify-release /tmp/vesper-ios-release --scope complete
./scripts/vesper ios verify-optional-plugins-release /tmp/vesper-ios-release
VESPER_IOS_OPTIONAL_RELEASE_FIXTURE=/tmp/vesper-ios-release \
  cargo test -p vesper-player-cli --test ios_release_regressions \
  ios_optional_release_real_fixture_rejects_policy_drift \
  -- --ignored --exact --nocapture --test-threads=1
```

The physical-device verifier is a separate execution gate from
`verify-release --scope complete`. It retains the verified optional Release
snapshot through project generation, Release XCTest execution, and XCResult
parsing. Acceptance requires exactly 3 passed, 0 failed, 0 skipped, and 0
expected failures. The new output directory retains
`verified-release-inputs.json`, with both original Release ZIP and sanitized
tested ZIP SHA-256 values, plus `VesperOptionalPlugins.xcresult`.

Every FFmpeg-backed framework writes `profile-hash.txt`; staging and app-layout
verification fail if the hashes do not match. Plugin XCFrameworks must not
contain duplicate `libav*`, `libsw*`, `libxml2*`, `libssl*`, or `libcrypto*`
libraries. SourceNormalizer can participate through an explicit normalized
resource route. Decoder participation requires the opt-in SDK-managed
native-frame route.

Supported overlays are:

- `--extra-libraries`
- `--extra-demuxers`
- `--extra-muxers`
- `--extra-protocols`
- `--extra-parsers`
- `--extra-bsfs`
- `--extra-configure-arg`
- `--tls-backend none|openssl` for Android
- `--tls-backend none|securetransport` for Apple

Lists may be comma or space separated. CI and documentation should use the root
`ffmpeg` command for runtime prebuilts; private Gradle/Xcode build phases may
consume the resolved artifacts produced by that command.

Resolved profile outputs are written under
`third_party/ffmpeg/<platform>/profiles/` by default. Every prebuilt slice writes
`vesper-ffmpeg-build-metadata.txt` with the declared profile, profile hash,
external dependencies, license-sensitive flags, source archive SHA-256, full
configure line, and platform linker overrides. Apple builds record the Darwin
shared-library flags used in place of FFmpeg's obsolete `-single_module`
default; the upstream source archive remains unmodified.
Source archives are cached under `third_party/_cache` by default; override this
with `VESPER_THIRD_PARTY_SOURCE_CACHE_DIR` when local automation keeps third-party
tarballs somewhere else.

## Conventions

- The default Android ABI is `arm64-v8a`; override it with command arguments or `RUST_ANDROID_ABIS`.
- The default Android NDK version is `30.0.16248370`. Gradle and CI pin that
  version. The Rust CLI honors explicit overrides and otherwise resolves a
  complete installation from `ANDROID_SDK_ROOT` / `ANDROID_HOME`, including a
  fallback installed NDK when the default version is unavailable.
- The default Apple/iOS slices are `ios-arm64` and `ios-simulator-arm64`; do not reintroduce x86 / x86_64 distribution slices.
- iOS CLI build commands pass the resolved SDK root `Cargo.toml` through
  `--manifest-path` so they can run from Xcode build phases, Flutter plugin
  builds, CI workspaces, or temporary directories.
- FFmpeg, OpenSSL, and libxml2 version, source URL, source archive, and output
  directory overrides continue to use the existing `VESPER_*` environment
  variable semantics.
- FFmpeg source builds default to the shared audited source series declared in
  `scripts/ffmpeg-source-policy.toml` (9.1 series, with a separate 9.1 release
  lock). The resolver checks upstream release indexes even with a populated
  cache and selects the highest matching patch available upstream or locally.
  It downloads missing versioned archives into `third_party/_cache`; an index
  failure falls back to the highest matching cached patch. Use
  `VESPER_FFMPEG_SERIES` / `VESPER_<PLATFORM>_FFMPEG_SERIES` for intentional
  series moves, and `VESPER_FFMPEG_VERSION` /
  `VESPER_<PLATFORM>_FFMPEG_VERSION` only for exact-version reproduction.
- Desktop `ensure-ffmpeg` resolves the source before checking an existing local
  install. Its `vesper-ffmpeg-source.json` receipt records the actual version,
  source URL, and archive SHA-256. A changed or missing receipt triggers a staged
  rebuild; a failed replacement preserves the previous install. This receipt
  records build provenance and does not pin ordinary version selection.
- Android OpenSSL provisioning is opt-in through FFmpeg TLS overlays and uses
  the OpenSSL 3.5 LTS series by default. The resolver uses the same upstream and cache
  patch selection as FFmpeg. Override `VESPER_ANDROID_OPENSSL_SERIES` only for
  intentional LTS-series moves and `VESPER_ANDROID_OPENSSL_VERSION` only for
  exact-version reproduction.
- Android DASH source builds resolve the latest patch in the libxml2 2.15
  series using the same policy. `VESPER_ANDROID_LIBXML2_SERIES` selects a series,
  and `VESPER_ANDROID_LIBXML2_VERSION` selects an exact release. Exact version
  overrides skip release-index queries. Dependency receipts record actual
  archive and installed-file digests, so dependency patch changes invalidate
  the dependency install and FFmpeg output built against it.
- Shell implementation helpers are not part of the supported interface. Keep
  argument parsing and build behavior in the Rust CLI.
