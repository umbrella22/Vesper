use std::borrow::Cow;
use std::collections::HashMap;

use crate::{
    dash::model::{
        ByteRange, DashAdaptationKind, DashAdaptationSet, DashManifest, DashManifestType,
        DashPeriod, DashRepresentation, DashSegmentBase, DashSegmentTemplate,
        DashSegmentTimelineEntry,
    },
    error::{DashHlsError, DashHlsResult, SubtitleErrorDetails},
};

pub fn parse_mpd(input: &str) -> DashHlsResult<DashManifest> {
    parse_mpd_with_base_uri(input, None)
}

pub fn parse_mpd_with_base_uri(
    input: &str,
    manifest_uri: Option<&str>,
) -> DashHlsResult<DashManifest> {
    let document = parse_xml_document(input)?;
    parse_document(&document, manifest_uri, None)
}

/// A single-file manifest and its ordered, representation-level alternative media locations.
pub struct SingleFileDashVod {
    pub manifest: DashManifest,
    pub alternate_base_urls: HashMap<String, Vec<String>>,
}

/// Parses a single-period VOD in which each audio or video representation is
/// one self-contained ISO BMFF resource with its own initialization and index.
pub fn parse_single_file_vod(input: &str) -> DashHlsResult<SingleFileDashVod> {
    let document = parse_xml_document(input)?;
    fn outside_single_file_profile(node: &XmlNode) -> bool {
        match node.local_name() {
            "ContentProtection" | "SegmentList" | "SegmentTemplate" | "RepresentationIndex" => true,
            "Initialization" if node.attr("sourceURL").is_some() => true,
            "Representation" if node.attr("id").is_none_or(|id| id.trim().is_empty()) => true,
            "SegmentBase"
                if node
                    .attr("presentationTimeOffset")
                    .is_some_and(|v| parse_u64(v) != Some(0)) =>
            {
                true
            }
            "Period"
                if node
                    .attr("start")
                    .is_some_and(|v| parse_iso8601_duration_seconds(v) != Some(0.0)) =>
            {
                true
            }
            _ => node.children.iter().any(outside_single_file_profile),
        }
    }
    let unsupported =
        || DashHlsError::UnsupportedMpd("expected clear single-file SegmentBase VOD".into());
    if outside_single_file_profile(&document) {
        return Err(unsupported());
    }
    let mut alternate_base_urls = HashMap::new();
    let manifest = parse_document(&document, None, Some(&mut alternate_base_urls))?;
    let [period] = manifest.periods.as_slice() else {
        return Err(unsupported());
    };
    if manifest.manifest_type != DashManifestType::Static
        || !manifest.duration_ms.is_some_and(|d| d > 0)
        || period.adaptation_sets.is_empty()
        || period.adaptation_sets.iter().any(|set| {
            let mime = match set.kind {
                DashAdaptationKind::Video => "video/mp4",
                DashAdaptationKind::Audio => "audio/mp4",
                _ => return true,
            };
            set.representations.is_empty()
                || set.representations.iter().any(|rep| {
                    !rep.mime_type.eq_ignore_ascii_case(mime)
                        || rep.segment_base.is_none()
                        || rep.codecs.is_empty()
                        || rep.base_url.is_empty()
                })
        })
    {
        return Err(unsupported());
    }
    Ok(SingleFileDashVod {
        manifest,
        alternate_base_urls,
    })
}

fn parse_document(
    document: &XmlNode,
    manifest_uri: Option<&str>,
    mut alternates: Option<&mut HashMap<String, Vec<String>>>,
) -> DashHlsResult<DashManifest> {
    let mpd = document
        .children
        .iter()
        .find(|child| child.local_name() == "MPD")
        .ok_or_else(|| DashHlsError::InvalidMpd("missing MPD root".to_owned()))?;

    let mpd_base = child_text(mpd, "BaseURL")
        .map(|base| resolve_uri(manifest_uri.unwrap_or_default(), base))
        .transpose()?
        .unwrap_or_else(|| manifest_uri.unwrap_or_default().to_owned());
    let manifest_type = parse_manifest_type(mpd.attr("type").unwrap_or("static"))?;
    let duration_ms = mpd
        .attr("mediaPresentationDuration")
        .and_then(parse_iso8601_duration_ms);
    let min_buffer_time_ms = mpd
        .attr("minBufferTime")
        .and_then(parse_iso8601_duration_ms);
    let minimum_update_period_ms = mpd
        .attr("minimumUpdatePeriod")
        .and_then(parse_iso8601_duration_ms);
    let time_shift_buffer_depth_ms = mpd
        .attr("timeShiftBufferDepth")
        .and_then(parse_iso8601_duration_ms);

    let mut periods = Vec::new();
    for period in mpd.children_named("Period") {
        periods.push(parse_period(period, &mpd_base, alternates.as_deref_mut())?);
    }

    if periods.is_empty() {
        return Err(DashHlsError::UnsupportedMpd(
            "MPD must contain at least one Period".to_owned(),
        ));
    }

    Ok(DashManifest {
        manifest_type,
        duration_ms,
        min_buffer_time_ms,
        minimum_update_period_ms,
        time_shift_buffer_depth_ms,
        periods,
    })
}

