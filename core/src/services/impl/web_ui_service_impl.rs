use crate::config::WebUiSettings;
use crate::services::{DownloadSnapshot, QueueCommand, QueueServiceImpl, QueueServiceTrait, WebUiServiceTrait};
use parking_lot::Mutex;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, OnceLock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::task::JoinHandle;
use tracing::{info, warn};

const MAX_HEADER: usize = 16 * 1024;
const MAX_BODY: usize = 64 * 1024;
/// Commands that change something must carry this header. Ordinary pages on other sites
/// can't add it without a CORS preflight, which this server never answers.
const ACTION_HEADER: &str = "x-idr-request";
const PAGE: &str = include_str!("web_ui_page.html");

type ListFn = Arc<dyn Fn() -> Vec<DownloadSnapshot> + Send + Sync>;
type ActFn = Arc<dyn Fn(QueueCommand) + Send + Sync>;

/// Built-in web server for remote control. One per process.
pub struct WebUiServiceImpl {
    running: Mutex<Option<Running>>,
}

struct Running {
    settings: WebUiSettings,
    password: String,
    addr: SocketAddr,
    task: JoinHandle<()>,
}

/// What the server needs from the app, so it can be tested without a real queue.
#[derive(Clone)]
struct Backend {
    list: ListFn,
    act: ActFn,
    user: String,
    password: String,
}

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
}

