use crate::exception::{IdmException, NetworkException, Result};
use crate::services::{NetworkServiceTrait, RemoteCapabilities};
use bytes::Bytes;
use futures::Stream;
use reqwest::header::{HeaderMap, ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE, ETAG, LAST_MODIFIED, RANGE, USER_AGENT};
use reqwest::Client;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;
use tracing::{debug, info};
use url::Url;
use crate::services::*;

const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36 1IDM/1.0";

#[derive(Clone)]
pub struct NetworkServiceImpl {
    client: Client,
    user_agent: String,
    /// (site, username, password) for HTTP sign-in.
    logins: std::sync::Arc<Vec<(crate::config::SiteLogin, String)>>,
}

impl NetworkServiceImpl {
    /// A client configured from the saved settings (proxy, user agent, site logins).
    pub fn new() -> Result<Self> {
        let settings = crate::config::Config::load().get();
        Self::with_settings(&settings)
    }

    pub fn with_settings(settings: &crate::config::Settings) -> Result<Self> {
        use crate::constants::ProxyMode;
        let to_err = |e: reqwest::Error| IdmException::Network(NetworkException::ConnectionFailed(e.to_string()));
        let mut builder = Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .pool_idle_timeout(Duration::from_secs(90))
            .pool_max_idle_per_host(16)
            .tcp_nodelay(true);

        let p = &settings.proxy;
        builder = match p.mode {
            ProxyMode::None => builder.no_proxy(),
            // reqwest reads HTTP_PROXY / HTTPS_PROXY / ALL_PROXY / NO_PROXY by default.
            ProxyMode::System => builder,
            ProxyMode::Http | ProxyMode::Socks5 => {
                let scheme = if p.mode == ProxyMode::Http { "http" } else { "socks5h" };
                let mut proxy = reqwest::Proxy::all(format!("{}://{}:{}", scheme, p.host.trim(), p.port)).map_err(to_err)?;
                if !p.username.is_empty() {
                    let pw = SecretServiceImpl.get(crate::config::SECRET_PROXY, &p.username).unwrap_or_default();
                    proxy = proxy.basic_auth(&p.username, &pw);
                }
                let bypass = p.bypass.replace([' ', ';'], ",");
                proxy = proxy.no_proxy(reqwest::NoProxy::from_string(&bypass));
                builder.proxy(proxy)
            }
        };

        let user_agent = if settings.user_agent.trim().is_empty() {
            DEFAULT_USER_AGENT.to_string()
        } else {
            settings.user_agent.trim().to_string()
        };
        let logins = settings
            .site_logins
            .iter()
            .filter(|l| !l.site.trim().is_empty())
            .map(|l| {
                let pw = SecretServiceImpl.get(crate::config::SECRET_SITE_LOGIN, &l.site).unwrap_or_default();
                (l.clone(), pw)
            })
            .collect();

        Ok(Self { client: builder.build().map_err(to_err)?, user_agent, logins: std::sync::Arc::new(logins) })
    }