fn parse_manifest_type(value: &str) -> DashHlsResult<DashManifestType> {
    if value.eq_ignore_ascii_case("static") {
        return Ok(DashManifestType::Static);
    }
    if value.eq_ignore_ascii_case("dynamic") {
        return Ok(DashManifestType::Dynamic);
    }
    Err(DashHlsError::UnsupportedMpd(format!(
        "MPD type `{value}` is not supported"
    )))
}

fn parse_period(
    node: &XmlNode,
    inherited_base_uri: &str,
    mut alternates: Option<&mut HashMap<String, Vec<String>>>,
) -> DashHlsResult<DashPeriod> {
    let period_base = child_text(node, "BaseURL")
        .map(|base| resolve_uri(inherited_base_uri, base))
        .transpose()?
        .unwrap_or_else(|| inherited_base_uri.to_owned());
    let mut adaptation_sets = Vec::new();

    for adaptation in node.children_named("AdaptationSet") {
        adaptation_sets.push(parse_adaptation_set(
            adaptation,
            &period_base,
            alternates.as_deref_mut(),
        )?);
    }

    Ok(DashPeriod {
        id: node.attr("id").map(str::to_owned),
        adaptation_sets,
    })
}

fn parse_adaptation_set(
    node: &XmlNode,
    inherited_base_uri: &str,
    mut alternates: Option<&mut HashMap<String, Vec<String>>>,
) -> DashHlsResult<DashAdaptationSet> {
    let adaptation_base = child_text(node, "BaseURL")
        .map(|base| resolve_uri(inherited_base_uri, base))
        .transpose()?
        .unwrap_or_else(|| inherited_base_uri.to_owned());
    let mime_type = node.attr("mimeType").map(str::to_owned);
    let mut kind = adaptation_kind(
        node.attr("contentType"),
        mime_type.as_deref(),
        node.attr("lang"),
    );
    if kind == DashAdaptationKind::Unknown {
        kind = infer_kind_from_representations(node);
    }
    let requires_initialization = matches!(
        kind,
        DashAdaptationKind::Audio | DashAdaptationKind::Video | DashAdaptationKind::Unknown
    );
    let inherited_segment_base = parse_segment_base(node)?;
    let inherited_segment_template = parse_segment_template(node, requires_initialization)?;
    // Subtitle metadata:
    // - prefer a standard `<Label>` child element, fall back to the
    //   compatibility `AdaptationSet@label` attribute so existing host
    //   output keeps working until it migrates to standard elements.
    // - the DASH role scheme `urn:mpeg:dash:role:2011` defines `main`
    //   (default selection) and `forced-subtitle` (forced narrative).
    let label = child_text(node, "Label")
        .map(str::to_owned)
        .or_else(|| node.attr("label").map(str::to_owned));
    let (is_default, is_forced) = parse_subtitle_roles(node);
    let mut representations = Vec::new();

    for representation in node.children_named("Representation") {
        // Subtitle `Representation@id` is the source of stable track
        // identity, so a missing id must surface
        // `subtitle_track_identity_ambiguous` rather than being silently
        // synthesized. Audio/video keep the legacy `representation-{index}`
        // fallback because their identity is not part of this contract.
        let id = match representation.attr("id") {
            Some(value) if !value.trim().is_empty() => value.to_owned(),
            _ => {
                if matches!(kind, DashAdaptationKind::Subtitle) {
                    return Err(DashHlsError::Subtitle {
                        details: SubtitleErrorDetails::new(
                            "subtitle_track_identity_ambiguous",
                            "identity",
                            None,
                            false,
                            "missing Representation@id in subtitle adaptation set",
                        ),
                    });
                }
                format!("representation-{}", representations.len())
            }
        };
        let base_url = child_text(representation, "BaseURL")
            .map(|base| resolve_uri(&adaptation_base, base))
            .transpose()?
            .unwrap_or_else(|| adaptation_base.clone());
        if let Some(alternates) = alternates.as_deref_mut() {
            let urls = representation
                .children_named("BaseURL")
                .map(|child| child.text.trim())
                .filter(|value| !value.is_empty())
                .skip(1)
                .map(|value| resolve_uri(&adaptation_base, value))
                .collect::<DashHlsResult<Vec<_>>>()?;
            if !urls.is_empty() {
                alternates.insert(id.clone(), urls);
            }
        }
        let representation_mime_type = representation
            .attr("mimeType")
            .map(str::to_owned)
            .or_else(|| mime_type.clone())
            .unwrap_or_default();
        let codecs = representation
            .attr("codecs")
            .or_else(|| node.attr("codecs"))
            .unwrap_or_default()
            .to_owned();
        let segment_base =
            parse_segment_base(representation)?.or_else(|| inherited_segment_base.clone());
        let segment_template = parse_segment_template(representation, requires_initialization)?
            .or_else(|| inherited_segment_template.clone());

        representations.push(DashRepresentation {
            id,
            base_url,
            mime_type: representation_mime_type,
            codecs,
            bandwidth: representation.attr("bandwidth").and_then(parse_u64),
            width: representation.attr("width").and_then(parse_u32),
            height: representation.attr("height").and_then(parse_u32),
            frame_rate: representation.attr("frameRate").map(str::to_owned),
            audio_sampling_rate: representation.attr("audioSamplingRate").map(str::to_owned),
            segment_base,
            segment_template,
        });
    }

    Ok(DashAdaptationSet {
        id: node.attr("id").map(str::to_owned),
        kind,
        mime_type,
        language: node.attr("lang").map(str::to_owned),
        label,
        is_default,
        is_forced,
        representations,
    })
}