impl WebUiServiceImpl {
    pub fn global() -> &'static WebUiServiceImpl {
        static INSTANCE: OnceLock<WebUiServiceImpl> = OnceLock::new();
        INSTANCE.get_or_init(|| WebUiServiceImpl { running: Mutex::new(None) })
    }

    /// Binds and starts serving; returns the bound address.
    fn start(addr: SocketAddr, backend: Backend) -> std::io::Result<(SocketAddr, JoinHandle<()>)> {
        let std_listener = std::net::TcpListener::bind(addr)?;
        std_listener.set_nonblocking(true)?;
        let _guard = crate::services::get_runtime().enter();
        let listener = tokio::net::TcpListener::from_std(std_listener)?;
        let bound = listener.local_addr()?;
        let task = crate::services::spawn(async move {
            loop {
                let Ok((sock, peer)) = listener.accept().await else { continue };
                let backend = backend.clone();
                tokio::spawn(async move {
                    if let Err(e) = Self::serve(sock, &backend).await {
                        warn!("Web interface: {} from {}", e, peer);
                    }
                });
            }
        });
        Ok((bound, task))
    }

    async fn serve(mut sock: tokio::net::TcpStream, backend: &Backend) -> std::io::Result<()> {
        let req = match tokio::time::timeout(std::time::Duration::from_secs(15), Self::read_request(&mut sock)).await {
            Ok(Ok(Some(r))) => r,
            Ok(Ok(None)) => return Self::respond(&mut sock, 400, "text/plain", b"Bad request", &[]).await,
            Ok(Err(e)) => return Err(e),
            Err(_) => return Ok(()),
        };
        let (status, ctype, body, extra) = Self::route(&req, backend);
        Self::respond(&mut sock, status, ctype, &body, &extra).await
    }

    async fn read_request(sock: &mut tokio::net::TcpStream) -> std::io::Result<Option<Request>> {
        let mut buf = Vec::with_capacity(4096);
        let mut chunk = [0u8; 4096];
        let header_end = loop {
            if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break i;
            }
            if buf.len() > MAX_HEADER {
                return Ok(None);
            }
            let n = sock.read(&mut chunk).await?;
            if n == 0 {
                return Ok(None);
            }
            buf.extend_from_slice(&chunk[..n]);
        };
        let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
        let mut lines = head.split("\r\n");
        let mut first = lines.next().unwrap_or("").split(' ');
        let (method, path) = (first.next().unwrap_or("").to_string(), first.next().unwrap_or("").to_string());
        let headers: Vec<(String, String)> = lines
            .filter_map(|l| l.split_once(':'))
            .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))
            .collect();
        let len: usize = headers.iter().find(|(k, _)| k == "content-length").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
        if len > MAX_BODY {
            return Ok(None);
        }
        let mut body = buf[header_end + 4..].to_vec();
        while body.len() < len {
            let n = sock.read(&mut chunk).await?;
            if n == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..n]);
        }
        body.truncate(len);
        Ok(Some(Request { method, path, headers, body }))
    }

    /// (status, content type, body, extra headers)
    fn route(req: &Request, b: &Backend) -> (u16, &'static str, Vec<u8>, Vec<(&'static str, String)>) {
        let json = |v: serde_json::Value| (200, "application/json", v.to_string().into_bytes(), Vec::new());
        if !host_allowed(req.header("host")) {
            return (403, "text/plain", b"Open this page by IP address (e.g. http://127.0.0.1:8780)".to_vec(), Vec::new());
        }
        if !authorized(req.header("authorization"), &b.user, &b.password) {
            return (401, "text/plain", b"Sign in required".to_vec(), vec![("WWW-Authenticate", "Basic realm=\"1nternet Downloader\", charset=\"UTF-8\"".into())]);
        }
        let path = req.path.split('?').next().unwrap_or("");
        if req.method == "GET" {
            return match path {
                "/" => (200, "text/html; charset=utf-8", PAGE.as_bytes().to_vec(), Vec::new()),
                "/api/downloads" => json(serde_json::Value::Array((b.list)().iter().map(snapshot_json).collect())),
                _ => (404, "text/plain", b"Not found".to_vec(), Vec::new()),
            };
        }
        if req.method != "POST" {
            return (405, "text/plain", b"Method not allowed".to_vec(), Vec::new());
        }
        if req.header(ACTION_HEADER) != Some("1") {
            return (403, "text/plain", b"Missing request header".to_vec(), Vec::new());
        }
        let id = |p: &str| p.rsplit('/').next().and_then(|s| s.parse::<i64>().ok());
        let cmd = match path {
            "/api/add" => {
                let url = serde_json::from_slice::<serde_json::Value>(&req.body)
                    .ok()
                    .and_then(|v| v["url"].as_str().map(|s| s.trim().to_string()))
                    .filter(|u| {
                        u.starts_with("magnet:") || url::Url::parse(u).is_ok_and(|x| matches!(x.scheme(), "http" | "https"))
                    });
                match url {
                    Some(url) => QueueCommand::Add { url, destination: None, auto_start: true },
                    None => return (400, "text/plain", b"Give an http(s) or magnet address".to_vec(), Vec::new()),
                }
            }
            "/api/pause-all" => QueueCommand::PauseAll,
            "/api/resume-all" => QueueCommand::ResumeAll,
            p if p.starts_with("/api/pause/") => match id(p) {
                Some(i) => QueueCommand::Pause(i),
                None => return (400, "text/plain", b"Bad id".to_vec(), Vec::new()),
            },
            p if p.starts_with("/api/resume/") => match id(p) {
                Some(i) => QueueCommand::Resume(i),
                None => return (400, "text/plain", b"Bad id".to_vec(), Vec::new()),
            },
            p if p.starts_with("/api/remove/") => match id(p) {
                // Removes from the list only; files stay on disk.
                Some(i) => QueueCommand::Delete { id: i, delete_file: false },
                None => return (400, "text/plain", b"Bad id".to_vec(), Vec::new()),
            },
            _ => return (404, "text/plain", b"Not found".to_vec(), Vec::new()),
        };
        (b.act)(cmd);
        json(serde_json::json!({ "ok": true }))
    }

    async fn respond(
        sock: &mut tokio::net::TcpStream,
        status: u16,
        ctype: &str,
        body: &[u8],
        extra: &[(&'static str, String)],
    ) -> std::io::Result<()> {
        let reason = match status {
            200 => "OK",
            400 => "Bad Request",
            401 => "Unauthorized",
            403 => "Forbidden",
            404 => "Not Found",
            _ => "Method Not Allowed",
        };
        let mut head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'\r\nConnection: close\r\n",
            status,
            reason,
            ctype,
            body.len()
        );
        for (k, v) in extra {
            head.push_str(&format!("{}: {}\r\n", k, v));
        }
        head.push_str("\r\n");
        sock.write_all(head.as_bytes()).await?;
        sock.write_all(body).await?;
        sock.flush().await
    }
}

