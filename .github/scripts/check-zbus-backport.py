"""Keep the vendored zbus 5 library covered by the current RustSec database."""

import json
from pathlib import Path
import subprocess
import tomllib


root = Path(__file__).resolve().parents[2]
vendor = root / "crates/vendor/zbus"
version = tomllib.loads((vendor / "Cargo.toml").read_text())["package"]["version"]
for workspace in (root, root / "examples/desktop-wgpui-host"):
    manifest = tomllib.loads((workspace / "Cargo.toml").read_text())
    patch = manifest["patch"]["crates-io"]["zbus"]["path"]
    lock = tomllib.loads((workspace / "Cargo.lock").read_text())
    packages = [pkg for pkg in lock["package"] if pkg["name"] == "zbus"]
    if (workspace / patch).resolve() != vendor or len(packages) != 1:
        raise SystemExit(f"Review the zbus patch in {workspace}")
    if packages[0]["version"] != version or "source" in packages[0] or version != "5.19.0":
        raise SystemExit(f"Unexpected zbus source or version in {workspace}")

# cargo-audit normally skips local paths. Check the original registry release
# separately so another advisory cannot pass unnoticed while the patch is in use.
upstream = f'''version = 4
[[package]]
name = "zbus"
version = "{version}"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "5db4be7c075cb421e4b7ee645541604239bd243ba7c357511f4ff3a74b555907"
'''
audit = subprocess.run(
    ["cargo", "audit", "--no-fetch", "--file", "-", "--json"],
    input=upstream, text=True, stdout=subprocess.PIPE,
)
report = json.loads(audit.stdout)
ids = [item["advisory"]["id"] for item in report["vulnerabilities"]["list"]]
if audit.returncode != 1 or ids != ["RUSTSEC-2026-0724"] or any(report["warnings"].values()):
    raise SystemExit(f"Review the vendored zbus backport against RustSec\n{audit.stdout}")
print("Both desktop lockfiles use the tested zbus backport. No additional advisories found.")
