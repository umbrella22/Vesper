use std::{
    collections::{BTreeMap, HashSet},
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use player_model::MediaTrackCatalog;
use serde::Deserialize;
use url::Url;

use super::http::{HttpResource, HttpTransport};

// Match the mobile host kits' explicit sidecar count, byte and loading budgets.
const MAX_SUBTITLES: usize = 8;
const MAX_SUBTITLE_BYTES: usize = 2 * 1024 * 1024;
const SUBTITLE_TIMEOUT: Duration = Duration::from_secs(10);
pub(super) const MEDIA_STREAM: &str = "vesper-input://media";

fn is_http(uri: &str) -> bool {
    uri.split_once(':').is_some_and(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
    })
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MpvSourceOptions {
    pub local_dash: bool,
    pub headers: BTreeMap<String, String>,
    pub external_subtitles: Vec<MpvExternalSubtitle>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvExternalSubtitle {
    pub id: String,
    pub uri: String,
    pub mime_type: String,
    pub label: Option<String>,
    pub language: Option<String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub is_forced: bool,
}

pub(super) struct Subtitle {
    pub id: String,
    pub label: String,
    pub language: Option<String>,
    pub is_default: bool,
    pub is_forced: bool,
    pub stream_uri: String,
    pub data: Option<Arc<[u8]>>,
    pub failure: &'static str,
}

pub(super) struct Resources {
    pub closing: Arc<AtomicBool>,
    pub media: Option<HttpResource>,
    pub dash: Option<super::dash::DashInput>,
    pub subtitles: Vec<Subtitle>,
    // Omitted declarations also reserve their IDs for the lifetime of this source.
    pub subtitle_ids: HashSet<String>,
    subtitle_overflow: Option<(String, usize)>,
}

impl MpvExternalSubtitle {
    fn load(
        self,
        index: usize,
        io: Option<&Arc<HttpTransport>>,
        cancelled: &AtomicBool,
    ) -> Subtitle {
        let extension = match self.mime_type.to_ascii_lowercase().as_str() {
            "application/x-subrip" | "application/srt" => Some("srt"),
            "text/vtt" => Some("vtt"),
            "text/x-ssa" | "text/x-ass" => Some("ass"),
            _ => None,
        };
        let data = extension
            .and_then(|_| self.read_bytes(io, cancelled).ok())
            .map(Arc::from);
        Subtitle {
            label: self.label.unwrap_or_else(|| self.id.clone()),
            id: self.id,
            language: self.language,
            is_default: self.is_default,
            is_forced: self.is_forced,
            stream_uri: format!(
                "vesper-input://subtitle/{index}.{}",
                extension.unwrap_or("unknown")
            ),
            data,
            failure: if extension.is_some() {
                "subtitle_resource_failed"
            } else {
                "subtitle_encoding_unsupported"
            },
        }
    }

    fn read_bytes(
        &self,
        io: Option<&Arc<HttpTransport>>,
        cancelled: &AtomicBool,
    ) -> Result<Vec<u8>> {
        ensure!(
            !cancelled.load(Ordering::Acquire),
            "subtitle open cancelled"
        );
        if is_http(&self.uri) {
            let deadline = Instant::now() + SUBTITLE_TIMEOUT;
            let resource = HttpResource::new(
                io.context("HTTP transport unavailable")?.clone(),
                &self.uri,
                &self.headers,
            )?;
            return resource.subtitle(MAX_SUBTITLE_BYTES, || {
                cancelled.load(Ordering::Acquire) || Instant::now() >= deadline
            });
        }
        let path = if Path::new(&self.uri).is_absolute() {
            PathBuf::from(&self.uri)
        } else {
            Url::parse(&self.uri)?
                .to_file_path()
                .map_err(|_| anyhow::anyhow!("expected a local subtitle file"))?
        };
        ensure!(
            path.metadata()?.is_file(),
            "external subtitle must be a regular file"
        );
        let mut data = Vec::new();
        File::open(path)?
            .take((MAX_SUBTITLE_BYTES + 1) as u64)
            .read_to_end(&mut data)?;
        ensure!(
            data.len() <= MAX_SUBTITLE_BYTES,
            "external subtitle exceeds the size limit"
        );
        Ok(data)
    }
}

pub struct MpvPlaybackSource {
    pub(super) uri: String,
    pub(super) resources: Option<Arc<Resources>>,
}

impl MpvPlaybackSource {
    pub(super) fn plain(uri: &str) -> Self {
        Self {
            uri: uri.into(),
            resources: None,
        }
    }

    pub fn prepare(uri: &str, options: MpvSourceOptions, cancelled: &AtomicBool) -> Result<Self> {
        Self::prepare_resources(uri, options, cancelled, Arc::new(AtomicBool::new(false)))
    }

    /// A host can retire pending track and range requests without accessing the libmpv handle.
    pub fn prepare_with_cancellation(
        uri: &str,
        options: MpvSourceOptions,
        cancelled: Arc<AtomicBool>,
    ) -> Result<Self> {
        Self::prepare_resources(uri, options, &cancelled, cancelled.clone())
    }

    fn prepare_resources(
        uri: &str,
        options: MpvSourceOptions,
        cancelled: &AtomicBool,
        closing: Arc<AtomicBool>,
    ) -> Result<Self> {
        if !options.local_dash
            && options.headers.is_empty()
            && options.external_subtitles.is_empty()
        {
            return Ok(Self::plain(uri));
        }
        let mut ids = HashSet::new();
        for sub in &options.external_subtitles {
            ensure!(
                !sub.id.trim().is_empty() && ids.insert(sub.id.clone()),
                "external subtitle IDs must be non-blank and unique"
            );
        }
        ensure!(
            options
                .external_subtitles
                .iter()
                .filter(|s| s.is_default)
                .count()
                <= 1,
            "at most one external subtitle can be the default"
        );

        let remote_media = !options.headers.is_empty() && !Path::new(uri).is_absolute();
        if !options.local_dash && !remote_media && options.external_subtitles.is_empty() {
            return Ok(Self::plain(uri));
        }
        let needs_http = options.local_dash
            || remote_media
            || options.external_subtitles.iter().any(|s| is_http(&s.uri));
        let io = needs_http.then(HttpTransport::new).and_then(Result::ok);
        let dash = if options.local_dash {
            let path = Path::new(uri);
            ensure!(path.is_absolute(), "local DASH requires a local path");
            match super::dash::DashInput::open(
                path,
                io.as_ref().context("HTTP transport unavailable")?,
                &options.headers,
            ) {
                Ok(dash) => {
                    ensure!(
                        !dash.tracks.iter().any(|t| ids.contains(&t.info.id)),
                        "DASH and external subtitle IDs must be unique"
                    );
                    Some(dash)
                }
                // Keep the installed demuxer's existing header-free DASH routes.
                Err(_) if options.headers.is_empty() && options.external_subtitles.is_empty() => {
                    return Ok(Self::plain(uri));
                }
                Err(_) if options.headers.is_empty() => None,
                Err(error) => return Err(error),
            }
        } else {
            None
        };
        let media = if remote_media {
            Some(HttpResource::new(
                io.as_ref()
                    .context("could not initialize the HTTP transport")?
                    .clone(),
                uri,
                &options.headers,
            )?)
        } else {
            None
        };

        let mut declarations = options.external_subtitles;
        let subtitle_overflow = if declarations.len() > MAX_SUBTITLES {
            // Keep the caller's default within the loading budget and preserve the order of its siblings.
            if let Some(index) = declarations.iter().position(|s| s.is_default)
                && index >= MAX_SUBTITLES
            {
                declarations[MAX_SUBTITLES - 1..=index].rotate_right(1);
            }
            let first_omitted = declarations[MAX_SUBTITLES].id.clone();
            let count = declarations.len() - MAX_SUBTITLES;
            declarations.truncate(MAX_SUBTITLES);
            Some((first_omitted, count))
        } else {
            None
        };
        // A slow subtitle must not consume the loading budget of healthy siblings.
        // At most MAX_SUBTITLES jobs live here, and every remote read observes cancellation.
        let subtitles = std::thread::scope(|scope| {
            let io = io.as_ref();
            let jobs = declarations
                .into_iter()
                .enumerate()
                .map(|(index, sub)| {
                    std::thread::Builder::new()
                        .spawn_scoped(scope, move || sub.load(index, io, cancelled))
                })
                .collect::<std::io::Result<Vec<_>>>()?;
            jobs.into_iter()
                .map(|job| {
                    job.join()
                        .map_err(|_| anyhow::anyhow!("subtitle loader stopped"))
                })
                .collect::<Result<Vec<_>>>()
        })?;
        ensure!(!cancelled.load(Ordering::Acquire), "libmpv open cancelled");
        Ok(Self {
            uri: uri.into(),
            resources: Some(Arc::new(Resources {
                media,
                dash,
                subtitles,
                subtitle_ids: ids,
                subtitle_overflow,
                closing,
            })),
        })
    }

    /// Whether catalog IDs come from the local DASH manifest.
    pub fn has_dash_catalog(&self) -> bool {
        self.resources.as_ref().is_some_and(|r| r.dash.is_some())
    }

    /// Returns the first external subtitle omitted by the loading limit and the total omitted.
    pub fn subtitle_overflow(&self) -> Option<(&str, usize)> {
        let (id, count) = self.resources.as_ref()?.subtitle_overflow.as_ref()?;
        Some((id, *count))
    }

    /// Reports external tracks admitted for loading that did not reach the native track list.
    pub fn missing_subtitles<'a>(
        &'a self,
        catalog: &'a MediaTrackCatalog,
    ) -> impl Iterator<Item = (&'a str, &'static str)> {
        self.resources
            .iter()
            .flat_map(|r| &r.subtitles)
            .filter(|s| !catalog.tracks.iter().any(|t| t.id == s.id))
            .map(|s| (s.id.as_str(), s.failure))
    }
}
