use std::{collections::BTreeMap, future::Future, pin::pin, sync::Arc, time::Duration};

use anyhow::{Context, Result, bail, ensure};
use bytes::Bytes;
use reqwest::{
    Client, Response, StatusCode, Url,
    header::{
        ACCEPT_ENCODING, CONTENT_LENGTH, CONTENT_RANGE, HeaderMap, HeaderName, HeaderValue,
        LOCATION, RANGE,
    },
    redirect::Policy,
};
use tokio::runtime::{Builder, Runtime};

const NETWORK_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_REDIRECTS: usize = 10;

pub(super) struct HttpTransport {
    client: Client,
    runtime: Runtime,
}

impl HttpTransport {
    pub(super) fn new() -> Result<Arc<Self>> {
        let runtime = Builder::new_current_thread().enable_all().build()?;
        let client = Client::builder()
            .redirect(Policy::none())
            .connect_timeout(NETWORK_TIMEOUT)
            .read_timeout(NETWORK_TIMEOUT)
            .build()?;
        Ok(Arc::new(Self { client, runtime }))
    }

    fn wait<T>(
        &self,
        cancelled: impl Fn() -> bool,
        future: impl Future<Output = Result<T>>,
    ) -> Result<T> {
        self.runtime.block_on(async {
            let mut future = pin!(future);
            loop {
                ensure!(!cancelled(), "resource request cancelled");
                if let Ok(result) =
                    tokio::time::timeout(Duration::from_millis(50), &mut future).await
                {
                    return result;
                }
            }
        })
    }
}

#[derive(Clone)]
pub(super) struct HttpResource {
    io: Arc<HttpTransport>,
    url: Url,
    headers: HeaderMap,
}

impl HttpResource {
    pub(super) fn new(
        io: Arc<HttpTransport>,
        uri: &str,
        fields: &BTreeMap<String, String>,
    ) -> Result<Self> {
        let url = Url::parse(uri).context("invalid HTTP resource URL")?;
        ensure!(
            matches!(url.scheme(), "http" | "https") && url.has_host(),
            "expected an HTTP(S) resource"
        );
        let mut headers = HeaderMap::new();
        for (name, value) in fields {
            let name =
                HeaderName::from_bytes(name.as_bytes()).context("invalid HTTP header name")?;
            ensure!(
                !matches!(
                    name.as_str(),
                    "host"
                        | "content-length"
                        | "transfer-encoding"
                        | "connection"
                        | "range"
                        | "accept-encoding"
                ),
                "HTTP framing, byte ranges and content encoding are managed by the player"
            );
            let mut value = HeaderValue::from_str(value).context("invalid HTTP header value")?;
            value.set_sensitive(true);
            ensure!(
                headers
                    .try_insert(name, value)
                    .context("too many HTTP header fields")?
                    .is_none(),
                "duplicate HTTP header name"
            );
        }
        Ok(Self { io, url, headers })
    }

    async fn get(&self, offset: Option<u64>) -> Result<Response> {
        let mut url = self.url.clone();
        let mut forward_headers = true;
        for _ in 0..=MAX_REDIRECTS {
            let mut request = self.io.client.get(url.clone());
            if forward_headers {
                request = request.headers(self.headers.clone());
            }
            request = request.header(ACCEPT_ENCODING, "identity");
            if let Some(offset) = offset {
                request = request.header(RANGE, format!("bytes={offset}-"));
            }
            // Errors may contain a signed URL. Keep transport and status diagnostics URL-free.
            let response = request.send().await.map_err(reqwest::Error::without_url)?;
            if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
                return Ok(response);
            }
            let location = response
                .headers()
                .get(LOCATION)
                .context("missing HTTP redirect location")?
                .to_str()?;
            let next = url
                .join(location)
                .context("invalid HTTP redirect location")?;
            ensure!(
                matches!(next.scheme(), "http" | "https")
                    && next.username().is_empty()
                    && next.password().is_none(),
                "invalid HTTP redirect destination"
            );
            forward_headers &= url.origin() == next.origin();
            url = next;
        }
        bail!("too many HTTP redirects")
    }

    pub(super) fn subtitle(&self, limit: usize, cancelled: impl Fn() -> bool) -> Result<Vec<u8>> {
        self.io.wait(cancelled, async {
            let mut response = self.get(None).await?;
            ensure!(
                response.status().is_success(),
                "subtitle HTTP status {}",
                response.status().as_u16()
            );
            let mut bytes = Vec::new();
            while let Some(chunk) = response
                .chunk()
                .await
                .map_err(reqwest::Error::without_url)?
            {
                ensure!(
                    chunk.len() <= limit - bytes.len(),
                    "external subtitle exceeds the size limit"
                );
                bytes.extend_from_slice(&chunk);
            }
            Ok(bytes)
        })
    }
}

