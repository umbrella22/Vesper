use std::env;
use std::ffi::OsStr;
#[cfg(target_os = "macos")]
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

#[cfg(target_os = "macos")]
use crate::ffmpeg;
use crate::{external_process, plugin_build};

#[cfg(all(target_os = "macos", test))]
use sha2::{Digest, Sha256};

const FFPROBE_OUTPUT_LIMIT: usize = 4 * 1024;
// Bound the retained Cargo build transcript and the desktop verification build.
const CARGO_BUILD_OUTPUT_LIMIT: usize = 16 * 1024 * 1024;
const CARGO_BUILD_TIMEOUT: Duration = Duration::from_secs(30 * 60);

#[cfg(target_os = "macos")]
const DESKTOP_SOURCE_ARCHIVE_LIMIT: u64 = 1024 * 1024 * 1024;
#[cfg(target_os = "macos")]
const DESKTOP_SOURCE_ENTRY_LIMIT: usize = 100_000;
#[cfg(target_os = "macos")]
const DESKTOP_SOURCE_EXPANDED_LIMIT: u64 = 8 * 1024 * 1024 * 1024;
#[cfg(target_os = "macos")]
const DESKTOP_SOURCE_PATH_BYTES_LIMIT: usize = 4096;
#[cfg(target_os = "macos")]
const DESKTOP_SOURCE_PATH_DEPTH_LIMIT: usize = 64;
#[cfg(target_os = "macos")]
const DESKTOP_SOURCE_POLICY: crate::source_archive::SourceArchivePolicy =
    crate::source_archive::SourceArchivePolicy {
        maximum_archive_bytes: DESKTOP_SOURCE_ARCHIVE_LIMIT,
        maximum_entries: DESKTOP_SOURCE_ENTRY_LIMIT,
        maximum_expanded_bytes: DESKTOP_SOURCE_EXPANDED_LIMIT,
        maximum_path_bytes: DESKTOP_SOURCE_PATH_BYTES_LIMIT,
        maximum_path_depth: DESKTOP_SOURCE_PATH_DEPTH_LIMIT,
    };
#[cfg(target_os = "macos")]
const DESKTOP_REQUIRED_COMPONENTS: [&str; 6] = [
    "avcodec",
    "avfilter",
    "avformat",
    "avutil",
    "swresample",
    "swscale",
];
#[cfg(target_os = "macos")]
const DESKTOP_SOURCE_RECEIPT: &str = "vesper-ffmpeg-source.json";
#[cfg(target_os = "macos")]
const DESKTOP_SOURCE_RECEIPT_LIMIT: u64 = 64 * 1024;