    /// GET / HEAD with the user agent and, if a saved login matches the host, sign-in.
    fn request(&self, method: reqwest::Method, url: &str) -> reqwest::RequestBuilder {
        let mut rb = self.client.request(method, url).header(USER_AGENT, &self.user_agent);
        if let Some(host) = Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)) {
            if let Some((login, pw)) = self.logins.iter().find(|(l, _)| l.matches(&host)) {
                rb = rb.basic_auth(&login.username, Some(pw));
            }
        }
        rb
    }

    fn get(&self, url: &str) -> reqwest::RequestBuilder {
        self.request(reqwest::Method::GET, url)
    }

    fn head(&self, url: &str) -> reqwest::RequestBuilder {
        self.request(reqwest::Method::HEAD, url)
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    pub fn extract_filename_from_url(url_str: &str) -> String {
        if let Ok(parsed) = Url::parse(url_str) {
            if let Some(mut segments) = parsed.path_segments() {
                if let Some(last) = segments.next_back() {
                    let decoded = urlencoding::decode(last).unwrap_or_else(|_| last.into());
                    let trimmed = decoded.trim();
                    if !trimmed.is_empty() {
                        return trimmed.to_string();
                    }
                }
            }
        }
        "download.dat".to_string()
    }

    fn extract_filename_from_disposition(disposition: &str) -> Option<String> {
        for part in disposition.split(';') {
            let trimmed = part.trim();
            if trimmed.to_lowercase().starts_with("filename*=") {
                if let Some(val) = trimmed.split('=').nth(1) {
                    let clean = val.trim_matches('"').trim_matches('\'');
                    if let Some(utf_part) = clean.split("''").nth(1) {
                        return urlencoding::decode(utf_part).ok().map(|s| s.into_owned());
                    }
                    return Some(clean.to_string());
                }
            } else if trimmed.to_lowercase().starts_with("filename=") {
                if let Some(val) = trimmed.split('=').nth(1) {
                    let clean = val.trim().trim_matches('"').trim_matches('\'');
                    return Some(clean.to_string());
                }
            }
        }
        None
    }

    /// GET a small document (e.g. a playlist) as text; 4xx/5xx are errors.
    pub async fn fetch_text(&self, url: &str) -> Result<String> {
        let bytes = self.fetch_bytes(url).await?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// GET a whole response body (e.g. one stream segment); 4xx/5xx are errors.
    pub async fn fetch_bytes(&self, url: &str) -> Result<Bytes> {
        let resp = self
            .get(url)
            .send()
            .await
            .map_err(|e| IdmException::Network(NetworkException::ConnectionFailed(e.to_string())))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(IdmException::Network(NetworkException::HttpStatus {
                code: status.as_u16(),
                message: status.canonical_reason().unwrap_or("").to_string(),
            }));
        }
        resp.bytes()
            .await
            .map_err(|e| IdmException::Network(NetworkException::TransferInterrupted(e.to_string())))
    }

    pub async fn probe(&self, url: &str) -> Result<RemoteCapabilities> {
        info!("Probing capabilities for URL: {}", url);

        let headers = HeaderMap::new();

        // 1. Try HEAD request
        let head_res = self
            .head(url)
            .headers(headers.clone())
            .send()
            .await;

        match head_res {
            Ok(resp) if resp.status().is_success() => {
                let final_url = resp.url().to_string();
                let headers_ref = resp.headers();

                let content_length = headers_ref
                    .get(CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok());

                let accepts_ranges = headers_ref
                    .get(ACCEPT_RANGES)
                    .and_then(|v| v.to_str().ok())
                    .map(|v| v.to_lowercase() == "bytes")
                    .unwrap_or(false);

                let etag = headers_ref
                    .get(ETAG)
                    .and_then(|v| v.to_str().ok())
                    .map(|v| v.to_string());

                let last_modified = headers_ref
                    .get(LAST_MODIFIED)
                    .and_then(|v| v.to_str().ok())
                    .map(|v| v.to_string());

                let content_type = headers_ref
                    .get(CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .map(|v| v.to_string());

                let suggested_filename = headers_ref
                    .get(CONTENT_DISPOSITION)
                    .and_then(|v| v.to_str().ok())
                    .and_then(Self::extract_filename_from_disposition)
                    .or_else(|| Some(Self::extract_filename_from_url(&final_url)));

                let range_verified = if !accepts_ranges && content_length.is_some() {
                    self.verify_range_support(url).await
                } else {
                    accepts_ranges
                };

                let is_resumable = range_verified && (etag.is_some() || last_modified.is_some() || content_length.is_some());

                debug!("Probe succeeded via HEAD: len={:?}, ranges={}", content_length, range_verified);

                return Ok(RemoteCapabilities {
                    content_length,
                    accepts_ranges: range_verified,
                    etag,
                    last_modified,
                    content_type,
                    suggested_filename,
                    final_url,
                    is_resumable,
                });
            }
            _ => {}
        }

        // 2. Fallback to GET range=0-0 probe
        debug!("HEAD probe failed/unsupported; executing GET byte-range probe");
        let range_probe = self
            .get(url)
            .headers(headers)
            .header(RANGE, "bytes=0-0")
            .send()
            .await
            .map_err(|e| IdmException::Network(NetworkException::ConnectionFailed(e.to_string())))?;

        let final_url = range_probe.url().to_string();
        let status = range_probe.status();
        // A missing or failing address is an error, not a file of unknown size
        // (416 is what an empty file answers to bytes=0-0).
        if (status.is_client_error() || status.is_server_error()) && status != reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
            return Err(IdmException::Network(NetworkException::HttpStatus {
                code: status.as_u16(),
                message: status.canonical_reason().unwrap_or("").to_string(),
            }));
        }
        let headers_ref = range_probe.headers();

        let accepts_ranges = status == reqwest::StatusCode::PARTIAL_CONTENT;

        let content_length = if accepts_ranges {
            headers_ref
                .get("content-range")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.split('/').nth(1))
                .and_then(|v| v.parse::<u64>().ok())
        } else {
            headers_ref
                .get(CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
        };

        let etag = headers_ref
            .get(ETAG)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.to_string());

        let last_modified = headers_ref
            .get(LAST_MODIFIED)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.to_string());

        let content_type = headers_ref
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.to_string());

        let suggested_filename = headers_ref
            .get(CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .and_then(Self::extract_filename_from_disposition)
            .or_else(|| Some(Self::extract_filename_from_url(&final_url)));

        Ok(RemoteCapabilities {
            content_length,
            accepts_ranges,
            etag,
            last_modified,
            content_type,
            suggested_filename,
            final_url,
            is_resumable: accepts_ranges,
        })
    }

    async fn verify_range_support(&self, url: &str) -> bool {
        let res = self
            .get(url)
            .header(RANGE, "bytes=0-0")
            .send()
            .await;

        match res {
            Ok(resp) => resp.status() == reqwest::StatusCode::PARTIAL_CONTENT,
            Err(_) => false,
        }
    }

    pub async fn stream_range(
        &self,
        url: &str,
        start: u64,
        end: u64,
    ) -> Result<impl Stream<Item = Result<Bytes>>> {
        let range_header = format!("bytes={}-{}", start, end);
        let resp = self
            .get(url)
            .header(RANGE, range_header)
            .send()
            .await
            .map_err(|e| IdmException::Network(NetworkException::ConnectionFailed(e.to_string())))?;

        // A ranged write is only safe when the server answers 206 with exactly the bytes
        // we asked for. A 200 means it ignored Range and is sending the whole file.
        if resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            return Err(http_error_or(resp.status(), || {
                IdmException::Network(NetworkException::RangeNotSupported(format!(
                    "server answered {} to a range request",
                    resp.status()
                )))
            }));
        }
        check_content_range(&resp, start, Some(end))?;

        let stream = resp.bytes_stream();
        Ok(futures::StreamExt::map(stream, |res| {
            res.map_err(|e| IdmException::Network(NetworkException::TransferInterrupted(e.to_string())))
        }))
    }

    pub async fn stream_full(
        &self,
        url: &str,
        resume_offset: u64,
    ) -> Result<(Option<u64>, impl Stream<Item = Result<Bytes>>)> {
        let mut req = self.get(url);
        if resume_offset > 0 {
            req = req.header(RANGE, format!("bytes={}-", resume_offset));
        }

        let resp = req
            .send()
            .await
            .map_err(|e| IdmException::Network(NetworkException::ConnectionFailed(e.to_string())))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(http_error_or(status, || {
                IdmException::Network(NetworkException::HttpStatus {
                    code: status.as_u16(),
                    message: status.canonical_reason().unwrap_or("").to_string(),
                })
            }));
        }
        if resume_offset > 0 {
            // 200 = the server ignored the resume offset; appending would corrupt the file.
            if status != reqwest::StatusCode::PARTIAL_CONTENT {
                return Err(IdmException::Network(NetworkException::RangeNotSupported(
                    "server ignored the resume offset".into(),
                )));
            }
            check_content_range(&resp, resume_offset, None)?;
        }
        let content_len = resp.content_length();
        let stream = resp.bytes_stream();
        Ok((
            content_len,
            futures::StreamExt::map(stream, |res| {
                res.map_err(|e| IdmException::Network(NetworkException::TransferInterrupted(e.to_string())))
            }),
        ))
    }
}