/// A progressive GET stays open during sequential playback. A seek replaces it
/// with a range request only when the origin has demonstrated byte-range support.
pub(super) struct HttpStream {
    source: HttpResource,
    response: Option<Response>,
    chunk: Bytes,
    position: u64,
    end: Option<u64>,
    pub(super) size: Option<u64>,
    pub(super) seekable: bool,
}

impl HttpStream {
    pub(super) fn open(source: HttpResource, cancelled: impl Fn() -> bool) -> Result<Self> {
        let mut stream = Self {
            source,
            response: None,
            chunk: Bytes::new(),
            position: 0,
            end: None,
            size: None,
            seekable: false,
        };
        stream.request(0, cancelled)?;
        Ok(stream)
    }

    fn request(&mut self, offset: u64, cancelled: impl Fn() -> bool) -> Result<()> {
        let response = self
            .source
            .io
            .wait(cancelled, self.source.get(Some(offset)))?;
        let content_length = response
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|n| n.to_str().ok()?.parse::<u64>().ok());
        let (size, end, seekable) = match response.status() {
            StatusCode::OK if offset == 0 => (content_length, content_length, false),
            StatusCode::PARTIAL_CONTENT => {
                let range = response
                    .headers()
                    .get(CONTENT_RANGE)
                    .and_then(|r| r.to_str().ok())
                    .context("missing Content-Range")?;
                let (bounds, total) = range
                    .strip_prefix("bytes ")
                    .and_then(|r| r.split_once('/'))
                    .context("invalid Content-Range")?;
                let (first, last) = bounds.split_once('-').context("invalid byte range")?;
                let first: u64 = first.parse()?;
                let last: u64 = last.parse()?;
                let end = last.checked_add(1).context("invalid range end")?;
                let size = if total == "*" {
                    None
                } else {
                    Some(total.parse::<u64>()?)
                };
                ensure!(
                    first == offset
                        && last >= first
                        && size.is_none_or(|len| end <= len)
                        && content_length.is_none_or(|len| len == end - first),
                    "server returned an inconsistent byte range"
                );
                (size, Some(end), true)
            }
            StatusCode::RANGE_NOT_SATISFIABLE
                if offset > 0
                    && self.size.is_none()
                    && response
                        .headers()
                        .get(CONTENT_RANGE)
                        .and_then(|r| r.to_str().ok())
                        .and_then(|r| r.strip_prefix("bytes */"))
                        .and_then(|r| r.parse().ok())
                        == Some(offset) =>
            {
                self.size = Some(offset);
                self.response = None;
                self.chunk = Bytes::new();
                self.position = offset;
                return Ok(());
            }
            status => bail!(
                "media HTTP status {} for requested byte range",
                status.as_u16()
            ),
        };
        ensure!(
            self.size
                .zip(size)
                .is_none_or(|(previous, new)| previous == new),
            "media size changed during playback"
        );
        self.response = Some(response);
        self.size = size.or(self.size);
        self.end = end;
        self.seekable = seekable;
        self.position = offset;
        self.chunk = Bytes::new();
        Ok(())
    }

    pub(super) fn seek(&mut self, offset: u64, cancelled: impl Fn() -> bool) -> Result<()> {
        ensure!(
            self.size.is_none_or(|len| offset <= len),
            "seek past end of media"
        );
        if Some(offset) == self.size {
            self.position = offset;
            self.response = None;
            self.chunk = Bytes::new();
        } else if offset != self.position {
            self.request(offset, cancelled)?;
        }
        Ok(())
    }

    pub(super) fn read(&mut self, dest: &mut [u8], cancelled: impl Fn() -> bool) -> Result<usize> {
        while self.chunk.is_empty() {
            if self.size == Some(self.position) || self.response.is_none() {
                return Ok(0);
            }
            let response = self.response.as_mut().context("missing HTTP response")?;
            let next = self.source.io.wait(&cancelled, async {
                Ok(response
                    .chunk()
                    .await
                    .map_err(reqwest::Error::without_url)?)
            })?;
            if let Some(chunk) = next {
                ensure!(
                    self.end
                        .is_none_or(|end| chunk.len() as u64 <= end.saturating_sub(self.position)),
                    "media exceeded its byte range"
                );
                self.chunk = chunk;
            } else if self.seekable && self.end == Some(self.position) {
                self.request(self.position, &cancelled)?;
            } else {
                ensure!(
                    self.end.is_none_or(|end| end == self.position),
                    "incomplete media response"
                );
                self.response = None;
            }
        }
        let n = dest.len().min(self.chunk.len());
        dest[..n].copy_from_slice(&self.chunk.split_to(n));
        self.position += n as u64;
        Ok(n)
    }
}