#[cfg(target_os = "macos")]
#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct DesktopFfmpegSourceReceipt {
    schema_version: u32,
    version: String,
    source_url: String,
    source_sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopErrorKind {
    Storage,
    Compatibility,
    Conformance,
    Worker,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopError {
    kind: DesktopErrorKind,
    message: String,
}

impl DesktopError {
    fn storage(message: impl Into<String>) -> Self {
        Self {
            kind: DesktopErrorKind::Storage,
            message: message.into(),
        }
    }

    fn compatibility(message: impl Into<String>) -> Self {
        Self {
            kind: DesktopErrorKind::Compatibility,
            message: message.into(),
        }
    }

    fn conformance(message: impl Into<String>) -> Self {
        Self {
            kind: DesktopErrorKind::Conformance,
            message: message.into(),
        }
    }

    fn worker(message: impl Into<String>) -> Self {
        Self {
            kind: DesktopErrorKind::Worker,
            message: message.into(),
        }
    }

    pub const fn kind(&self) -> DesktopErrorKind {
        self.kind
    }
}

impl std::fmt::Display for DesktopError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for DesktopError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BuildProfile {
    Debug,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RemuxMode {
    Loader,
    Download,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum D3d11Mode {
    Loader,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VideoToolboxMode {
    Loader,
    Playback,
    All,
}

#[derive(Debug)]
struct VideoToolboxAssets {
    decoder_plugin: PathBuf,
    smoke_source: PathBuf,
}

pub fn ensure_ffmpeg(root: &Path) -> Result<(), DesktopError> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = root;
        Err(DesktopError::compatibility(
            "The repository-local desktop FFmpeg fallback is only supported on macOS.",
        ))
    }

    #[cfg(target_os = "macos")]
    {
        ensure_ffmpeg_macos(root)
    }
}

#[cfg(target_os = "macos")]
fn ensure_ffmpeg_macos(root: &Path) -> Result<(), DesktopError> {
    let install_directory = desktop_ffmpeg_install_directory(root);
    let source = ffmpeg::resolve_desktop_source(root).map_err(map_ffmpeg_error)?;
    let archive = desktop_source_archive(root, &source)?;
    let receipt = DesktopFfmpegSourceReceipt {
        schema_version: 1,
        version: source.version.clone(),
        source_url: source.source_url.clone(),
        source_sha256: crate::source_archive::sha256_file(
            &archive,
            DESKTOP_SOURCE_ARCHIVE_LIMIT,
            "desktop FFmpeg source archive",
        )
        .map_err(map_source_archive_error)?,
    };
    if desktop_install_matches_source(&install_directory, &receipt)? {
        warn_if_desktop_install_is_hidden(&install_directory);
        println!("{}", install_directory.display());
        return Ok(());
    }

    let extraction = tempfile::Builder::new()
        .prefix("vesper-desktop-ffmpeg-source-")
        .tempdir()
        .map_err(|error| {
            DesktopError::storage(format!("failed to create FFmpeg source staging: {error}"))
        })?;
    let source_directory = extract_desktop_source(&archive, extraction.path(), &source.version)?;
    let sdk_path = capture_tool_text(
        env::var_os("XCRUN").unwrap_or_else(|| OsString::from("xcrun")),
        &["--sdk", "macosx", "--show-sdk-path"],
        "macOS SDK lookup",
    )?;
    let clang_path = capture_tool_text(
        env::var_os("XCRUN").unwrap_or_else(|| OsString::from("xcrun")),
        &["--sdk", "macosx", "-f", "clang"],
        "Apple clang lookup",
    )?;
    let install_parent = install_directory.parent().ok_or_else(|| {
        DesktopError::storage(format!(
            "desktop FFmpeg install has no parent: {}",
            install_directory.display()
        ))
    })?;
    fs::create_dir_all(install_parent).map_err(|error| {
        DesktopError::storage(format!(
            "failed to create desktop FFmpeg install parent '{}': {error}",
            install_parent.display()
        ))
    })?;
    let install_stage = tempfile::Builder::new()
        .prefix(".vesper-desktop-ffmpeg-install-")
        .tempdir_in(install_parent)
        .map_err(|error| {
            DesktopError::storage(format!("failed to create FFmpeg install staging: {error}"))
        })?;
    let flags = format!("-isysroot {sdk_path} -mmacosx-version-min=11.0");
    let configure = source_directory.join("configure");
    require_regular_file(&configure, "FFmpeg configure script")?;
    let mut configure_command = Command::new(&configure);
    configure_command
        .current_dir(&source_directory)
        .arg(format!("--prefix={}", install_directory.display()))
        .arg(format!("--cc={clang_path}"))
        .arg(format!("--host-cc={clang_path}"))
        .arg(format!("--extra-cflags={flags} -w"))
        .arg(format!("--extra-ldflags={flags}"))
        .arg(format!("--host-cflags={flags} -w"))
        .arg(format!("--host-ldflags={flags}"))
        .args([
            "--disable-autodetect",
            "--disable-programs",
            "--disable-doc",
            "--disable-debug",
            "--enable-static",
            "--disable-shared",
            "--enable-pic",
        ])
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    run_desktop_build(&mut configure_command, "desktop FFmpeg configure")?;

    let make = env::var_os("MAKE").unwrap_or_else(|| OsString::from("make"));
    let jobs = std::thread::available_parallelism()
        .map(|value| value.get())
        .unwrap_or(4);
    let mut build = Command::new(&make);
    build
        .current_dir(&source_directory)
        .arg(format!("-j{jobs}"))
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    run_desktop_build(&mut build, "desktop FFmpeg build")?;

    let mut install = Command::new(&make);
    install
        .current_dir(&source_directory)
        .arg("install")
        .env("DESTDIR", install_stage.path())
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    run_desktop_build(&mut install, "desktop FFmpeg install")?;
    let staged_relative = install_directory.strip_prefix("/").map_err(|_| {
        DesktopError::storage(format!(
            "desktop FFmpeg install path is not absolute: {}",
            install_directory.display()
        ))
    })?;
    let staged_install = install_stage.path().join(staged_relative);
    require_complete_desktop_install(&staged_install)?;
    let receipt_bytes = serde_json::to_vec(&receipt).map_err(|error| {
        DesktopError::worker(format!(
            "failed to encode desktop FFmpeg source receipt: {error}"
        ))
    })?;
    fs::write(staged_install.join(DESKTOP_SOURCE_RECEIPT), receipt_bytes).map_err(|error| {
        DesktopError::storage(format!(
            "failed to write desktop FFmpeg source receipt: {error}"
        ))
    })?;
    publish_desktop_install_deferred(&staged_install, &install_directory)?;
    warn_if_desktop_install_is_hidden(&install_directory);
    println!("{}", install_directory.display());
    Ok(())
}

#[cfg(target_os = "macos")]
fn desktop_ffmpeg_install_directory(root: &Path) -> PathBuf {
    env::var_os("VESPER_DESKTOP_FFMPEG_DIR")
        .map(PathBuf::from)
        .map(|path| {
            if path.is_absolute() {
                path
            } else {
                root.join(path)
            }
        })
        .unwrap_or_else(|| root.join("third_party/ffmpeg/desktop"))
}

#[cfg(target_os = "macos")]
fn desktop_source_archive(
    root: &Path,
    source: &crate::ffmpeg_source::FfmpegBuildSource,
) -> Result<PathBuf, DesktopError> {
    let expected_sha256 = desktop_source_sha256(source)?;
    let configured = env::var_os("VESPER_DESKTOP_FFMPEG_SOURCE_ARCHIVE").map(PathBuf::from);
    let archive = configured.unwrap_or_else(|| {
        let cache = env::var_os("VESPER_THIRD_PARTY_SOURCE_CACHE_DIR")
            .map(PathBuf::from)
            .map(|path| {
                if path.is_absolute() {
                    path
                } else {
                    root.join(path)
                }
            })
            .unwrap_or_else(|| root.join("third_party/_cache"));
        cache.join(&source.archive_name)
    });
    let archive = if archive.is_absolute() {
        archive
    } else {
        root.join(archive)
    };
    crate::source_archive::ensure_cached_archive(
        &archive,
        std::slice::from_ref(&source.source_url),
        expected_sha256.as_deref(),
        DESKTOP_SOURCE_POLICY,
        "desktop FFmpeg source archive",
    )
    .map_err(map_source_archive_error)
}

#[cfg(target_os = "macos")]
fn desktop_source_sha256(
    source: &crate::ffmpeg_source::FfmpegBuildSource,
) -> Result<Option<String>, DesktopError> {
    let configured = env::var("VESPER_DESKTOP_FFMPEG_SOURCE_SHA256")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(|| {
            env::var("VESPER_FFMPEG_SOURCE_SHA256")
                .ok()
                .filter(|value| !value.is_empty())
        });
    let expected = configured.or_else(|| source.expected_sha256.clone());
    expected
        .map(|value| {
            let normalized = value.to_ascii_lowercase();
            if normalized.len() == 64 && normalized.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                Ok(normalized)
            } else {
                Err(DesktopError::conformance(
                    "desktop FFmpeg source SHA-256 must contain exactly 64 hexadecimal characters",
                ))
            }
        })
        .transpose()
}

#[cfg(all(target_os = "macos", test))]
fn verify_desktop_source_sha256(
    archive: &Path,
    expected: Option<&str>,
) -> Result<(), DesktopError> {
    let Some(expected) = expected else {
        return Ok(());
    };
    let actual = crate::source_archive::sha256_file(
        archive,
        DESKTOP_SOURCE_ARCHIVE_LIMIT,
        "desktop FFmpeg source archive",
    )
    .map_err(map_source_archive_error)?;
    (actual == expected).then_some(()).ok_or_else(|| {
        DesktopError::conformance(format!(
            "desktop FFmpeg source archive checksum mismatch for '{}': expected {expected}, actual {actual}",
            archive.display()
        ))
    })
}

#[cfg(target_os = "macos")]
fn extract_desktop_source(
    archive: &Path,
    destination: &Path,
    version: &str,
) -> Result<PathBuf, DesktopError> {
    let source = crate::source_archive::extract_single_root(
        archive,
        destination,
        &format!("ffmpeg-{version}"),
        crate::source_archive::SourceArchiveFormat::TarXz,
        DESKTOP_SOURCE_POLICY,
        "FFmpeg source archive",
    )
    .map_err(map_source_archive_error)?;
    require_regular_file(&source.join("configure"), "FFmpeg configure script")?;
    Ok(source)
}

#[cfg(target_os = "macos")]
fn map_source_archive_error(error: crate::source_archive::SourceArchiveError) -> DesktopError {
    match error.kind() {
        crate::source_archive::SourceArchiveErrorKind::Storage => {
            DesktopError::storage(error.to_string())
        }
        crate::source_archive::SourceArchiveErrorKind::Conformance => {
            DesktopError::conformance(error.to_string())
        }
        crate::source_archive::SourceArchiveErrorKind::Worker => {
            DesktopError::worker(error.to_string())
        }
    }
}

#[cfg(target_os = "macos")]
fn desktop_install_complete(root: &Path) -> Result<bool, DesktopError> {
    for component in DESKTOP_REQUIRED_COMPONENTS {
        for relative in [
            format!("lib/pkgconfig/lib{component}.pc"),
            format!("lib/lib{component}.a"),
        ] {
            if !regular_nonempty_file(&root.join(relative))? {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

#[cfg(target_os = "macos")]
fn desktop_install_matches_source(
    root: &Path,
    expected: &DesktopFfmpegSourceReceipt,
) -> Result<bool, DesktopError> {
    if !desktop_install_complete(root)? {
        return Ok(false);
    }
    let receipt_path = root.join(DESKTOP_SOURCE_RECEIPT);
    if !regular_nonempty_bounded_file(&receipt_path, DESKTOP_SOURCE_RECEIPT_LIMIT)? {
        return Ok(false);
    }
    let file = match fs::File::open(&receipt_path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(DesktopError::storage(format!(
                "failed to open desktop FFmpeg source receipt: {error}"
            )));
        }
    };
    let mut bytes = Vec::new();
    file.take(DESKTOP_SOURCE_RECEIPT_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| {
            DesktopError::storage(format!(
                "failed to read desktop FFmpeg source receipt: {error}"
            ))
        })?;
    if bytes.len() as u64 > DESKTOP_SOURCE_RECEIPT_LIMIT {
        return Ok(false);
    }
    Ok(serde_json::from_slice::<DesktopFfmpegSourceReceipt>(&bytes)
        .is_ok_and(|actual| actual == *expected))
}

#[cfg(target_os = "macos")]
fn require_complete_desktop_install(root: &Path) -> Result<(), DesktopError> {
    if desktop_install_complete(root)? {
        Ok(())
    } else {
        Err(DesktopError::conformance(format!(
            "staged desktop FFmpeg install is incomplete: {}",
            root.display()
        )))
    }
}

#[cfg(target_os = "macos")]
fn warn_if_desktop_install_is_hidden(install: &Path) {
    let pkg_config = install.join("lib/pkgconfig");
    let custom_install = env::var_os("VESPER_DESKTOP_FFMPEG_DIR").is_some();
    let configured_path = env::var_os("PKG_CONFIG_PATH");
    let visible = configured_path
        .as_ref()
        .is_some_and(|value| env::split_paths(value).any(|entry| entry == pkg_config));
    if custom_install && !visible {
        eprintln!(
            "warning: add '{}' to PKG_CONFIG_PATH before Cargo builds that use this custom desktop FFmpeg install",
            pkg_config.display()
        );
    }
}

#[cfg(target_os = "macos")]
fn capture_tool_text(
    executable: OsString,
    arguments: &[&str],
    label: &str,
) -> Result<String, DesktopError> {
    let mut command = Command::new(executable);
    command.args(arguments);
    let captured = external_process::run_interruptible_capture_with_timeout(
        &mut command,
        label,
        64 * 1024,
        64 * 1024,
        Duration::from_secs(30),
    )
    .map_err(map_external_process_error)?;
    if !captured.status.success() {
        return Err(DesktopError::compatibility(format!(
            "{label} exited unsuccessfully ({})",
            captured.status
        )));
    }
    let value = String::from_utf8(captured.stdout)
        .map_err(|_| DesktopError::compatibility(format!("{label} returned non-UTF-8 output")))?;
    let value = value.trim();
    if value.is_empty() || value.contains('\n') {
        return Err(DesktopError::compatibility(format!(
            "{label} returned an invalid path"
        )));
    }
    Ok(value.to_owned())
}

#[cfg(target_os = "macos")]
fn run_desktop_build(command: &mut Command, label: &str) -> Result<(), DesktopError> {
    let status =
        external_process::run_interruptible(command, label).map_err(map_external_process_error)?;
    if status.success() {
        Ok(())
    } else {
        Err(DesktopError::conformance(format!(
            "{label} exited unsuccessfully ({status})"
        )))
    }
}

#[cfg(target_os = "macos")]
fn publish_desktop_install(source: &Path, target: &Path) -> Result<(), DesktopError> {
    publish_desktop_install_with_hook(source, target, None)
}

#[cfg(target_os = "macos")]
fn publish_desktop_install_with_hook(
    source: &Path,
    target: &Path,
    mut before_publish: Option<crate::PathIoHook<'_>>,
) -> Result<(), DesktopError> {
    let previous = match fs::symlink_metadata(target) {
        Ok(metadata) if metadata.file_type().is_dir() => true,
        Ok(_) => {
            return Err(DesktopError::compatibility(format!(
                "desktop FFmpeg install target must be a directory: {}",
                target.display()
            )));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => {
            return Err(DesktopError::storage(format!(
                "failed to inspect desktop FFmpeg install '{}': {error}",
                target.display()
            )));
        }
    };
    let backup = if previous {
        let parent = target
            .parent()
            .ok_or_else(|| DesktopError::storage("desktop FFmpeg install target has no parent"))?;
        let reserved = tempfile::Builder::new()
            .prefix(".vesper-desktop-ffmpeg-backup-")
            .tempdir_in(parent)
            .map_err(|error| {
                DesktopError::storage(format!("failed to reserve FFmpeg backup: {error}"))
            })?
            .keep();
        fs::remove_dir(&reserved).map_err(|error| {
            DesktopError::storage(format!("failed to prepare FFmpeg backup: {error}"))
        })?;
        fs::rename(target, &reserved).map_err(|error| {
            DesktopError::storage(format!(
                "failed to preserve previous FFmpeg install: {error}"
            ))
        })?;
        Some(reserved)
    } else {
        None
    };
    if let Some(hook) = before_publish.as_mut() {
        hook(target).map_err(|error| {
            DesktopError::storage(format!(
                "failed to finish preparing desktop FFmpeg publication: {error}"
            ))
        })?;
    }
    if let Err(error) = fs::rename(source, target) {
        if let Some(backup) = backup.as_ref()
            && let Err(rollback_error) = fs::rename(backup, target)
        {
            return Err(DesktopError::storage(format!(
                "failed to publish desktop FFmpeg install: {error}; failed to restore the previous install: {rollback_error}; recovery data was preserved at '{}'",
                backup.display()
            )));
        }
        return Err(DesktopError::storage(format!(
            "failed to publish desktop FFmpeg install: {error}"
        )));
    }
    if let Some(backup) = backup {
        fs::remove_dir_all(&backup).map_err(|error| {
            DesktopError::storage(format!(
                "desktop FFmpeg was published, but the previous install could not be removed from '{}': {error}",
                backup.display()
            ))
        })?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn publish_desktop_install_deferred(source: &Path, target: &Path) -> Result<(), DesktopError> {
    let cancellation = external_process::InterruptDeferral::start("desktop FFmpeg publication")
        .map_err(map_external_process_error)?;
    let result = publish_desktop_install(source, target);
    let cancelled = cancellation.finish();
    match (result, cancelled) {
        (Ok(()), false) => Ok(()),
        (Ok(()), true) => Err(DesktopError::worker(
            "desktop FFmpeg publication completed after cancellation",
        )),
        (Err(error), false) => Err(error),
        (Err(error), true) => Err(DesktopError::worker(format!(
            "desktop FFmpeg publication was cancelled; {error}"
        ))),
    }
}

#[cfg(target_os = "macos")]
fn regular_nonempty_file(path: &Path) -> Result<bool, DesktopError> {
    regular_nonempty_bounded_file(path, u64::MAX)
}

#[cfg(target_os = "macos")]
fn regular_nonempty_bounded_file(path: &Path, maximum: u64) -> Result<bool, DesktopError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            Ok(metadata.file_type().is_file() && metadata.len() > 0 && metadata.len() <= maximum)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(DesktopError::storage(format!(
            "failed to inspect '{}': {error}",
            path.display()
        ))),
    }
}

#[cfg(target_os = "macos")]
fn require_regular_file(path: &Path, label: &str) -> Result<(), DesktopError> {
    if regular_nonempty_file(path)? {
        Ok(())
    } else {
        Err(DesktopError::conformance(format!(
            "{label} must be a non-empty regular file: {}",
            path.display()
        )))
    }
}

#[cfg(target_os = "macos")]
fn map_ffmpeg_error(error: ffmpeg::FfmpegError) -> DesktopError {
    match error.kind() {
        ffmpeg::FfmpegErrorKind::Storage => DesktopError::storage(error.to_string()),
        ffmpeg::FfmpegErrorKind::Compatibility => DesktopError::compatibility(error.to_string()),
        ffmpeg::FfmpegErrorKind::Conformance => DesktopError::conformance(error.to_string()),
        ffmpeg::FfmpegErrorKind::Worker => DesktopError::worker(error.to_string()),
    }
}

fn map_external_process_error(error: external_process::ExternalProcessError) -> DesktopError {
    match error.kind() {
        external_process::ExternalProcessErrorKind::Compatibility => {
            DesktopError::compatibility(error.to_string())
        }
        external_process::ExternalProcessErrorKind::Worker
        | external_process::ExternalProcessErrorKind::Cancelled => {
            DesktopError::worker(error.to_string())
        }
    }
}

pub fn verify_remux(
    root: &Path,
    tokens: &[String],
    output: &mut dyn io::Write,
) -> Result<(), DesktopError> {
    let (profile, mode) = parse_remux_tokens(tokens)?;
    let plugin_path = resolve_or_build_plugin(
        root,
        profile,
        "player-remux-ffmpeg",
        "vesper_remux_ffmpeg",
        "VESPER_PLAYER_REMUX_FFMPEG_PLUGIN_PATH",
    )?;
    writeln!(
        output,
        "Using player-remux-ffmpeg plugin: {}",
        normalize_runtime_path(&plugin_path).display()
    )
    .map_err(output_error)?;

    let plugin_path = normalize_runtime_path(&plugin_path);
    match mode {
        RemuxMode::Loader => run_loader_test(root, &plugin_path),
        RemuxMode::Download => run_download_test(root, &plugin_path),
        RemuxMode::All => {
            run_loader_test(root, &plugin_path)?;
            run_download_test(root, &plugin_path)
        }
    }
}

pub fn verify_decoder_d3d11(
    root: &Path,
    tokens: &[String],
    output: &mut dyn io::Write,
) -> Result<(), DesktopError> {
    if env::consts::OS != "windows" {
        return Err(DesktopError::compatibility(
            "D3D11 decoder verification only runs on Windows.",
        ));
    }
    let (profile, mode) = parse_d3d11_tokens(tokens)?;
    let plugin_path = resolve_or_build_plugin(
        root,
        profile,
        "player-decoder-d3d11",
        "vesper_decoder_d3d11",
        "VESPER_DECODER_D3D11_PLUGIN_PATH",
    )?;
    writeln!(
        output,
        "Using D3D11 decoder plugin: {}",
        plugin_path.display()
    )
    .map_err(output_error)?;

    if mode == D3d11Mode::All {
        let mut command = cargo_command(root);
        command
            .args(["test", "-p", "player-decoder-d3d11"])
            .env("VESPER_DECODER_D3D11_PLUGIN_PATH", &plugin_path);
        run_command(&mut command, "D3D11 decoder crate tests")?;
    }
    let mut command = cargo_command(root);
    command
        .args([
            "test",
            "-p",
            "vesper-player-plugin-loader",
            "tests::native_dynamic_tests::native_dynamic_loader_opens_d3d11_decoder",
            "--",
            "--ignored",
            "--exact",
        ])
        .env("VESPER_DECODER_D3D11_PLUGIN_PATH", plugin_path);
    run_command(&mut command, "D3D11 decoder loader verification")
}

pub fn verify_decoder_videotoolbox(
    root: &Path,
    tokens: &[String],
    output: &mut dyn io::Write,
) -> Result<(), DesktopError> {
    if env::consts::OS != "macos" {
        return Err(DesktopError::compatibility(
            "VideoToolbox decoder verification only runs on macOS.",
        ));
    }

    let (profile, mode) = parse_videotoolbox_tokens(tokens)?;
    let target_dir = target_directory(root);
    let decoder_plugin = resolve_or_build_plugin(
        root,
        profile,
        "player-decoder-videotoolbox",
        "vesper_decoder_videotoolbox",
        "VESPER_DECODER_VIDEOTOOLBOX_PLUGIN_PATH",
    )?;
    writeln!(
        output,
        "Using VideoToolbox decoder plugin: {}",
        decoder_plugin.display()
    )
    .map_err(output_error)?;

    let smoke_source = resolve_videotoolbox_smoke_source(root, &target_dir)?;
    require_videotoolbox_b_frames(root, &smoke_source)?;
    writeln!(
        output,
        "Using VideoToolbox smoke source: {}",
        smoke_source.display()
    )
    .map_err(output_error)?;

    output.flush().map_err(output_error)?;

    let assets = VideoToolboxAssets {
        decoder_plugin,
        smoke_source,
    };
    match mode {
        VideoToolboxMode::Loader => run_videotoolbox_loader_tests(root, &assets),
        VideoToolboxMode::Playback => run_videotoolbox_playback_tests(root, &assets),
        VideoToolboxMode::All => {
            run_videotoolbox_loader_tests(root, &assets)?;
            run_videotoolbox_playback_tests(root, &assets)
        }
    }
}

fn parse_remux_tokens(tokens: &[String]) -> Result<(BuildProfile, RemuxMode), DesktopError> {
    let mut profile = BuildProfile::Debug;
    let mut mode = RemuxMode::All;
    for token in tokens {
        match token.as_str() {
            "debug" => profile = BuildProfile::Debug,
            "release" => profile = BuildProfile::Release,
            "loader" => mode = RemuxMode::Loader,
            "download" | "example" => mode = RemuxMode::Download,
            "all" => mode = RemuxMode::All,
            _ => {
                return Err(DesktopError::storage(format!(
                    "invalid desktop remux argument '{token}'. Usage: verify-remux [debug|release] [loader|download|example|all]"
                )));
            }
        }
    }
    Ok((profile, mode))
}

fn parse_d3d11_tokens(tokens: &[String]) -> Result<(BuildProfile, D3d11Mode), DesktopError> {
    let mut profile = BuildProfile::Debug;
    let mut mode = D3d11Mode::Loader;
    for token in tokens {
        match token.as_str() {
            "debug" => profile = BuildProfile::Debug,
            "release" => profile = BuildProfile::Release,
            "loader" => mode = D3d11Mode::Loader,
            "all" => mode = D3d11Mode::All,
            _ => {
                return Err(DesktopError::storage(format!(
                    "invalid D3D11 verification argument '{token}'. Usage: verify-decoder-d3d11 [debug|release] [loader|all]"
                )));
            }
        }
    }
    Ok((profile, mode))
}

fn parse_videotoolbox_tokens(
    tokens: &[String],
) -> Result<(BuildProfile, VideoToolboxMode), DesktopError> {
    let mut profile = BuildProfile::Debug;
    let mut mode = VideoToolboxMode::Loader;
    for token in tokens {
        match token.as_str() {
            "debug" => profile = BuildProfile::Debug,
            "release" => profile = BuildProfile::Release,
            "loader" => mode = VideoToolboxMode::Loader,
            "playback" => mode = VideoToolboxMode::Playback,
            "all" => mode = VideoToolboxMode::All,
            _ => {
                return Err(DesktopError::storage(format!(
                    "invalid VideoToolbox verification argument '{token}'. Usage: verify-decoder-videotoolbox [debug|release] [loader|playback|all]"
                )));
            }
        }
    }
    Ok((profile, mode))
}

fn run_loader_test(root: &Path, plugin_path: &Path) -> Result<(), DesktopError> {
    let mut command = cargo_command(root);
    command
        .args([
            "test",
            "-p",
            "vesper-player-plugin-loader",
            "tests::native_dynamic_tests::native_dynamic_loader_opens_ffmpeg_post_download_processor",
            "--",
            "--ignored",
            "--exact",
        ])
        .env("VESPER_PLAYER_REMUX_FFMPEG_PLUGIN_PATH", plugin_path);
    run_command(&mut command, "FFmpeg remux loader verification")
}

fn run_download_test(root: &Path, plugin_path: &Path) -> Result<(), DesktopError> {
    require_tool("ffmpeg")?;
    require_tool("ffprobe")?;
    let fixture = root.join("fixtures/media/tiny-h264-aac.m4v");
    if !fixture.is_file() {
        if is_ci_environment() {
            eprintln!(
                "Desktop remux fixture is missing in CI, skipping example remux verification: {}",
                fixture.display()
            );
            return Ok(());
        }
        return Err(DesktopError::storage(format!(
            "Desktop remux fixture is missing: {}",
            fixture.display()
        )));
    }
    let mut command = cargo_command(root);
    command
        .args([
            "test",
            "-p",
            "player-desktop-download",
            "tests::desktop_export_remuxes_downloaded_hls_fixture_to_mp4_via_dynamic_plugin",
            "--",
            "--ignored",
            "--exact",
        ])
        .env("VESPER_PLAYER_REMUX_FFMPEG_PLUGIN_PATH", plugin_path);
    run_command(&mut command, "FFmpeg remux download verification")
}

fn resolve_or_build_plugin(
    root: &Path,
    profile: BuildProfile,
    package: &str,
    library_stem: &str,
    environment_name: &str,
) -> Result<PathBuf, DesktopError> {
    let override_path = env::var_os(environment_name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    if let Some(path) = override_path {
        if !path.is_file() {
            return Err(DesktopError::storage(format!(
                "{environment_name} points to a missing file: {}",
                path.display()
            )));
        }
        return Ok(normalize_runtime_path(&path));
    }

    let mut command = cargo_command(root);
    command
        .args([
            "build",
            "-p",
            package,
            "--message-format=json-render-diagnostics",
        ])
        .stdin(Stdio::null());
    if profile == BuildProfile::Release {
        command.arg("--release");
    }
    let label = format!("Cargo {package} build");
    let result = external_process::run_interruptible_capture_with_timeout(
        &mut command,
        &label,
        CARGO_BUILD_OUTPUT_LIMIT,
        CARGO_BUILD_OUTPUT_LIMIT,
        CARGO_BUILD_TIMEOUT,
    )
    .map_err(map_external_process_error)?;
    io::stderr()
        .write_all(&result.stderr)
        .map_err(output_error)?;
    let artifact = plugin_build::resolve_cdylib_artifact(
        &result.stdout,
        library_stem,
        &shared_library_name(library_stem)?,
    );
    if !result.status.success() {
        return Err(DesktopError::conformance(format!(
            "{label} exited unsuccessfully ({})",
            result.status
        )));
    }
    let artifact = artifact.map_err(DesktopError::conformance)?;
    if !artifact.is_file() {
        return Err(DesktopError::storage(format!(
            "Cargo reported a missing {package} artifact: {}",
            artifact.display()
        )));
    }
    Ok(normalize_runtime_path(&artifact))
}

fn resolve_videotoolbox_smoke_source(
    root: &Path,
    target_dir: &Path,
) -> Result<PathBuf, DesktopError> {
    if let Some(path) = env::var_os("VESPER_DECODER_VIDEOTOOLBOX_SOURCE")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
    {
        if !path.is_file() {
            return Err(DesktopError::storage(format!(
                "VESPER_DECODER_VIDEOTOOLBOX_SOURCE points to a missing file: {}",
                path.display()
            )));
        }
        return Ok(path);
    }

    let generated = target_dir.join("videotoolbox-smoke-h264-bframes.mp4");
    if generated.is_file() {
        return Ok(generated);
    }
    require_tool("ffmpeg").map_err(|_| {
        DesktopError::storage(
            "ffmpeg is required to generate the VideoToolbox smoke source; install ffmpeg or set VESPER_DECODER_VIDEOTOOLBOX_SOURCE.",
        )
    })?;
    fs::create_dir_all(target_dir).map_err(|error| {
        DesktopError::storage(format!(
            "failed to create VideoToolbox smoke source directory {}: {error}",
            target_dir.display()
        ))
    })?;
    let mut command = Command::new("ffmpeg");
    command.current_dir(root).args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=320x180:rate=24:duration=2",
        "-c:v",
        "libx264",
        "-profile:v",
        "main",
        "-level:v",
        "3.1",
        "-bf",
        "3",
        "-g",
        "48",
        "-x264-params",
        "b-adapt=0:keyint=48:min-keyint=48:scenecut=0",
        "-pix_fmt",
        "yuv420p",
        "-movflags",
        "+faststart",
    ]);
    command.arg(&generated);
    run_command(&mut command, "VideoToolbox smoke source generation")?;
    Ok(generated)
}

fn require_videotoolbox_b_frames(root: &Path, source: &Path) -> Result<(), DesktopError> {
    require_tool("ffprobe").map_err(|_| {
        DesktopError::storage(
            "ffprobe is required to validate the VideoToolbox B-frame smoke source.",
        )
    })?;
    let mut command = Command::new("ffprobe");
    command.current_dir(root).args([
        "-v",
        "error",
        "-select_streams",
        "v:0",
        "-show_entries",
        "stream=has_b_frames",
        "-of",
        "default=nw=1:nk=1",
    ]);
    command.arg(source);
    let bytes = run_bounded_stdout(
        &mut command,
        "VideoToolbox smoke source ffprobe",
        FFPROBE_OUTPUT_LIMIT,
    )?;
    let value = std::str::from_utf8(&bytes)
        .ok()
        .map(str::trim)
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| {
            DesktopError::conformance(format!(
                "Could not read has_b_frames from VideoToolbox smoke source: {}",
                source.display()
            ))
        })?;
    if value == 0 {
        return Err(DesktopError::conformance(format!(
            "VideoToolbox smoke source must contain B-frames: {}",
            source.display()
        )));
    }
    Ok(())
}

fn run_bounded_stdout(
    command: &mut Command,
    label: &str,
    limit: usize,
) -> Result<Vec<u8>, DesktopError> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    let mut child = command.spawn().map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            DesktopError::storage(format!(
                "Required command is unavailable for {label}: {error}"
            ))
        } else {
            DesktopError::worker(format!("failed to run {label}: {error}"))
        }
    })?;
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(DesktopError::worker(format!(
            "failed to capture {label} output"
        )));
    };
    let mut bytes = Vec::with_capacity(limit.min(4096));
    let mut buffer = [0_u8; 1024];
    let mut exceeded = false;
    loop {
        let count = stdout.read(&mut buffer).map_err(|error| {
            let _ = child.kill();
            let _ = child.wait();
            DesktopError::worker(format!("failed to read {label} output: {error}"))
        })?;
        if count == 0 {
            break;
        }
        let remaining = limit.saturating_sub(bytes.len());
        let retained = remaining.min(count);
        bytes.extend_from_slice(&buffer[..retained]);
        exceeded |= retained < count;
    }
    let status = child
        .wait()
        .map_err(|error| DesktopError::worker(format!("failed to reap {label}: {error}")))?;
    if !status.success() {
        return Err(DesktopError::conformance(format!(
            "{label} exited unsuccessfully ({status})"
        )));
    }
    if exceeded {
        return Err(DesktopError::conformance(format!(
            "{label} output exceeded {limit} bytes"
        )));
    }
    Ok(bytes)
}