/// Reads subtitle selection flags from DASH `<Role>` children.
///
/// Only the standard role scheme `urn:mpeg:dash:role:2011` is interpreted
/// for default/forced semantics. `main` marks the default subtitle rendition
/// for selection; `forced-subtitle` and the snake-spelled
/// `forced_subtitle` alias both mark a forced narrative. Other schemes or
/// role values are ignored without raising so future role vocabularies do
/// not break parsing.
fn parse_subtitle_roles(node: &XmlNode) -> (bool, bool) {
    const STANDARD_ROLE_SCHEME: &str = "urn:mpeg:dash:role:2011";
    let mut is_default = false;
    let mut is_forced = false;
    for role in node.children_named("Role") {
        let scheme = role.attr("schemeIdUri").unwrap_or(STANDARD_ROLE_SCHEME);
        if scheme != STANDARD_ROLE_SCHEME {
            continue;
        }
        match role.attr("value").unwrap_or_default() {
            "main" => is_default = true,
            "forced-subtitle" | "forced_subtitle" => is_forced = true,
            _ => {}
        }
    }
    (is_default, is_forced)
}

fn adaptation_kind(
    content_type: Option<&str>,
    mime_type: Option<&str>,
    language: Option<&str>,
) -> DashAdaptationKind {
    let content_type = content_type.unwrap_or_default().to_ascii_lowercase();
    let mime_type = mime_type.unwrap_or_default().to_ascii_lowercase();
    if content_type == "video" || mime_type.starts_with("video/") {
        DashAdaptationKind::Video
    } else if content_type == "audio" || mime_type.starts_with("audio/") {
        DashAdaptationKind::Audio
    } else if content_type == "text"
        || content_type == "subtitle"
        || mime_type.contains("vtt")
        || language.is_some() && mime_type.starts_with("text/")
    {
        DashAdaptationKind::Subtitle
    } else {
        DashAdaptationKind::Unknown
    }
}

fn infer_kind_from_representations(node: &XmlNode) -> DashAdaptationKind {
    for representation in node.children_named("Representation") {
        let kind = adaptation_kind(
            None,
            representation
                .attr("mimeType")
                .or_else(|| node.attr("mimeType")),
            node.attr("lang"),
        );
        if kind != DashAdaptationKind::Unknown {
            return kind;
        }
    }
    for representation in node.children_named("Representation") {
        let codecs = representation
            .attr("codecs")
            .or_else(|| node.attr("codecs"));
        for codec in codecs.unwrap_or_default().split(',') {
            let codec = codec
                .trim()
                .split('.')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            let kind = match codec.as_str() {
                "avc1" | "avc3" | "hvc1" | "hev1" | "dvh1" | "dvhe" | "av01" | "vp09" | "vvc1"
                | "vvi1" => DashAdaptationKind::Video,
                "mp4a" | "ac-3" | "ec-3" | "opus" | "flac" => DashAdaptationKind::Audio,
                "wvtt" | "stpp" => DashAdaptationKind::Subtitle,
                _ => DashAdaptationKind::Unknown,
            };
            if kind != DashAdaptationKind::Unknown {
                return kind;
            }
        }
    }
    DashAdaptationKind::Unknown
}

fn parse_segment_base(node: &XmlNode) -> DashHlsResult<Option<DashSegmentBase>> {
    let Some(segment_base) = node.children_named("SegmentBase").next() else {
        return Ok(None);
    };
    let Some(index_range_value) = segment_base.attr("indexRange") else {
        return Ok(None);
    };
    let Some(initialization_value) = segment_base
        .children_named("Initialization")
        .next()
        .and_then(|node| node.attr("range"))
    else {
        return Ok(None);
    };
    let index_range = parse_byte_range(index_range_value)?;
    let initialization = parse_byte_range(initialization_value)?;

    Ok(Some(DashSegmentBase {
        initialization,
        index_range,
    }))
}