/// Turns 4xx/5xx into an HttpStatus error; anything else uses `otherwise`.
fn http_error_or(status: reqwest::StatusCode, otherwise: impl FnOnce() -> IdmException) -> IdmException {
    if status.is_client_error() || status.is_server_error() {
        IdmException::Network(NetworkException::HttpStatus {
            code: status.as_u16(),
            message: status.canonical_reason().unwrap_or("").to_string(),
        })
    } else {
        otherwise()
    }
}

/// Checks `Content-Range: bytes <start>-<end>/<total>` against what was requested.
/// `end` = None accepts any end (open-ended resume request).
fn check_content_range(resp: &reqwest::Response, start: u64, end: Option<u64>) -> Result<()> {
    let header = resp
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let parsed = parse_content_range(&header);
    let ok = match (parsed, end) {
        (Some((s, _)), None) => s == start,
        (Some((s, e)), Some(want_end)) => s == start && e == want_end,
        (None, _) => false,
    };
    if ok {
        Ok(())
    } else {
        Err(IdmException::Network(NetworkException::InvalidContentRange {
            expected: match end {
                Some(e) => format!("bytes {}-{}", start, e),
                None => format!("bytes {}-", start),
            },
            received: if header.is_empty() { "(none)".into() } else { header },
        }))
    }
}

/// "bytes 100-199/1000" -> Some((100, 199)).
pub(crate) fn parse_content_range(v: &str) -> Option<(u64, u64)> {
    let rest = v.trim().strip_prefix("bytes")?.trim_start();
    let range = rest.split('/').next()?;
    let (a, b) = range.split_once('-')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

#[cfg(test)]
mod range_tests {
    use super::parse_content_range;

    #[test]
    fn parses_content_range() {
        assert_eq!(parse_content_range("bytes 100-199/1000"), Some((100, 199)));
        assert_eq!(parse_content_range("bytes 0-0/*"), Some((0, 0)));
        assert_eq!(parse_content_range("bytes */1000"), None);
        assert_eq!(parse_content_range(""), None);
    }
}

impl NetworkServiceTrait for NetworkServiceImpl {
    fn probe<'a>(&'a self, url: &'a str) -> Pin<Box<dyn Future<Output = Result<RemoteCapabilities>> + Send + 'a>> {
        Box::pin(self.probe(url))
    }
}
