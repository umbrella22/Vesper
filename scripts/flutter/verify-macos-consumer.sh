#!/usr/bin/env bash
# Exercise the public packages from a freshly generated, ordinary macOS window.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd -P)"
work="$(mktemp -d "${TMPDIR:-/tmp}/vesper-macos-consumer.XXXXXX")"
trap 'rm -rf "$work"' EXIT
if [[ $# == 2 && $1 == --hosted ]]; then
  version="$2"
elif [[ $# == 1 && -d $1/vesper_player_macos ]]; then
  stage="$(cd "$1" && pwd -P)"
  version="$(awk '/^version: / {print $2}' "$stage/vesper_player_macos/pubspec.yaml")"
  ln -s "$stage" "$work/packages"
else
  echo "Usage: $0 STAGED_PACKAGES | --hosted VERSION" >&2
  exit 2
fi
consumer="$work/vesper_preview_consumer"
flutter create --no-pub --empty --platforms=macos "$consumer"
cp "$root/fixtures/plugins/flutter-desktop-consumer/main.dart" "$consumer/lib/main.dart"
mkdir -p "$consumer/assets" "$consumer/integration_test"
cp "$root/examples/flutter-host/integration_test/"macos_*.dart "$consumer/integration_test/"
cat > "$consumer/integration_test/preview_test.dart" <<'DART'
import 'macos_dash_test.dart' as dash;
import 'macos_download_test.dart' as downloads;
import 'macos_playback_test.dart' as playback;
import 'macos_source_options_test.dart' as sources;

void main() {
  playback.main();
  sources.main();
  downloads.main();
  dash.main();
}
DART
media="$consumer/assets/tracks.mkv"
if [[ -n ${VESPER_MACOS_TRACK_FIXTURE:-} ]]; then
  cp "$VESPER_MACOS_TRACK_FIXTURE" "$media"
else
  printf '1\n00:00:00,000 --> 00:00:30,000\nVesper captions\n' > "$work/captions.srt"
  ffmpeg -nostdin -hide_banner -loglevel error \
    -f lavfi -i testsrc2=size=640x360:rate=24 \
    -f lavfi -i sine=frequency=440 -f lavfi -i sine=frequency=660 -i "$work/captions.srt" \
    -map 0:v -map 1:a -map 2:a -map 3:s -t 45 \
    -vf 'drawbox=x=0:y=ih*0.6:w=iw:h=ih*0.4:color=black:t=fill' \
    -c:v mpeg4 -q:v 4 -c:a aac -c:s srt "$media"
fi
ffmpeg -nostdin -hide_banner -loglevel error -f lavfi -i testsrc2=size=320x180:rate=12 \
  -t 8 -c:v libx264 -g 24 -movflags +dash+global_sidx "$consumer/assets/dash-video.mp4"
ffmpeg -nostdin -hide_banner -loglevel error -f lavfi -i sine=frequency=330:sample_rate=48000:duration=10 \
  -c:a aac -frag_duration 1000000 -movflags +dash+global_sidx "$consumer/assets/dash-audio.m4a"
cd "$consumer"
printf '\nEXCLUDED_ARCHS[sdk=macosx*] = x86_64\n' >> macos/Runner/Configs/AppInfo.xcconfig
# Keep native-window OCR in the consumer fixture, outside the distributed plugin.
python3 - "$root/fixtures/plugins/flutter-macos-pub-consumer/WindowSubtitles.swift" <<'PY'
from pathlib import Path
import sys

runner = Path('macos/Runner/MainFlutterWindow.swift')
text = runner.read_text()
marker = 'RegisterGeneratedPlugins(registry: flutterViewController)'
if text.count(marker) != 1:
    raise SystemExit('Could not locate the generated plugin registration')
runner.write_text(text.replace(marker, marker + '\n    registerSubtitleWindowProbe(self, flutterViewController.engine.binaryMessenger)')
                  + '\n' + Path(sys.argv[1]).read_text())
PY
if [[ -n ${stage:-} ]]; then
  {
    echo 'dependency_overrides:'
    for package in vesper_player vesper_player_macos vesper_player_platform_interface vesper_player_android vesper_player_ios; do
      printf '  %s:\n    path: ../packages/%s\n' "$package" "$package"
    done
  } > pubspec_overrides.yaml
fi
# Keep the generated template and add only the dependencies and asset used by the tests.
python3 - "$version" <<'PY'
from pathlib import Path
import sys

spec = Path('pubspec.yaml')
text = spec.read_text().replace('\ndependencies:\n', f'\ndependencies:\n  vesper_player: {sys.argv[1]}\n  vesper_player_macos: {sys.argv[1]}\n')
text = text.replace('\ndev_dependencies:\n', '\ndev_dependencies:\n  integration_test:\n    sdk: flutter\n')
spec.write_text(text.replace('\nflutter:\n', '\nflutter:\n  assets:\n    - assets/\n'))
PY
# Loopback transfer and download tests need the outgoing network entitlement.
for entitlements in macos/Runner/{DebugProfile,Release}.entitlements; do
  /usr/libexec/PlistBuddy -c 'Set :com.apple.security.network.client true' "$entitlements" 2>/dev/null ||
    /usr/libexec/PlistBuddy -c 'Add :com.apple.security.network.client bool true' "$entitlements"
done
# The sandboxed host supplies its test-only libmpv. Package the dependency
# closure inside this temporary app before Xcode signs each configuration.
runtime="$consumer/macos/HostRuntime"
mkdir -p "$runtime"
cp -L "$(brew --prefix mpv)/lib/libmpv.2.dylib" "$runtime/"
chmod u+w "$runtime/libmpv.2.dylib"
python3 -m venv "$work/tools"
"$work/tools/bin/python" -m pip --disable-pip-version-check install --quiet 'delocate==0.13.0'
"$work/tools/bin/delocate-path" -d -L . "$runtime"
python3 - <<'PY'
from pathlib import Path

project = Path('macos/Runner.xcodeproj/project.pbxproj')
text = project.read_text()
embed = 'macos_assemble.sh embed'
if text.count(embed) != 1:
    raise SystemExit('Could not locate the generated Flutter embed build phase')
copy = r'ditto \"$PROJECT_DIR/HostRuntime\" \"$TARGET_BUILD_DIR/$FRAMEWORKS_FOLDER_PATH\"'
project.write_text(text.replace(embed, embed + ' && ' + copy))
PY
if [[ -n ${stage:-} ]]; then
  flutter pub get
else
  # pub.dev's package index can lag behind a successful upload.
  for attempt in {1..30}; do
    if flutter pub get; then break; fi
    if (( attempt == 30 )); then exit 1; fi
    sleep 20
  done
fi
flutter analyze --no-pub
# Hosted paravirtual GPUs can deliver a visible window without Metal presentation timestamps.
observation="--dart-define=VESPER_MACOS_CAPTURE_WINDOW=${VESPER_MACOS_CAPTURE_WINDOW:-false}"
flutter build macos --release --no-pub "$observation"
app="build/macos/Build/Products/Release/vesper_preview_consumer.app"
embedded="$app/Contents/Frameworks/VesperDesktop.framework/VesperDesktop"
test -f "$app/Contents/Frameworks/libmpv.2.dylib"
codesign --verify --deep --strict "$app"
codesign -d --entitlements - --xml "$app" > "$work/entitlements.plist"
[[ $(/usr/libexec/PlistBuddy -c 'Print :com.apple.security.app-sandbox' "$work/entitlements.plist") == true ]]
# A new consumer must embed the binary from the resolved pub package.
plugin="$(python3 - <<'PY'
import json
from pathlib import Path
from urllib.parse import urljoin, urlparse, unquote

config = Path('.dart_tool/package_config.json').resolve()
package = next(p for p in json.loads(config.read_text())['packages'] if p['name'] == 'vesper_player_macos')
print(unquote(urlparse(urljoin(config.as_uri(), package['rootUri'])).path))
PY
)"
if [[ -n ${stage:-} ]]; then
  [[ "$plugin" -ef "$stage/vesper_player_macos" ]]
fi
archive="$plugin/macos/vesper_player_macos/VesperDesktop.xcframework.zip"
ditto -x -k "$archive" "$work/archive"
frameworks=("$work/archive/VesperDesktop.xcframework"/macos-*/VesperDesktop.framework)
[[ ${#frameworks[@]} == 1 ]]
framework="${frameworks[0]}"
binary="$framework/VesperDesktop"
[[ $(lipo -archs "$embedded") == arm64 ]]
if [[ -n ${stage:-} || $version != 0.14.0 ]]; then
  [[ $(lipo -archs "$binary") == arm64 ]]
fi
bundle_version="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$framework/Resources/Info.plist")"
[[ $bundle_version == "${version%%[-+]*}" ]]
for arch in $(lipo -archs "$embedded"); do
  expected="$(dwarfdump --uuid --arch "$arch" "$binary" | awk '{print $2}')"
  actual="$(dwarfdump --uuid --arch "$arch" "$embedded" | awk '{print $2}')"
  [[ -n $expected && $expected == "$actual" ]]
  echo "Embedded VesperDesktop ($arch) matches the package archive: $actual"
done
"$app/Contents/MacOS/vesper_preview_consumer"
flutter test --no-pub -d macos --reporter expanded "$observation" \
  --dart-define=VESPER_MACOS_WINDOW_OCR=true \
  --dart-define=VESPER_MACOS_TRACK_FIXTURE=asset:assets/tracks.mkv \
  --dart-define=VESPER_MACOS_DASH_FIXTURE=asset:assets/dash-video.mp4 \
  --dart-define=VESPER_MACOS_DASH_AUDIO_FIXTURE=asset:assets/dash-audio.m4a \
  integration_test/preview_test.dart