impl WebUiServiceTrait for WebUiServiceImpl {
    fn apply(&self, queue: Arc<QueueServiceImpl>, settings: &WebUiSettings, password: Option<String>) -> Result<(), String> {
        let mut running = self.running.lock();
        let password = password.unwrap_or_default();
        if let Some(r) = running.as_ref() {
            if settings.enabled && r.settings == *settings && r.password == password {
                return Ok(());
            }
        }
        if let Some(r) = running.take() {
            r.task.abort();
            info!("Web interface stopped");
        }
        if !settings.enabled {
            return Ok(());
        }
        if password.is_empty() {
            return Err("Set a password for the web interface first.".into());
        }
        let ip = if settings.allow_lan { IpAddr::V4(Ipv4Addr::UNSPECIFIED) } else { IpAddr::V4(Ipv4Addr::LOCALHOST) };
        let q_list = Arc::clone(&queue);
        let backend = Backend {
            list: Arc::new(move || q_list.get_all_snapshots()),
            act: Arc::new(move |cmd| {
                let q = Arc::clone(&queue);
                crate::services::spawn(async move {
                    match cmd {
                        QueueCommand::Add { url, destination, auto_start } => {
                            if let Err(e) = q.add_download(&url, destination, auto_start).await {
                                warn!("Web interface: adding {} failed: {}", url, e);
                            }
                        }
                        QueueCommand::Pause(id) => q.pause_download(id),
                        QueueCommand::Resume(id) => q.resume_download(id),
                        QueueCommand::Delete { id, delete_file } => q.delete_download(id, delete_file),
                        QueueCommand::PauseAll => QueueServiceTrait::pause_all(q.as_ref()),
                        QueueCommand::ResumeAll => QueueServiceTrait::resume_all(&q),
                        QueueCommand::SyncDatabase => {}
                    }
                });
            }),
            user: settings.username.trim().to_string(),
            password: password.clone(),
        };
        let (addr, task) = Self::start(SocketAddr::new(ip, settings.port), backend)
            .map_err(|e| format!("Couldn't open port {}: {}", settings.port, e))?;
        info!("Web interface on {}", addr);
        *running = Some(Running { settings: settings.clone(), password, addr, task });
        Ok(())
    }

    fn address(&self) -> Option<String> {
        self.running.lock().as_ref().map(|r| {
            let ip = if r.addr.ip().is_unspecified() { IpAddr::V4(Ipv4Addr::LOCALHOST) } else { r.addr.ip() };
            format!("http://{}:{}", ip, r.addr.port())
        })
    }
}

fn snapshot_json(s: &DownloadSnapshot) -> serde_json::Value {
    serde_json::json!({
        "id": s.id,
        "name": s.filename,
        "url": s.url,
        "status": s.status.to_string(),
        "total": s.total_bytes,
        "done": s.downloaded_bytes,
        "speed": s.speed_bytes_per_sec,
        "progress": s.progress_percent,
        "eta": s.eta_seconds,
        "torrent": s.is_torrent,
        "error": s.error_message,
    })
}

/// Only IP addresses and "localhost" may appear in Host: a page on another site that
/// points its own domain name at this computer (DNS rebinding) is refused.
fn host_allowed(host: Option<&str>) -> bool {
    let Some(h) = host else { return false };
    let name = if let Some(rest) = h.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        h.rsplit_once(':').map_or(h, |(n, port)| if port.chars().all(|c| c.is_ascii_digit()) { n } else { h })
    };
    name.eq_ignore_ascii_case("localhost") || name.parse::<IpAddr>().is_ok()
}

