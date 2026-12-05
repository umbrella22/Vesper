use std::{
    collections::{BTreeMap, HashSet},
    fs::File,
    io::Read,
    path::Path,
    sync::Arc,
};

use anyhow::{Context, Result, ensure};
use player_dash_hls_bridge::dash::{DashAdaptationKind, parse_single_file_vod};
use player_model::{MediaTrack, MediaTrackKind};
use url::Url;

use super::{
    MpvClient,
    http::{HttpResource, HttpTransport},
};

// Use the same manifest read budget as the Apple host kit's track catalog.
const MAX_MANIFEST_BYTES: u64 = 2 * 1024 * 1024;
pub(super) const STREAM_PREFIX: &str = "vesper-input://dash/";

pub(super) struct DashTrack {
    pub info: MediaTrack,
    pub stream_uri: String,
    pub resources: Vec<HttpResource>,
}

pub(super) struct DashInput {
    primary: usize,
    pub tracks: Vec<DashTrack>,
}

impl DashInput {
    pub fn open(
        path: &Path,
        io: &Arc<HttpTransport>,
        headers: &BTreeMap<String, String>,
    ) -> Result<Self> {
        // A local manifest has no HTTP origin to which credentials could be scoped.
        // Only public media negotiation fields are shared with its initial resource URLs.
        for (name, value) in headers {
            match name.to_ascii_lowercase().as_str() {
                "accept" | "accept-language" | "user-agent" => {}
                "origin" | "referer" => {
                    // Validate the original field as well: URL parsing normalizes dot segments
                    // and backslashes, but HTTP would send the caller's field verbatim.
                    let authority = value
                        .split_once("://")
                        .map(|(_, rest)| rest.strip_suffix('/').unwrap_or(rest));
                    ensure!(
                        authority.is_some_and(|a| !a.contains(['/', '\\', '@', '?', '#']))
                            && !value
                                .bytes()
                                .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
                            && Url::parse(value)
                                .is_ok_and(|url| matches!(url.scheme(), "https" | "http")
                                    && url.has_host()),
                        "local DASH Origin and Referer must be public HTTP origins"
                    );
                }
                _ => anyhow::bail!("local DASH accepts only public media negotiation headers"),
            }
        }
        ensure!(path.is_file(), "local DASH manifest must be a regular file");
        let mut xml = String::new();
        File::open(path)?
            .take(MAX_MANIFEST_BYTES + 1)
            .read_to_string(&mut xml)?;
        ensure!(
            xml.len() as u64 <= MAX_MANIFEST_BYTES,
            "local DASH manifest is too large"
        );
        // The parser's detailed errors can contain input URLs. Do not send those over the FFI.
        let mut vod = parse_single_file_vod(&xml).map_err(|_| {
            anyhow::anyhow!(
                "expected a clear single-period SegmentBase MPD with self-contained MP4 tracks"
            )
        })?;
        let mut tracks = Vec::new();
        let mut ids = HashSet::new();
        for set in vod
            .manifest
            .periods
            .into_iter()
            .flat_map(|p| p.adaptation_sets)
        {
            let kind = match set.kind {
                DashAdaptationKind::Audio => MediaTrackKind::Audio,
                DashAdaptationKind::Video => MediaTrackKind::Video,
                _ => anyhow::bail!("unsupported local DASH adaptation set"),
            };
            for rep in set.representations {
                ensure!(
                    ids.insert(rep.id.clone()),
                    "local DASH track IDs must be unique"
                );
                let alternates = vod.alternate_base_urls.remove(&rep.id).unwrap_or_default();
                let resources = std::iter::once(rep.base_url).chain(alternates).map(|candidate| {
                    let url = Url::parse(&candidate).context("local DASH representation requires an absolute HTTP URL")?;
                    ensure!(matches!(url.scheme(), "http" | "https") && url.has_host() && url.username().is_empty() && url.password().is_none(),
                            "local DASH representations must have HTTP(S) media URLs without user information");
                    HttpResource::new(io.clone(), url.as_str(), headers)
                }).collect::<Result<Vec<_>>>()?;
                let info = MediaTrack {
                    id: rep.id,
                    kind,
                    label: set.label.clone(),
                    language: set.language.clone(),
                    codec: Some(rep.codecs),
                    bit_rate: rep.bandwidth,
                    width: rep.width,
                    height: rep.height,
                    frame_rate: rep.frame_rate.as_deref().and_then(frame_rate),
                    sample_rate: rep
                        .audio_sampling_rate
                        .as_deref()
                        .and_then(|s| s.parse().ok()),
                    channels: None,
                    is_default: set.is_default,
                    is_forced: false,
                    support: Default::default(),
                };
                tracks.push(DashTrack {
                    info,
                    stream_uri: format!("{STREAM_PREFIX}{}", tracks.len()),
                    resources,
                });
            }
        }
        let primary = Self::default_index(&tracks, MediaTrackKind::Video)
            .or_else(|| Self::default_index(&tracks, MediaTrackKind::Audio))
            .context("local DASH requires an audio or video representation")?;
        Ok(Self { primary, tracks })
    }

    pub fn primary(&self) -> &DashTrack {
        &self.tracks[self.primary]
    }

    pub fn is_audio_only(&self) -> bool {
        self.primary().info.kind == MediaTrackKind::Audio
    }

    fn default_index(tracks: &[DashTrack], kind: MediaTrackKind) -> Option<usize> {
        // Video starts on the first representation. Audio prefers the main role.
        if kind == MediaTrackKind::Audio
            && let Some(index) = tracks
                .iter()
                .position(|t| t.info.kind == kind && t.info.is_default)
        {
            return Some(index);
        }
        tracks.iter().position(|t| t.info.kind == kind)
    }

    pub fn default_track(&self, kind: MediaTrackKind) -> Option<&DashTrack> {
        Self::default_index(&self.tracks, kind).map(|index| &self.tracks[index])
    }

    pub fn native_track(&self, kind: &str, external: Option<&str>) -> Option<&DashTrack> {
        let track = match external {
            Some(uri) => self
                .tracks
                .get(uri.strip_prefix(STREAM_PREFIX)?.parse::<usize>().ok()?)?,
            None => self.primary(),
        };
        matches!(
            (kind, track.info.kind),
            ("video", MediaTrackKind::Video) | ("audio", MediaTrackKind::Audio)
        )
        .then_some(track)
    }
}

impl DashTrack {
    pub fn attach(&self, client: &MpvClient) -> Result<()> {
        let command = match self.info.kind {
            MediaTrackKind::Video => "video-add",
            MediaTrackKind::Audio => "audio-add",
            _ => anyhow::bail!("expected a DASH audio or video track"),
        };
        client.command_args(&[command.into(), self.stream_uri.clone(), "select".into()])?;
        Ok(())
    }
}

fn frame_rate(value: &str) -> Option<f64> {
    let (n, d) = value.split_once('/').unwrap_or((value, "1"));
    let rate = n.parse::<f64>().ok()? / d.parse::<f64>().ok()?;
    (rate.is_finite() && rate > 0.0).then_some(rate)
}