#[derive(Debug, Clone, Copy)]
struct VideoToolboxCargoTest {
    package: &'static str,
    test: &'static str,
    label: &'static str,
    ignored: bool,
}

const VIDEOTOOLBOX_LOADER_TESTS: [VideoToolboxCargoTest; 6] = [
    VideoToolboxCargoTest {
        package: "vesper-player-plugin-loader",
        test: "tests::native_dynamic_tests::native_dynamic_loader_opens_videotoolbox_decoder",
        label: "VideoToolbox decoder loader verification",
        ignored: true,
    },
    VideoToolboxCargoTest {
        package: "player-platform-macos",
        test: "tests::macos_runtime_diagnostics_loads_real_videotoolbox_decoder_library",
        label: "VideoToolbox macOS runtime verification",
        ignored: true,
    },
    VideoToolboxCargoTest {
        package: "player-platform-macos",
        test: "tests::macos_videotoolbox_decoder_decodes_ffmpeg_packets_headless",
        label: "VideoToolbox headless decode verification",
        ignored: true,
    },
    VideoToolboxCargoTest {
        package: "player-platform-macos",
        test: "tests::macos_videotoolbox_decoder_flush_seek_and_eof_headless",
        label: "VideoToolbox headless lifecycle verification",
        ignored: true,
    },
    VideoToolboxCargoTest {
        package: "player-platform-macos",
        test: "tests::macos_native_frame_source_switch_releases_old_source_and_decodes_new_source",
        label: "VideoToolbox source switch cleanup verification",
        ignored: false,
    },
    VideoToolboxCargoTest {
        package: "player-platform-macos",
        test: "tests::source_normalizer_packet_source_drop_after_backpressure_has_no_outstanding_lease",
        label: "source normalizer lease cleanup verification",
        ignored: false,
    },
];

