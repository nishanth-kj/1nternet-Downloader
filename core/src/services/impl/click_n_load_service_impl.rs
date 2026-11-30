use crate::services::ClickNLoadServiceTrait;
use aes::cipher::{BlockDecryptMut, KeyIvInit};
use parking_lot::Mutex;
use std::sync::OnceLock;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::task::JoinHandle;
use tracing::{info, warn};

const PORT: u16 = 9666;
type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;

/// The Click'n'Load listener. One per process.
pub struct ClickNLoadServiceImpl {
    task: Mutex<Option<JoinHandle<()>>>,
    inbox: Mutex<Vec<String>>,
}

impl ClickNLoadServiceImpl {
    pub fn global() -> &'static ClickNLoadServiceImpl {
        static INSTANCE: OnceLock<ClickNLoadServiceImpl> = OnceLock::new();
        INSTANCE.get_or_init(|| ClickNLoadServiceImpl { task: Mutex::new(None), inbox: Mutex::new(Vec::new()) })
    }

    async fn serve(mut sock: tokio::net::TcpStream) {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 8192];
        // Read the request (headers + body, up to 1 MB).
        loop {
            let Ok(Ok(n)) = tokio::time::timeout(std::time::Duration::from_secs(10), sock.read(&mut chunk)).await else { return };
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if let Some(h) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&buf[..h]).to_lowercase();
                let len: usize = head
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse().unwrap_or(0)))
                    .unwrap_or(0);
                if buf.len() >= h + 4 + len || buf.len() > 1 << 20 {
                    break;
                }
            }
        }
        let text = String::from_utf8_lossy(&buf).to_string();
        let first = text.lines().next().unwrap_or("").to_string();
        let path = first.split(' ').nth(1).unwrap_or("").to_string();
        let body = text.split_once("\r\n\r\n").map(|(_, b)| b.to_string()).unwrap_or_default();
        let form = parse_form(&body);
        let me = Self::global();
        let reply = match path.split('?').next().unwrap_or("") {
            // Pages check for a running downloader before showing the button.
            "/jdcheck.js" => "jdownloader=true;\nvar version='18507';\n".to_string(),
            "/crossdomain.xml" => "<?xml version=\"1.0\"?>\n<cross-domain-policy><allow-access-from domain=\"*\" /></cross-domain-policy>\n".to_string(),
            "/flash" | "/flash/" => "JDownloader\r\n".to_string(),
            "/flash/add" => {
                let links = split_links(form.get("urls").map(String::as_str).unwrap_or(""));
                let n = links.len();
                me.inbox.lock().extend(links);
                info!("Click'n'Load: {} link(s) received", n);
                "success\r\n".to_string()
            }
            "/flash/addcrypted2" => {
                let jk = form.get("jk").cloned().unwrap_or_default();
                let crypted = form.get("crypted").cloned().unwrap_or_default();
                match me.decrypt(&jk, &crypted) {
                    Some(links) => {
                        info!("Click'n'Load: {} encrypted link(s) received", links.len());
                        me.inbox.lock().extend(links);
                        "success\r\n".to_string()
                    }
                    None => "failed\r\n".to_string(),
                }
            }
            _ => "\r\n".to_string(),
        };
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            reply.len(),
            reply
        );
        let _ = sock.write_all(resp.as_bytes()).await;
    }
}

/// application/x-www-form-urlencoded body -> map.
fn parse_form(body: &str) -> std::collections::HashMap<String, String> {
    body.split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| {
            let dec = |s: &str| urlencoding::decode(&s.replace('+', " ")).map(|c| c.into_owned()).unwrap_or_default();
            (dec(k), dec(v))
        })
        .collect()
}

fn split_links(s: &str) -> Vec<String> {
    s.split(|c: char| c == '\r' || c == '\n' || c.is_whitespace())
        .map(|l| l.trim().trim_matches('\0'))
        .filter(|l| l.starts_with("http://") || l.starts_with("https://") || l.starts_with("magnet:"))
        .map(str::to_string)
        .collect()
}