fn parse_segment_template(
    node: &XmlNode,
    requires_initialization: bool,
) -> DashHlsResult<Option<DashSegmentTemplate>> {
    let Some(segment_template) = node.children_named("SegmentTemplate").next() else {
        return Ok(None);
    };
    let duration = parse_positive_u64(
        segment_template.attr("duration"),
        "SegmentTemplate duration",
    )?;
    let timescale = segment_template
        .attr("timescale")
        .map(|value| {
            value.parse::<u64>().map_err(|_| {
                DashHlsError::InvalidMpd("SegmentTemplate timescale must be positive".to_owned())
            })
        })
        .transpose()?
        .unwrap_or(1);
    if timescale == 0 {
        return Err(DashHlsError::InvalidMpd(
            "SegmentTemplate timescale must be positive".to_owned(),
        ));
    }
    let start_number = segment_template
        .attr("startNumber")
        .and_then(parse_u64)
        .unwrap_or(1);
    let presentation_time_offset = segment_template
        .attr("presentationTimeOffset")
        .and_then(parse_u64)
        .unwrap_or(0);
    let timeline = parse_segment_timeline(segment_template)?;
    if duration.is_none() && timeline.is_empty() {
        return Err(DashHlsError::UnsupportedMpd(
            "SegmentTemplate requires duration or SegmentTimeline".to_owned(),
        ));
    }
    let initialization = segment_template
        .attr("initialization")
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let media = segment_template.attr("media").unwrap_or_default();
    if media.is_empty() {
        return Err(DashHlsError::UnsupportedMpd(
            "SegmentTemplate must provide media template".to_owned(),
        ));
    }
    if requires_initialization && initialization.is_none() {
        return Err(DashHlsError::UnsupportedMpd(
            "SegmentTemplate must provide initialization template".to_owned(),
        ));
    }

    Ok(Some(DashSegmentTemplate {
        timescale,
        duration,
        start_number,
        presentation_time_offset,
        initialization,
        media: media.to_owned(),
        timeline,
    }))
}

fn parse_segment_timeline(node: &XmlNode) -> DashHlsResult<Vec<DashSegmentTimelineEntry>> {
    let Some(timeline) = node.children_named("SegmentTimeline").next() else {
        return Ok(Vec::new());
    };
    let mut entries = Vec::with_capacity(timeline.children.len().min(1024));
    for entry in timeline.children_named("S") {
        let duration =
            parse_positive_u64(entry.attr("d"), "SegmentTimeline S@d")?.ok_or_else(|| {
                DashHlsError::InvalidMpd(
                    "SegmentTimeline S must provide positive duration".to_owned(),
                )
            })?;
        let repeat_count = match entry.attr("r") {
            Some(value) => {
                let parsed = value.parse::<i32>().map_err(|_| {
                    DashHlsError::InvalidMpd(format!(
                        "invalid SegmentTimeline repeat count {value}"
                    ))
                })?;
                if parsed < -1 {
                    return Err(DashHlsError::InvalidMpd(format!(
                        "invalid SegmentTimeline repeat count {value}"
                    )));
                }
                parsed
            }
            None => 0,
        };
        entries.push(DashSegmentTimelineEntry {
            start_time: entry.attr("t").and_then(parse_u64),
            duration,
            repeat_count,
        });
    }
    if entries.is_empty() {
        return Err(DashHlsError::InvalidMpd(
            "SegmentTimeline must contain at least one S entry".to_owned(),
        ));
    }
    Ok(entries)
}

fn parse_positive_u64(value: Option<&str>, field: &str) -> DashHlsResult<Option<u64>> {
    let Some(value) = value else {
        return Ok(None);
    };
    let parsed = value
        .parse::<u64>()
        .map_err(|_| DashHlsError::InvalidMpd(format!("{field} must be a positive integer")))?;
    if parsed == 0 {
        return Err(DashHlsError::InvalidMpd(format!(
            "{field} must be a positive integer"
        )));
    }
    Ok(Some(parsed))
}

fn parse_byte_range(value: &str) -> DashHlsResult<ByteRange> {
    let (start, end) = value
        .split_once('-')
        .ok_or_else(|| DashHlsError::InvalidMpd(format!("invalid byte range {value}")))?;
    let start = start
        .trim()
        .parse()
        .map_err(|_| DashHlsError::InvalidMpd(format!("invalid byte range {value}")))?;
    let end = end
        .trim()
        .parse()
        .map_err(|_| DashHlsError::InvalidMpd(format!("invalid byte range {value}")))?;
    if end < start {
        return Err(DashHlsError::InvalidMpd(format!(
            "invalid byte range {value}"
        )));
    }
    Ok(ByteRange { start, end })
}

fn parse_iso8601_duration_ms(value: &str) -> Option<u64> {
    let seconds = parse_iso8601_duration_seconds(value)?;
    (seconds > 0.0).then(|| (seconds * 1000.0).round() as u64)
}

fn parse_iso8601_duration_seconds(value: &str) -> Option<f64> {
    let rest = value.strip_prefix('P')?;
    if rest.is_empty() {
        return None;
    }
    let (date, time) = match rest.split_once('T') {
        Some((_, "")) => return None,
        Some(parts) => parts,
        None => (rest, ""),
    };
    let mut seconds = 0.0_f64;
    for (part, is_date) in [(date, true), (time, false)] {
        let mut number = String::new();
        let mut previous_unit = 0;
        for ch in part.chars() {
            if ch.is_ascii_digit() || ch == '.' {
                number.push(ch);
                continue;
            }
            let value: f64 = number.parse().ok()?;
            if !value.is_finite() {
                return None;
            }
            number.clear();
            let (unit, multiplier) = match (is_date, ch) {
                // Calendar years and months need a reference date. Zero values
                // are common in DASH encoders and do not affect the duration.
                (true, 'Y') if value == 0.0 => (1, 0.0),
                (true, 'M') if value == 0.0 => (2, 0.0),
                (true, 'D') => (3, 86_400.0),
                (false, 'H') => (1, 3_600.0),
                (false, 'M') => (2, 60.0),
                (false, 'S') => (3, 1.0),
                _ => return None,
            };
            if unit <= previous_unit {
                return None;
            }
            previous_unit = unit;
            seconds += value * multiplier;
        }
        if !number.is_empty() {
            return None;
        }
    }
    seconds.is_finite().then_some(seconds)
}