const VIDEOTOOLBOX_PLAYBACK_TESTS: [VideoToolboxCargoTest; 2] = [
    VideoToolboxCargoTest {
        package: "player-platform-macos",
        test: "tests::macos_native_frame_decoder_plugin_runtime_probes_with_surface",
        label: "VideoToolbox surface playback verification",
        ignored: true,
    },
    VideoToolboxCargoTest {
        package: "player-platform-macos",
        test: "tests::macos_native_frame_runtime_reopens_as_software_after_presenter_failure",
        label: "VideoToolbox software fallback verification",
        ignored: true,
    },
];

fn run_videotoolbox_loader_tests(
    root: &Path,
    assets: &VideoToolboxAssets,
) -> Result<(), DesktopError> {
    run_videotoolbox_cargo_tests(root, assets, &VIDEOTOOLBOX_LOADER_TESTS)
}

fn run_videotoolbox_playback_tests(
    root: &Path,
    assets: &VideoToolboxAssets,
) -> Result<(), DesktopError> {
    run_videotoolbox_cargo_tests(root, assets, &VIDEOTOOLBOX_PLAYBACK_TESTS)
}

fn run_videotoolbox_cargo_tests(
    root: &Path,
    assets: &VideoToolboxAssets,
    tests: &[VideoToolboxCargoTest],
) -> Result<(), DesktopError> {
    for test in tests {
        let mut command = cargo_command(root);
        command
            .arg("test")
            .arg("-p")
            .arg(test.package)
            .arg(test.test)
            .arg("--");
        if test.ignored {
            command.arg("--ignored");
        }
        command
            .arg("--exact")
            .env(
                "VESPER_DECODER_VIDEOTOOLBOX_PLUGIN_PATH",
                &assets.decoder_plugin,
            )
            .env("VESPER_DECODER_VIDEOTOOLBOX_SOURCE", &assets.smoke_source);
        run_command(&mut command, test.label)?;
    }
    Ok(())
}

