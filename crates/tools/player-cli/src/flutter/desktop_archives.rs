use super::{
    DESKTOP_PACKAGE, FlutterError, FlutterStageCopyBudget, MAX_FLUTTER_PUBSPEC_BYTES,
    MAX_FLUTTER_STAGE_BYTES, read_bounded_bytes, read_bounded_utf8_file,
};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;
use zip::ZipArchive;

const TARGETS: [&str; 4] = ["linux-x64", "linux-arm64", "windows-x64", "windows-arm64"];

pub(super) fn stage(
    assets: &Path,
    package: &Path,
    version: &str,
    budget: &mut FlutterStageCopyBudget,
) -> Result<(), FlutterError> {
    let manifest = read_bounded_utf8_file(
        &assets.join("SHA256SUMS.txt"),
        MAX_FLUTTER_PUBSPEC_BYTES,
        "release checksums",
    )?;
    for generated in ["native/prebuilt", "notices"] {
        if package.join(generated).exists() {
            return Err(FlutterError::conformance(format!(
                "Expected a source-only {DESKTOP_PACKAGE} before staging release archives, found {generated}"
            )));
        }
    }
    for target in TARGETS {
        let name = format!("vesper-flutter-{target}.zip");
        let compressed = read_bounded_bytes(&assets.join(&name), MAX_FLUTTER_STAGE_BYTES, &name)?;
        let expected = format!("{}  {name}", hex::encode(Sha256::digest(&compressed)));
        let mut records = manifest
            .lines()
            .filter(|line| line.split_once("  ").is_some_and(|(_, file)| file == name));
        if records.next() != Some(expected.as_str()) || records.next().is_some() {
            return Err(FlutterError::conformance(format!(
                "Missing or conflicting SHA-256 for {name}"
            )));
        }
        let mut zip = ZipArchive::new(Cursor::new(compressed))
            .map_err(|e| FlutterError::conformance(format!("Invalid {name}: {e}")))?;
        let spec = read_entry(&mut zip, "pubspec.yaml", MAX_FLUTTER_PUBSPEC_BYTES)?;
        let spec =
            std::str::from_utf8(&spec).map_err(|e| FlutterError::conformance(e.to_string()))?;
        let field = |key| spec.lines().find_map(|line| line.strip_prefix(key));
        if field("version: ") != Some(version) || field("name: ") != Some(DESKTOP_PACKAGE) {
            return Err(FlutterError::conformance(format!(
                "Expected {DESKTOP_PACKAGE} {version} in {name}"
            )));
        }

        let files: &[&str] = if target.starts_with("linux-") {
            &["libvesper_desktop.so"]
        } else {
            &["vesper_desktop.dll", "vesper_desktop.dll.lib"]
        };
        for file in files {
            let relative = format!("native/prebuilt/{target}/{file}");
            copy_entry(&mut zip, &relative, &package.join(&relative), budget)?;
        }
        copy_entry(
            &mut zip,
            "notices/HTTP-LICENSES.txt",
            &package.join(format!("notices/{target}/HTTP-LICENSES.txt")),
            budget,
        )?;
        for notice in ["notices/NOTICE", "notices/THIRD_PARTY_NOTICES.md"] {
            let dest = package.join(notice);
            if dest.exists() {
                if read_entry(&mut zip, notice, MAX_FLUTTER_STAGE_BYTES)?
                    != read_bounded_bytes(&dest, MAX_FLUTTER_STAGE_BYTES, notice)?
                {
                    return Err(FlutterError::conformance(format!(
                        "Conflicting {notice} in {name}"
                    )));
                }
            } else {
                copy_entry(&mut zip, notice, &dest, budget)?;
            }
        }
    }
    Ok(())
}

fn read_entry(
    zip: &mut ZipArchive<Cursor<Vec<u8>>>,
    relative: &str,
    limit: u64,
) -> Result<Vec<u8>, FlutterError> {
    let entry = zip
        .by_name(&format!("{DESKTOP_PACKAGE}/{relative}"))
        .map_err(|e| {
            FlutterError::conformance(format!("Missing release archive entry {relative}: {e}"))
        })?;
    let size = entry.size();
    if !entry.is_file() || size == 0 || size > limit {
        return Err(FlutterError::conformance(format!(
            "Invalid release archive entry {relative} ({size} bytes)"
        )));
    }
    let mut contents = Vec::new();
    entry
        .take(size + 1)
        .read_to_end(&mut contents)
        .map_err(|e| FlutterError::conformance(format!("Reading {relative}: {e}")))?;
    if contents.len() as u64 != size {
        return Err(FlutterError::conformance(format!(
            "Size mismatch in {relative}"
        )));
    }
    Ok(contents)
}

fn copy_entry(
    zip: &mut ZipArchive<Cursor<Vec<u8>>>,
    relative: &str,
    dest: &Path,
    budget: &mut FlutterStageCopyBudget,
) -> Result<(), FlutterError> {
    let contents = read_entry(zip, relative, MAX_FLUTTER_STAGE_BYTES)?;
    budget.reserve(dest, contents.len() as u64)?;
    let parent = dest.parent().expect("package entry has a parent");
    fs::create_dir_all(parent)
        .and_then(|()| fs::write(dest, contents))
        .map_err(|e| FlutterError::storage(format!("Staging {}: {e}", dest.display())))
}