fn parse_u64(value: &str) -> Option<u64> {
    value.trim().parse().ok()
}

fn parse_u32(value: &str) -> Option<u32> {
    value.trim().parse().ok()
}

fn child_text<'a>(node: &'a XmlNode<'_>, name: &'a str) -> Option<&'a str> {
    node.children_named(name)
        .find_map(|child| (!child.text.trim().is_empty()).then(|| child.text.trim()))
}

fn resolve_uri(base_uri: &str, reference: &str) -> DashHlsResult<String> {
    let reference = reference.trim();
    if reference.is_empty() {
        return Ok(base_uri.to_owned());
    }
    if has_uri_scheme(reference) || base_uri.is_empty() {
        return Ok(reference.to_owned());
    }
    if has_uri_scheme(base_uri) {
        return url::Url::parse(base_uri)
            .and_then(|base| base.join(reference))
            .map(String::from)
            .map_err(|error| {
                DashHlsError::InvalidMpd(format!("invalid BaseURL reference: {error}"))
            });
    }

    // Parsing without a manifest URI must keep relative BaseURLs relative.
    // Only the path participates in directory merging and dot-segment removal.
    if reference.starts_with("//") {
        return Ok(reference.to_owned());
    }
    let (base_path, base_suffix) = split_uri_suffix(base_uri);
    let (reference_path, reference_suffix) = split_uri_suffix(reference);
    if reference_path.is_empty() {
        let query = if reference.starts_with('#') {
            base_suffix.split('#').next().unwrap_or_default()
        } else {
            ""
        };
        return Ok(format!("{base_path}{query}{reference_suffix}"));
    }
    let (authority, base_path) = if let Some(rest) = base_path.strip_prefix("//") {
        let end = rest.find('/').map_or(base_path.len(), |index| index + 2);
        (&base_path[..end], &base_path[end..])
    } else {
        ("", base_path)
    };
    let path = if reference_path.starts_with('/') {
        reference_path.to_owned()
    } else {
        let directory = base_path
            .rfind('/')
            .map_or("", |index| &base_path[..=index]);
        let directory = if directory.is_empty() && !authority.is_empty() {
            "/"
        } else {
            directory
        };
        format!("{directory}{reference_path}")
    };
    Ok(format!(
        "{authority}{}{reference_suffix}",
        normalize_relative_path(&path)
    ))
}

fn has_uri_scheme(value: &str) -> bool {
    let Some((scheme, _)) = value.split_once(':') else {
        return false;
    };
    scheme.starts_with(|ch: char| ch.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))
}

fn split_uri_suffix(uri: &str) -> (&str, &str) {
    uri.find(['?', '#'])
        .map_or((uri, ""), |index| uri.split_at(index))
}

fn normalize_relative_path(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut parts = Vec::new();
    let mut segments = path.strip_prefix('/').unwrap_or(path).split('/').peekable();
    while let Some(part) = segments.next() {
        match part {
            "." => {
                if segments.peek().is_none() {
                    parts.push("");
                }
            }
            ".." => {
                if parts.last().is_some_and(|last| *last != "..") {
                    parts.pop();
                } else if !absolute {
                    parts.push(part);
                }
                if segments.peek().is_none() {
                    parts.push("");
                }
            }
            // Empty path segments are significant and must not be collapsed.
            _ => parts.push(part),
        }
    }
    let mut normalized = if absolute {
        "/".to_owned()
    } else {
        String::new()
    };
    normalized.push_str(&parts.join("/"));
    if normalized.is_empty() {
        ".".to_owned()
    } else if !absolute
        && (normalized.starts_with('/')
            || normalized
                .split('/')
                .next()
                .is_some_and(|part| part.contains(':')))
    {
        // Dot removal must not turn a relative path into a root path,
        // network-path reference, or URI with a scheme.
        format!("./{normalized}")
    } else if absolute && normalized.starts_with("//") {
        format!("/.{normalized}")
    } else {
        normalized
    }
}