fn cargo_command(root: &Path) -> Command {
    let cargo = env::var_os("CARGO")
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command.current_dir(root);
    command
}

fn target_directory(root: &Path) -> PathBuf {
    target_directory_from_override(root, env::var_os("CARGO_TARGET_DIR").as_deref())
}

fn target_directory_from_override(root: &Path, value: Option<&OsStr>) -> PathBuf {
    match value {
        Some(value) if !value.is_empty() => {
            let path = Path::new(value);
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                root.join(path)
            }
        }
        _ => root.join("target"),
    }
}

fn shared_library_name(stem: &str) -> Result<String, DesktopError> {
    shared_library_name_for(env::consts::OS, stem)
}

fn shared_library_name_for(platform: &str, stem: &str) -> Result<String, DesktopError> {
    match platform {
        "macos" => Ok(format!("lib{stem}.dylib")),
        "linux" => Ok(format!("lib{stem}.so")),
        "windows" => Ok(format!("{stem}.dll")),
        platform => Err(DesktopError::compatibility(format!(
            "unsupported desktop platform for dynamic plugin verification: {platform}"
        ))),
    }
}

fn normalize_runtime_path(path: &Path) -> PathBuf {
    path.to_path_buf()
}

fn require_tool(tool: &str) -> Result<(), DesktopError> {
    if command_available(tool) {
        Ok(())
    } else {
        Err(DesktopError::storage(format!(
            "Required tool is unavailable: {tool}"
        )))
    }
}

