"""Build a fresh Flutter host against the Linux or Windows source package."""

import argparse
import json
import os
import platform as host_platform
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile


def verify(work, platform, play, archive=None):
    root = Path(__file__).resolve().parents[2]
    flutter = shutil.which("flutter")
    if flutter is None:
        raise SystemExit("Flutter is required")
    host = work / "vesper_texture_consumer"
    subprocess.run([flutter, "create", "--no-pub", "--empty", f"--platforms={platform}",
                    str(host)], check=True)
    spec = host / "pubspec.yaml"
    text = spec.read_text(encoding="utf-8")
    texture = root / "lib/flutter/vesper_player_desktop"
    if archive:
        with ZipFile(archive) as adapter:
            adapter.extractall(work)
        texture = work / "vesper_player_desktop"
        if os.environ.get("VESPER_DESKTOP_LIBRARY"):
            raise SystemExit("An archive consumer must load the SDK included in the ZIP")
    dependencies = []
    overrides = []
    for package in ("vesper_player", "vesper_player_desktop", "vesper_player_android",
                    "vesper_player_ios", "vesper_player_platform_interface"):
        path = (texture if package == "vesper_player_desktop" else root / "lib/flutter" / package).as_posix()
        entry = f"  {package}:\n    path: {json.dumps(path)}\n"
        (dependencies if package in ("vesper_player", "vesper_player_desktop")
         else overrides).append(entry)
    text = text.replace("\ndependencies:\n", "\ndependencies:\n" + "".join(dependencies))
    text = text.replace("\nflutter:\n", "\nflutter:\n  assets:\n    - assets/\n")
    spec.write_text(text + "\ndependency_overrides:\n" + "".join(overrides), encoding="utf-8")
    (host / "assets").mkdir()
    media = root / "fixtures/media/device-720p-h264-aac.m4v"
    shutil.copyfile(media, host / "assets" / media.name)
    shutil.copyfile(root / "fixtures/plugins/flutter-desktop-consumer/main.dart", host / "lib/main.dart")
    subprocess.run([flutter, "pub", "get"], cwd=host, check=True)
    subprocess.run([flutter, "analyze", "--no-pub"], cwd=host, check=True)
    subprocess.run([flutter, "build", platform, "--no-pub", "--release",
                    f"--dart-define=VESPER_RELEASE_FIXTURE={media.name}"], cwd=host, check=True)
    if platform == "linux":
        binary, = host.glob("build/linux/*/release/bundle/vesper_texture_consumer")
        runtime = binary.parent / "lib/libvesper_desktop.so"
    else:
        binary, = host.glob("build/windows/*/runner/Release/vesper_texture_consumer.exe")
        runtime = binary.parent / "vesper_desktop.dll"
    if not runtime.is_file():
        raise SystemExit(f"Missing bundled runtime: {runtime}")
    if archive:
        machine = host_platform.machine().lower()
        arch = {"amd64": "x64", "x86_64": "x64", "aarch64": "arm64", "arm64": "arm64"}[machine]
        packaged = texture / "native/prebuilt" / f"{platform}-{arch}" / runtime.name
        if packaged.read_bytes() != runtime.read_bytes():
            raise SystemExit("The installed Flutter runtime differs from the release archive")
    print(f"Release host includes {runtime.name}", flush=True)
    if play:
        # A Windows GUI process can exit before Dart starts and has no console by default.
        receipt = work / "playback.txt"
        result = subprocess.run([str(binary)], cwd=binary.parent, timeout=65,
                                env={**os.environ, "VESPER_CONSUMER_RECEIPT": str(receipt)})
        observed = receipt.read_text(encoding="utf-8") if receipt.is_file() else ""
        print(observed, flush=True)
        if result.returncode or not observed.startswith("Release playback:"):
            raise SystemExit(f"Missing successful playback receipt (process exit {result.returncode})")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--play", action="store_true",
                        help="Open an ordinary window and verify libmpv playback and audio state.")
    parser.add_argument("--archive", type=Path, help="Verify a standalone prebuilt adapter ZIP.")
    args = parser.parse_args()
    platform = {"win32": "windows", "linux": "linux"}.get(sys.platform)
    if platform is None:
        parser.error("Run on Linux or Windows.")
    with TemporaryDirectory(prefix="vesper-texture-") as temporary:
        verify(Path(temporary), platform, args.play, args.archive)