// A SegmentTimeline can contain thousands of S elements with just t, d and r.
// Keep these fields inline. All other names, including namespaced attributes,
// retain the general lookup and entity decoding rules.
#[derive(Debug)]
enum XmlAttributes<'a> {
    Timing([Option<&'a str>; 3]),
    Named(HashMap<&'a str, Cow<'a, str>>),
}

impl<'a> XmlAttributes<'a> {
    const TIMING_KEYS: [&'static str; 3] = ["t", "d", "r"];

    fn insert(&mut self, key: &'a str, value: Cow<'a, str>) {
        match self {
            Self::Named(named) => {
                named.insert(key, value);
            }
            Self::Timing(fields) => {
                if let Cow::Borrowed(raw) = value
                    && let Some(index) = Self::TIMING_KEYS.iter().position(|&k| k == key)
                {
                    fields[index] = Some(raw);
                    return;
                }
                // Promote once for extra attributes or decoded entities.
                let mut named = HashMap::new();
                for (k, v) in Self::TIMING_KEYS.into_iter().zip(*fields) {
                    if let Some(raw) = v {
                        named.insert(k, Cow::Borrowed(raw));
                    }
                }
                named.insert(key, value);
                *self = Self::Named(named);
            }
        }
    }

    fn get(&self, name: &str) -> Option<&str> {
        match self {
            Self::Timing(fields) => Self::TIMING_KEYS
                .iter()
                .position(|&key| key == name)
                .and_then(|index| fields[index]),
            Self::Named(named) => named.get(name).map(Cow::as_ref).or_else(|| {
                named
                    .iter()
                    .find_map(|(key, value)| (local_name(key) == name).then_some(value.as_ref()))
            }),
        }
    }
}

#[derive(Debug)]
struct XmlNode<'a> {
    name: &'a str,
    attributes: XmlAttributes<'a>,
    text: String,
    children: Vec<XmlNode<'a>>,
}

impl<'a> XmlNode<'a> {
    fn new(name: &'a str) -> Self {
        Self {
            name,
            attributes: XmlAttributes::Named(HashMap::new()),
            text: String::new(),
            children: Vec::new(),
        }
    }

    fn local_name(&self) -> &str {
        local_name(self.name)
    }

    fn attr(&self, name: &str) -> Option<&str> {
        self.attributes.get(name)
    }

    fn children_named<'n>(&'n self, name: &'n str) -> impl Iterator<Item = &'n Self> {
        self.children
            .iter()
            .filter(move |child| child.local_name() == name)
    }
}

fn local_name(name: &str) -> &str {
    name.rsplit_once(':')
        .map(|(_, local)| local)
        .unwrap_or(name)
}

fn parse_xml_document(input: &str) -> DashHlsResult<XmlNode<'_>> {
    let mut stack = vec![XmlNode::new("#document")];
    let mut cursor = 0;

    while let Some(tag_start_offset) = input[cursor..].find('<') {
        let tag_start = cursor + tag_start_offset;
        append_text(&mut stack, &input[cursor..tag_start])?;

        if input[tag_start..].starts_with("<!--") {
            let end = input[tag_start + 4..]
                .find("-->")
                .ok_or_else(|| DashHlsError::InvalidMpd("unterminated XML comment".to_owned()))?;
            cursor = tag_start + 4 + end + 3;
            continue;
        }
        if input[tag_start..].starts_with("<?") {
            let end = input[tag_start + 2..].find("?>").ok_or_else(|| {
                DashHlsError::InvalidMpd("unterminated XML declaration".to_owned())
            })?;
            cursor = tag_start + 2 + end + 2;
            continue;
        }
        if input[tag_start..].starts_with("<!") {
            let end = find_tag_end(input, tag_start)?;
            cursor = end + 1;
            continue;
        }

        let tag_end = find_tag_end(input, tag_start)?;
        let body = input[tag_start + 1..tag_end].trim();
        if let Some(end_name) = body.strip_prefix('/') {
            close_node(&mut stack, end_name.trim())?;
        } else {
            let self_closing = body.ends_with('/');
            let body = if self_closing {
                body[..body.len().saturating_sub(1)].trim()
            } else {
                body
            };
            let (name, attributes) = parse_start_tag(body)?;
            let node = XmlNode {
                name,
                attributes,
                text: String::new(),
                children: Vec::new(),
            };
            if self_closing {
                let parent = stack.last_mut().ok_or_else(|| {
                    DashHlsError::InvalidMpd("XML parser stack underflow".to_owned())
                })?;
                parent.children.push(node);
            } else {
                // Bound the XML element nesting depth. The stack is driven by
                // untrusted MPD input; a malformed/manifest with deeply nested
                // elements (e.g. `<a><a><a>...` repeated millions of times)
                // would otherwise grow `stack` without limit, exhausting memory
                // or risking stack overflow during deep `XmlNode` drops. 256
                // dwarfs any realistic MPD (MPD -> Period -> AdaptationSet ->
                // Representation -> SegmentBase/SegmentTemplate -> Initialization
                // is typically depth <= 8) while keeping worst-case memory
                // bounded at ~256 * sizeof(XmlNode).
                const MAX_XML_ELEMENT_DEPTH: usize = 256;
                if stack.len() >= MAX_XML_ELEMENT_DEPTH {
                    return Err(DashHlsError::InvalidMpd(format!(
                        "MPD element nesting exceeds {MAX_XML_ELEMENT_DEPTH}"
                    )));
                }
                stack.push(node);
            }
        }
        cursor = tag_end + 1;
    }

    append_text(&mut stack, &input[cursor..])?;
    if stack.len() != 1 {
        return Err(DashHlsError::InvalidMpd(
            "unclosed XML element in MPD".to_owned(),
        ));
    }
    stack
        .pop()
        .ok_or_else(|| DashHlsError::InvalidMpd("empty XML parser stack".to_owned()))
}

fn append_text(stack: &mut [XmlNode], text: &str) -> DashHlsResult<()> {
    if !text.is_empty()
        && let Some(current) = stack.last_mut()
    {
        current.text.push_str(&decode_xml_entities(text)?);
    }
    Ok(())
}