fn command_available(command: &str) -> bool {
    let path = Path::new(command);
    if path.components().count() > 1 {
        return path.is_file();
    }
    let Some(paths) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&paths).any(|directory| {
        let candidate = directory.join(command);
        #[cfg(windows)]
        {
            candidate.is_file()
                || [".exe", ".cmd", ".bat"]
                    .iter()
                    .any(|extension| directory.join(format!("{command}{extension}")).is_file())
        }
        #[cfg(not(windows))]
        candidate.is_file()
    })
}

fn is_ci_environment() -> bool {
    env::var("CI").is_ok_and(|value| value == "true") || env::var_os("GITHUB_ACTIONS").is_some()
}

fn run_command(command: &mut Command, label: &str) -> Result<(), DesktopError> {
    command
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    let status = command.status().map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            DesktopError::storage(format!(
                "Required command is unavailable for {label}: {error}"
            ))
        } else {
            DesktopError::worker(format!("failed to run {label}: {error}"))
        }
    })?;
    if status.success() {
        Ok(())
    } else {
        Err(DesktopError::conformance(format!(
            "{label} exited unsuccessfully ({status})"
        )))
    }
}

fn output_error(error: io::Error) -> DesktopError {
    DesktopError::worker(format!(
        "failed to write desktop verification output: {error}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    fn write_complete_desktop_install(root: &Path) {
        fs::create_dir_all(root.join("lib/pkgconfig")).expect("create pkg-config directory");
        for component in DESKTOP_REQUIRED_COMPONENTS {
            fs::write(
                root.join(format!("lib/pkgconfig/lib{component}.pc")),
                b"Version: 8.1.2\n",
            )
            .expect("write pkg-config fixture");
            fs::write(root.join(format!("lib/lib{component}.a")), b"archive\n")
                .expect("write static archive fixture");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn desktop_install_requires_every_linked_component() {
        let directory = tempfile::tempdir().expect("create desktop install fixture");
        let root = directory.path().join("install");
        fs::create_dir_all(root.join("lib/pkgconfig")).expect("create partial install");
        fs::write(root.join("lib/pkgconfig/libavutil.pc"), b"Version: 8.1.2\n")
            .expect("write partial pkg-config metadata");
        assert!(!desktop_install_complete(&root).expect("inspect partial install"));

        write_complete_desktop_install(&root);
        assert!(desktop_install_complete(&root).expect("inspect complete install"));
        fs::remove_file(root.join("lib/libavfilter.a")).expect("remove required archive");
        assert!(!desktop_install_complete(&root).expect("inspect incomplete archive set"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn desktop_install_reuse_requires_the_resolved_source_identity() {
        let directory = tempfile::tempdir().expect("create desktop install fixture");
        let root = directory.path();
        write_complete_desktop_install(root);
        let mut expected = DesktopFfmpegSourceReceipt {
            schema_version: 1,
            version: "8.1.2".to_owned(),
            source_url: "https://ffmpeg.org/releases/ffmpeg-8.1.2.tar.xz".to_owned(),
            source_sha256: "a".repeat(64),
        };
        assert!(!desktop_install_matches_source(root, &expected).expect("missing receipt"));
        let receipt = root.join(DESKTOP_SOURCE_RECEIPT);
        fs::write(
            &receipt,
            serde_json::to_vec_pretty(&expected).expect("encode receipt"),
        )
        .expect("write source receipt");
        assert!(desktop_install_matches_source(root, &expected).expect("matching receipt"));

        expected.version = "8.1.3".to_owned();
        assert!(!desktop_install_matches_source(root, &expected).expect("new patch"));
        expected.version = "8.1.2".to_owned();
        expected.source_sha256 = "b".repeat(64);
        assert!(!desktop_install_matches_source(root, &expected).expect("changed source bytes"));
        expected.source_sha256 = "a".repeat(64);
        expected.source_url = "https://mirror.example/ffmpeg-8.1.2.tar.xz".to_owned();
        assert!(!desktop_install_matches_source(root, &expected).expect("changed source URL"));
        fs::write(&receipt, b"invalid receipt").expect("write malformed receipt");
        assert!(!desktop_install_matches_source(root, &expected).expect("malformed receipt"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn desktop_source_checksum_rejects_mismatched_archives() {
        let directory = tempfile::tempdir().expect("create desktop source fixture");
        let archive = directory.path().join("ffmpeg.tar.xz");
        fs::write(&archive, b"not the locked archive").expect("write source fixture");
        let expected = hex::encode(Sha256::digest(b"locked archive"));
        let error = verify_desktop_source_sha256(&archive, Some(&expected))
            .expect_err("reject mismatched source archive");
        assert!(error.to_string().contains("checksum mismatch"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn desktop_publication_reports_and_preserves_failed_rollback() {
        let directory = tempfile::tempdir().expect("create desktop publication fixture");
        let source = directory.path().join("source");
        let target = directory.path().join("target");
        fs::create_dir_all(&source).expect("create replacement install");
        fs::write(source.join("new.txt"), b"new\n").expect("write replacement file");
        fs::create_dir_all(&target).expect("create previous install");
        fs::write(target.join("old.txt"), b"old\n").expect("write previous file");
        let mut occupy_target = |path: &Path| {
            fs::create_dir_all(path)?;
            fs::write(path.join("concurrent.txt"), b"concurrent\n")
        };

        let error = publish_desktop_install_with_hook(&source, &target, Some(&mut occupy_target))
            .expect_err("publication and rollback must fail");
        let message = error.to_string();
        assert!(message.contains("failed to restore the previous install"));
        let marker = "recovery data was preserved at '";
        let recovery = message
            .split_once(marker)
            .and_then(|(_, suffix)| suffix.strip_suffix('\''))
            .expect("extract recovery path");
        let recovery = Path::new(recovery);
        assert_eq!(
            fs::read(recovery.join("old.txt")).expect("read recovered previous install"),
            b"old\n"
        );
        assert_eq!(
            fs::read(target.join("concurrent.txt")).expect("read concurrent target"),
            b"concurrent\n"
        );
        assert!(source.join("new.txt").is_file());
    }

    #[test]
    fn remux_arguments_accept_the_legacy_order_and_example_alias() {
        assert_eq!(
            parse_remux_tokens(&["loader".to_owned(), "release".to_owned()]).expect("tokens"),
            (BuildProfile::Release, RemuxMode::Loader)
        );
        assert_eq!(
            parse_remux_tokens(&["debug".to_owned(), "example".to_owned()]).expect("tokens"),
            (BuildProfile::Debug, RemuxMode::Download)
        );
    }

    #[test]
    fn d3d11_contract_uses_the_windows_dll_name() {
        assert_eq!(
            shared_library_name_for("windows", "vesper_decoder_d3d11").expect("name"),
            "vesper_decoder_d3d11.dll"
        );
        assert_eq!(
            parse_d3d11_tokens(&["release".to_owned(), "all".to_owned()]).expect("tokens"),
            (BuildProfile::Release, D3d11Mode::All)
        );
    }

    #[test]
    fn videotoolbox_arguments_select_plugin_verification() {
        assert_eq!(
            parse_videotoolbox_tokens(&["all".to_owned(), "release".to_owned()]).expect("tokens"),
            (BuildProfile::Release, VideoToolboxMode::All)
        );
        assert_eq!(
            parse_videotoolbox_tokens(&["playback".into()]).expect("playback mode"),
            (BuildProfile::Debug, VideoToolboxMode::Playback)
        );
        for removed in ["window", "basic-player"] {
            assert!(parse_videotoolbox_tokens(&[removed.into()]).is_err());
        }
        assert_eq!(
            parse_videotoolbox_tokens(&[]).expect("default tokens"),
            (BuildProfile::Debug, VideoToolboxMode::Loader)
        );
    }

    #[test]
    fn target_directory_honors_relative_and_absolute_overrides() {
        let root = Path::new("/tmp/vesper");
        assert_eq!(
            target_directory_from_override(root, None),
            root.join("target")
        );
        assert_eq!(
            target_directory_from_override(root, Some(OsStr::new("custom-target"))),
            root.join("custom-target")
        );
        assert_eq!(
            target_directory_from_override(root, Some(OsStr::new("/private/tmp/vesper-target"))),
            PathBuf::from("/private/tmp/vesper-target")
        );
        assert_eq!(
            target_directory_from_override(root, Some(OsStr::new(""))),
            root.join("target")
        );
    }
}
