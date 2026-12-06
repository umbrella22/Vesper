"""Create a standalone Flutter adapter with a prebuilt Linux or Windows bridge."""

import argparse
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "lib/flutter/vesper_player_desktop"
TARGETS = {
    "linux-x64": "x86_64-unknown-linux-gnu",
    "linux-arm64": "aarch64-unknown-linux-gnu",
    "windows-x64": "x86_64-pc-windows-msvc",
    "windows-arm64": "aarch64-pc-windows-msvc",
}


def verify_machine(binary, platform, arch):
    """Check the compiled ELF/PE machine field before labelling the download."""
    with binary.open("rb") as stream:
        header = stream.read(64)
        if platform == "linux":
            if header[:6] != b"\x7fELF\x02\x01":
                raise ValueError(f"Expected a little-endian 64-bit ELF in {binary}")
            machine = struct.unpack_from("<H", header, 18)[0]
            expected = {"arm64": 183, "x64": 62}[arch]
        else:
            if header[:2] != b"MZ":
                raise ValueError(f"Expected a PE image in {binary}")
            stream.seek(struct.unpack_from("<I", header, 60)[0])
            if stream.read(4) != b"PE\0\0":
                raise ValueError(f"Invalid PE signature in {binary}")
            machine = struct.unpack("<H", stream.read(2))[0]
            expected = {"arm64": 0xAA64, "x64": 0x8664}[arch]
        if machine != expected:
            raise ValueError(f"{binary.name} machine {machine:#x}, expected {expected:#x}")


def package(target, cargo_target_dir, output):
    triple = TARGETS[target]
    platform, arch = target.split("-")
    name = "vesper_desktop.dll" if platform == "windows" else "libvesper_desktop.so"
    binary = cargo_target_dir / triple / "release" / name
    verify_machine(binary, platform, arch)
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output) as temporary:
        work = Path(temporary)
        adapter = work / PACKAGE.name
        # Use the source plugin's tracked files, including release-staged version metadata.
        files = subprocess.check_output(["git", "ls-files", "-z", "."], cwd=PACKAGE)
        for filename in files.decode().split("\0"):
            if filename:
                dest = adapter / filename
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(PACKAGE / filename, dest)
        native = adapter / "native/prebuilt" / target
        native.mkdir(parents=True)
        shutil.copyfile(binary, native / name)
        if platform == "windows":
            shutil.copyfile(binary.with_suffix(".dll.lib"), native / (name + ".lib"))
        notices = adapter / "notices"
        notices.mkdir()
        for doc in ("NOTICE", "THIRD_PARTY_NOTICES.md"):
            shutil.copyfile(ROOT / doc, notices / doc)
        subprocess.run([sys.executable, str(ROOT / "scripts/flutter/bridge-notices.py"),
                        triple, str(notices / "HTTP-LICENSES.txt")], cwd=ROOT, check=True)
        archive = work / f"vesper-flutter-{target}.zip"
        with ZipFile(archive, "w", ZIP_DEFLATED) as dest:
            for file in sorted(adapter.rglob("*")):
                if file.is_file():
                    dest.write(file, file.relative_to(work))
        archive.replace(output / archive.name)
        version = re.search(r"^version: (\S+)", (adapter / "pubspec.yaml").read_text(), re.M)[1]
        print(f"Packaged {archive.name} ({version}, {triple})")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=TARGETS)
    parser.add_argument("cargo_target_dir", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    package(args.target, args.cargo_target_dir, args.output)