impl ClickNLoadServiceTrait for ClickNLoadServiceImpl {
    fn set_enabled(&self, on: bool) {
        let mut task = self.task.lock();
        if !on {
            if let Some(t) = task.take() {
                t.abort();
                info!("Click'n'Load stopped");
            }
            return;
        }
        if task.is_some() {
            return;
        }
        // Loopback only: the browser on this computer talks to it.
        let std_listener = match std::net::TcpListener::bind(("127.0.0.1", PORT)) {
            Ok(l) => l,
            Err(e) => {
                warn!("Click'n'Load: port {} is busy ({}); another downloader may be running", PORT, e);
                return;
            }
        };
        let _ = std_listener.set_nonblocking(true);
        let _guard = crate::services::get_runtime().enter();
        let Ok(listener) = tokio::net::TcpListener::from_std(std_listener) else { return };
        info!("Click'n'Load listening on 127.0.0.1:{}", PORT);
        *task = Some(crate::services::spawn(async move {
            loop {
                if let Ok((sock, _)) = listener.accept().await {
                    tokio::spawn(Self::serve(sock));
                }
            }
        }));
    }

    fn take_links(&self) -> Vec<String> {
        std::mem::take(&mut *self.inbox.lock())
    }

    fn decrypt(&self, jk: &str, crypted: &str) -> Option<Vec<String>> {
        use base64::Engine;
        // jk looks like: function f(){ return '31323334353637383930313233343536';}
        let hex: String = jk
            .split(['\'', '"'])
            .find(|part| part.len() == 32 && part.chars().all(|c| c.is_ascii_hexdigit()))?
            .to_string();
        let key: Vec<u8> = (0..16).map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)).collect::<Result<_, _>>().ok()?;
        let mut data = base64::engine::general_purpose::STANDARD.decode(crypted.trim().replace(' ', "+")).ok()?;
        if data.is_empty() || data.len() % 16 != 0 {
            return None;
        }
        let plain = Aes128CbcDec::new_from_slices(&key, &key)
            .ok()?
            .decrypt_padded_mut::<aes::cipher::block_padding::NoPadding>(&mut data)
            .ok()?;
        let links = split_links(&String::from_utf8_lossy(plain));
        (!links.is_empty()).then_some(links)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes::cipher::BlockEncryptMut;

    #[test]
    fn decrypts_addcrypted2() {
        type Enc = cbc::Encryptor<aes::Aes128>;
        let key = *b"1234567890123456";
        let mut msg = b"https://example.com/a.zip\r\nhttps://example.com/b.zip".to_vec();
        while msg.len() % 16 != 0 {
            msg.push(0); // the sender pads with zero bytes
        }
        let len = msg.len();
        let ct = Enc::new_from_slices(&key, &key)
            .unwrap()
            .encrypt_padded_mut::<aes::cipher::block_padding::NoPadding>(&mut msg, len)
            .unwrap()
            .to_vec();
        use base64::Engine;
        let crypted = base64::engine::general_purpose::STANDARD.encode(ct);
        let jk = "function f(){ return '31323334353637383930313233343536';}";
        let links = ClickNLoadServiceImpl::global().decrypt(jk, &crypted).unwrap();
        assert_eq!(links, vec!["https://example.com/a.zip", "https://example.com/b.zip"]);
        assert!(ClickNLoadServiceImpl::global().decrypt("function f(){return 'zz';}", &crypted).is_none());
    }

    #[test]
    fn reads_forms_and_links() {
        let f = parse_form("urls=https%3A%2F%2Fa%2F1.zip%0D%0Ahttps%3A%2F%2Fa%2F2.zip&source=x");
        assert_eq!(split_links(&f["urls"]), vec!["https://a/1.zip", "https://a/2.zip"]);
    }
}
