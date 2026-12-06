#!/bin/bash
# Stage the native Rust bridge consumed by the experimental Flutter Swift package.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
package="$root/lib/flutter/vesper_player_macos/macos/vesper_player_macos"
metadata="$(cargo metadata --format-version=1 --no-deps)"
target_dir="$(python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])' <<< "$metadata")"
bridge_version="$(python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "player-ffi-desktop"))' <<< "$metadata")"
mkdir -p "$target_dir"
stage="$(mktemp -d "$target_dir/flutter-macos-bridge.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
framework="$stage/VesperDesktop.framework"
version="$framework/Versions/A"
mkdir -p "$version"/{Headers,Modules,Resources}
target=aarch64-apple-darwin
case "${1:-}" in
    --host-only) target="$(rustc -vV | awk '/^host:/ {print $2}')" ;;
    "") ;;
    *) echo "Usage: $0 [--host-only]" >&2; exit 2 ;;
esac
cargo build --locked --release -p player-ffi-desktop --target "$target"
cp "$target_dir/$target/release/libvesper_desktop.dylib" "$version/VesperDesktop"
install_name_tool -id @rpath/VesperDesktop.framework/Versions/A/VesperDesktop "$version/VesperDesktop"
# Ship the upstream notices for the HTTP/TLS code linked into the bridge,
# including AWS-LC's combined notices for its cryptographic implementations.
python3 scripts/flutter/bridge-notices.py "$target" "$version/Resources/HTTP-LICENSES.txt"
cbindgen --quiet --crate player-ffi-desktop --config crates/ffi/player-ffi-desktop/cbindgen.toml --output "$version/Headers/VesperDesktop.h"
cat > "$version/Modules/module.modulemap" <<'MODULE'
framework module VesperDesktop {
    umbrella header "VesperDesktop.h"
    export *
}
MODULE
cat > "$version/Resources/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>VesperDesktop</string>
<key>CFBundleIdentifier</key><string>io.github.umbrella22.vesper.desktop.bridge</string>
<key>CFBundleName</key><string>VesperDesktop</string>
<key>CFBundlePackageType</key><string>FMWK</string>
<key>CFBundleShortVersionString</key><string>$bridge_version</string>
<key>CFBundleVersion</key><string>$bridge_version</string>
<key>CFBundleSupportedPlatforms</key><array><string>MacOSX</string></array>
</dict></plist>
PLIST
ln -s A "$framework/Versions/Current"
for entry in Headers Modules Resources VesperDesktop; do
    ln -s "Versions/Current/$entry" "$framework/$entry"
done
codesign --force --sign - "$framework"
xcodebuild -create-xcframework -framework "$framework" -output "$stage/VesperDesktop.xcframework"
# Keep the framework symlinks and signature together through pub packaging.
archive=VesperDesktop.xcframework.zip
if [[ $target == aarch64-apple-darwin ]]; then
    [[ $(lipo -archs "$version/VesperDesktop") == arm64 ]]
fi
codesign --verify --strict "$framework"
ditto -c -k --norsrc --keepParent "$stage/VesperDesktop.xcframework" "$stage/$archive"
mv -f "$stage/$archive" "$package/$archive"