fn close_node(stack: &mut Vec<XmlNode>, expected_name: &str) -> DashHlsResult<()> {
    if stack.len() <= 1 {
        return Err(DashHlsError::InvalidMpd(
            "unexpected XML closing tag".to_owned(),
        ));
    }
    let node = stack
        .pop()
        .ok_or_else(|| DashHlsError::InvalidMpd("XML parser stack underflow".to_owned()))?;
    if node.name != expected_name {
        return Err(DashHlsError::InvalidMpd(format!(
            "mismatched XML closing tag: expected {}, got {}",
            node.name, expected_name
        )));
    }
    let parent = stack
        .last_mut()
        .ok_or_else(|| DashHlsError::InvalidMpd("XML parser stack underflow".to_owned()))?;
    parent.children.push(node);
    Ok(())
}

fn find_tag_end(input: &str, tag_start: usize) -> DashHlsResult<usize> {
    let mut quote = None;
    for (offset, &ch) in input.as_bytes()[tag_start + 1..].iter().enumerate() {
        match (quote, ch) {
            (Some(current), next) if current == next => quote = None,
            (None, b'"' | b'\'') => quote = Some(ch),
            (None, b'>') => return Ok(tag_start + 1 + offset),
            _ => {}
        }
    }
    Err(DashHlsError::InvalidMpd("unterminated XML tag".to_owned()))
}

fn parse_start_tag(body: &str) -> DashHlsResult<(&str, XmlAttributes<'_>)> {
    let mut chars = body.char_indices();
    let name_end = chars
        .find_map(|(index, ch)| ch.is_whitespace().then_some(index))
        .unwrap_or(body.len());
    let name = body[..name_end].trim();
    if name.is_empty() {
        return Err(DashHlsError::InvalidMpd(
            "empty XML element name".to_owned(),
        ));
    }
    let attributes = parse_attributes(name, &body[name_end..])?;
    Ok((name, attributes))
}

fn parse_attributes<'a>(name: &str, input: &'a str) -> DashHlsResult<XmlAttributes<'a>> {
    let bytes = input.as_bytes();
    let mut cursor = 0;
    let mut attributes = if local_name(name) == "S" {
        XmlAttributes::Timing([None; 3])
    } else {
        XmlAttributes::Named(HashMap::new())
    };

    while cursor < bytes.len() {
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() {
            break;
        }

        let key_start = cursor;
        while cursor < bytes.len() && !bytes[cursor].is_ascii_whitespace() && bytes[cursor] != b'='
        {
            cursor += 1;
        }
        let key = input[key_start..cursor].trim();
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() || bytes[cursor] != b'=' {
            return Err(DashHlsError::InvalidMpd(format!(
                "missing value for XML attribute {key}"
            )));
        }
        cursor += 1;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if cursor >= bytes.len() {
            return Err(DashHlsError::InvalidMpd(format!(
                "missing value for XML attribute {key}"
            )));
        }

        let value = if matches!(bytes[cursor], b'"' | b'\'') {
            let quote = bytes[cursor];
            cursor += 1;
            let Some((quoted, rest)) = bytes[cursor..].split_once(|&byte| byte == quote) else {
                return Err(DashHlsError::InvalidMpd(format!(
                    "unterminated XML attribute {key}"
                )));
            };
            let value = decode_xml_entities(&input[cursor..cursor + quoted.len()])?;
            cursor = bytes.len() - rest.len();
            value
        } else {
            let value_start = cursor;
            while cursor < bytes.len() && !bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            decode_xml_entities(&input[value_start..cursor])?
        };
        attributes.insert(key, value);
    }

    Ok(attributes)
}

