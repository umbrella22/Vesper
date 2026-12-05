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
host="$(rustc -vV | awk '/^host:/ {print $2}')"
libraries=()
architectures=(aarch64-apple-darwin x86_64-apple-darwin)
case "${1:-}" in
    --host-only) architectures=("$host") ;;
    "") ;;
    *) echo "Usage: $0 [--host-only]" >&2; exit 2 ;;
esac
for arch in "${architectures[@]}"; do
    if [[ "$arch" == "$host" ]]; then
        cargo build --locked --release -p player-ffi-desktop
        libraries+=("$target_dir/release/libvesper_desktop.dylib")
    else
        cargo build --locked --release -p player-ffi-desktop --target "$arch"
        libraries+=("$target_dir/$arch/release/libvesper_desktop.dylib")
    fi
done
lipo -create "${libraries[@]}" -output "$version/VesperDesktop"
install_name_tool -id @rpath/VesperDesktop.framework/Versions/A/VesperDesktop "$version/VesperDesktop"
# Ship the upstream notices for the HTTP/TLS code linked into the bridge,
# including AWS-LC's combined notices for its cryptographic implementations.
cargo metadata --locked --format-version=1 --filter-platform "$host" > "$stage/resolved.json"
python3 - "$stage/resolved.json" "$version/Resources/HTTP-LICENSES.txt" <<'PY'
import json
import sys
from pathlib import Path

graph = json.loads(Path(sys.argv[1]).read_text())
packages = {p['id']: p for p in graph['packages']}
nodes = {n['id']: n for n in graph['resolve']['nodes']}
host = next(p for p in packages.values() if p['name'] == 'player-host-desktop')
pending = [d['pkg'] for d in nodes[host['id']]['deps'] if d['name'] == 'reqwest']
seen = set()
while pending:
    package = pending.pop()
    if package not in seen:
        seen.add(package)
        pending.extend(d['pkg'] for d in nodes[package]['deps'] if any(k['kind'] is None for k in d['dep_kinds']))
with Path(sys.argv[2]).open('w') as output:
    for package in sorted((packages[k] for k in seen), key=lambda p: (p['name'], p['version'])):
        print(f"{package['name']} {package['version']} ({package['license'] or 'see license file'})", file=output)
        root = Path(package['manifest_path']).parent
        files = {p for p in root.iterdir() if p.is_file() and p.name.upper().startswith(('LICENSE', 'LICENCE', 'COPYING', 'NOTICE'))}
        if package['license_file']:
            files.add(root / package['license_file'])
        for path in sorted(files):
            print(path.read_text(errors='replace'), file=output)
        print(file=output)
PY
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
if [[ ${#architectures[@]} == 2 ]]; then
    lipo "$version/VesperDesktop" -verify_arch arm64
    lipo "$version/VesperDesktop" -verify_arch x86_64
fi
codesign --verify --strict "$framework"
ditto -c -k --norsrc --keepParent "$stage/VesperDesktop.xcframework" "$stage/$archive"
mv -f "$stage/$archive" "$package/$archive"