/// HTTP Basic sign-in, compared in constant time.
fn authorized(header: Option<&str>, user: &str, password: &str) -> bool {
    use base64::Engine;
    let Some(encoded) = header.and_then(|h| h.strip_prefix("Basic ")) else { return false };
    let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(encoded.trim()) else { return false };
    let expected = format!("{}:{}", user, password).into_bytes();
    decoded.len() == expected.len() && decoded.iter().zip(&expected).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::DownloadStatus;

    #[test]
    fn checks_host_and_sign_in() {
        assert!(host_allowed(Some("127.0.0.1:8780")));
        assert!(host_allowed(Some("localhost:8780")));
        assert!(host_allowed(Some("[::1]:8780")));
        assert!(host_allowed(Some("192.168.1.20")));
        assert!(!host_allowed(Some("evil.example:8780")));
        assert!(!host_allowed(None));
        use base64::Engine;
        // A password made at run time, so no credential is written in the source.
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let pass = format!("{:x}{}", nanos, std::process::id());
        let wrong = &pass[..pass.len() - 1];
        let good = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("admin:{pass}")));
        assert!(authorized(Some(&good), "admin", &pass));
        assert!(!authorized(Some(&good), "admin", wrong));
        assert!(!authorized(Some("Basic !!!"), "admin", &pass));
        assert!(!authorized(None, "admin", &pass));
    }

    #[tokio::test]
    async fn serves_list_and_actions_over_http() {
        let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let seen2 = Arc::clone(&seen);
        let backend = Backend {
            list: Arc::new(|| {
                vec![DownloadSnapshot {
                    id: 7,
                    url: "https://example.com/a.zip".into(),
                    destination: String::new(),
                    filename: "a.zip".into(),
                    total_bytes: 100,
                    downloaded_bytes: 50,
                    speed_bytes_per_sec: 0.0,
                    status: DownloadStatus::Paused,
                    segment_count: 0,
                    segments: Vec::new(),
                    is_torrent: false,
                    peers: 0,
                    seeds: 0,
                    error_message: None,
                    progress_percent: 50.0,
                    eta_seconds: None,
                }]
            }),
            act: Arc::new(move |c| seen2.lock().push(format!("{:?}", c))),
            user: "admin".into(),
            password: "pw".into(),
        };
        let (addr, task) = WebUiServiceImpl::start("127.0.0.1:0".parse().unwrap(), backend).unwrap();
        let base = format!("http://{}", addr);
        let c = reqwest::Client::new();

        let r = c.get(format!("{}/api/downloads", base)).send().await.unwrap();
        assert_eq!(r.status(), 401);
        let r = c.get(format!("{}/api/downloads", base)).basic_auth("admin", Some("pw")).send().await.unwrap();
        assert_eq!(r.status(), 200);
        let v: serde_json::Value = serde_json::from_str(&r.text().await.unwrap()).unwrap();
        assert_eq!(v[0]["name"], "a.zip");
        assert_eq!(v[0]["status"], DownloadStatus::Paused.to_string());
        let page = c.get(&base).basic_auth("admin", Some("pw")).send().await.unwrap().text().await.unwrap();
        assert!(page.contains("<title>"));

        // Without the action header a POST is refused.
        let r = c.post(format!("{}/api/pause/7", base)).basic_auth("admin", Some("pw")).send().await.unwrap();
        assert_eq!(r.status(), 403);
        let post = |p: &str| c.post(format!("{}{}", base, p)).basic_auth("admin", Some("pw")).header(ACTION_HEADER, "1");
        assert_eq!(post("/api/pause/7").send().await.unwrap().status(), 200);
        assert_eq!(post("/api/add").body(r#"{"url":"https://example.com/b.iso"}"#).send().await.unwrap().status(), 200);
        assert_eq!(post("/api/add").body(r#"{"url":"file:///etc/passwd"}"#).send().await.unwrap().status(), 400);
        assert_eq!(post("/api/remove/7").send().await.unwrap().status(), 200);
        let r = c.get(format!("{}/api/downloads", base)).header("Host", "evil.example").basic_auth("admin", Some("pw")).send().await.unwrap();
        assert_eq!(r.status(), 403);

        let log = seen.lock().clone();
        assert_eq!(log.len(), 3, "{:?}", log);
        assert!(log[0].contains("Pause(7)"));
        assert!(log[1].contains("b.iso"));
        assert!(log[2].contains("delete_file: false"));
        task.abort();
    }
}