fn decode_xml_entities(input: &str) -> DashHlsResult<Cow<'_, str>> {
    quick_xml::escape::unescape(input)
        .map_err(|error| DashHlsError::InvalidMpd(format!("invalid XML entity: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_attributes_borrow_plain_values_and_decode_entities_before_lookup() {
        let root = parse_xml_document(
            r#"<d:MPD id="raw" x:id="fallback" x:label='A &amp; B'>a&#x26;<!-- split -->b</d:MPD>"#,
        )
        .expect("namespaced XML");
        let node = root.children_named("MPD").next().expect("MPD");
        assert!(matches!(
            &node.attributes,
            XmlAttributes::Named(named) if matches!(named.get("id"), Some(Cow::Borrowed("raw")))
        ));
        assert_eq!(node.attr("id"), Some("raw"));
        assert_eq!(node.attr("label"), Some("A & B"));
        assert_eq!(node.text, "a&b");
        for xml in [r#"<MPD id="&bogus;"/>"#, "<MPD>&bogus;</MPD>"] {
            assert!(matches!(
                parse_xml_document(xml),
                Err(DashHlsError::InvalidMpd(message)) if message.contains("invalid XML entity")
            ));
        }
    }

    #[test]
    fn quoted_attributes_preserve_utf8_and_stop_at_the_matching_quote() {
        let attrs = parse_attributes("S", r#"label="é > 'x'" next='a "b"' empty="" d=42"#)
            .expect("mixed quotes");
        assert_eq!(attrs.get("label"), Some("é > 'x'"));
        assert_eq!(attrs.get("next"), Some(r#"a "b""#));
        assert_eq!(attrs.get("empty"), Some(""));
        assert_eq!(attrs.get("d"), Some("42"));
        assert!(matches!(
            parse_attributes("S", "label='é"),
            Err(DashHlsError::InvalidMpd(message)) if message == "unterminated XML attribute label"
        ));
    }

    #[test]
    fn timeline_fields_keep_namespace_fallback_and_last_exact_value() {
        let root = parse_xml_document(r#"<S r="-1" d="1" d="&#x34;" x:t="3" x:d="5" other="ok"/>"#)
            .expect("timeline node");
        let entry = root.children_named("S").next().expect("entry");
        assert_eq!(entry.attr("t"), Some("3"));
        assert_eq!(entry.attr("d"), Some("4"));
        assert_eq!(entry.attr("r"), Some("-1"));
        assert_eq!(entry.attr("other"), Some("ok"));
    }

    #[test]
    fn parses_static_segment_base_vod_mpd() {
        let mpd = r#"
            <?xml version="1.0"?>
            <MPD type="static" mediaPresentationDuration="PT1M30.5S" minBufferTime="PT1.5S">
              <BaseURL>https://cdn.example.com/root/master.mpd</BaseURL>
              <Period id="p0">
                <AdaptationSet id="v" contentType="video" mimeType="video/mp4">
                  <BaseURL>video/</BaseURL>
                  <Representation id="v1" bandwidth="800000" codecs="avc1.64001f" width="1280" height="720" frameRate="30000/1001">
                    <BaseURL>seg.m4s</BaseURL>
                    <SegmentBase indexRange="1000-1200">
                      <Initialization range="0-999"/>
                    </SegmentBase>
                  </Representation>
                </AdaptationSet>
                <AdaptationSet id="a" mimeType="audio/mp4" lang="ja">
                  <Representation id="a1" bandwidth="128000" codecs="mp4a.40.2" audioSamplingRate="48000">
                    <BaseURL>../audio/main.m4s</BaseURL>
                    <SegmentBase indexRange="800-950">
                      <Initialization range="0-799"/>
                    </SegmentBase>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
        "#;

        let manifest =
            parse_mpd_with_base_uri(mpd, Some("https://origin.example.com/path/manifest.mpd"))
                .expect("valid MPD");

        assert_eq!(manifest.duration_ms, Some(90_500));
        assert_eq!(manifest.min_buffer_time_ms, Some(1_500));
        assert_eq!(manifest.manifest_type, DashManifestType::Static);
        assert_eq!(manifest.periods.len(), 1);
        let video = &manifest.periods[0].adaptation_sets[0];
        assert_eq!(video.kind, DashAdaptationKind::Video);
        assert_eq!(
            video.representations[0].base_url,
            "https://cdn.example.com/root/video/seg.m4s"
        );
        assert_eq!(video.representations[0].width, Some(1280));
        assert_eq!(
            video.representations[0].segment_base,
            Some(DashSegmentBase {
                initialization: ByteRange::new(0, 999),
                index_range: ByteRange::new(1000, 1200),
            })
        );

        let audio = &manifest.periods[0].adaptation_sets[1];
        assert_eq!(audio.kind, DashAdaptationKind::Audio);
        assert_eq!(audio.language.as_deref(), Some("ja"));
        assert_eq!(
            audio.representations[0].base_url,
            "https://cdn.example.com/audio/main.m4s"
        );
    }

    #[test]
    fn rejects_missing_period() {
        let error = parse_mpd("<MPD />").expect_err("missing period should fail");
        assert!(matches!(error, DashHlsError::UnsupportedMpd(_)));
    }

    #[test]
    fn parses_dynamic_mpd_timing_attributes() {
        let manifest = parse_mpd(
            r#"<MPD type="dynamic" minimumUpdatePeriod="PT2S" timeShiftBufferDepth="PT30S"><Period /></MPD>"#,
        )
        .expect("dynamic MPD should parse");

        assert_eq!(manifest.manifest_type, DashManifestType::Dynamic);
        assert_eq!(manifest.minimum_update_period_ms, Some(2_000));
        assert_eq!(manifest.time_shift_buffer_depth_ms, Some(30_000));
    }

    #[test]
    fn rejects_malformed_iso8601_duration_values() {
        for value in [
            "P", "PT", "PT0S", "PT1H2", "PTMS", "P1DT", "P1Y", "P1M", "P1D2D", "PT1S2H",
        ] {
            assert_eq!(parse_iso8601_duration_ms(value), None, "{value}");
        }
        assert_eq!(parse_iso8601_duration_ms("PT1H2M3.5S"), Some(3_723_500));
    }

    // Regression: a malicious/manifest with deeply nested XML elements must not
    // drive the XML parser stack toward unbounded memory or stack overflow.
    // The depth cap fires well before any realistic MPD nesting.
    #[test]
    fn rejects_deeply_nested_xml_elements() {
        let depth = 300; // exceeds MAX_XML_ELEMENT_DEPTH (256)
        let mut input = String::from("<MPD>");
        input.push_str(&"<x>".repeat(depth));
        input.push_str(&"</x>".repeat(depth));
        input.push_str("<Period /></MPD>");
        let error = parse_mpd(&input).expect_err("deep nesting must be rejected");
        assert!(
            matches!(error, DashHlsError::InvalidMpd(_)),
            "expected InvalidMpd, got {error:?}"
        );
    }
}
