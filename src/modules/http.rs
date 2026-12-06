//! Paylaşılan HTTP katmanı: UA rotasyonu, Tor/proxy, nazik gecikme,
//! gövde sınırlı indirme, tek yeniden deneme.
//! İstek/yanıt gövdeleri hiçbir yere yazılmaz.

use rand::seq::SliceRandom;
use rand::Rng;
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, ACCEPT_LANGUAGE, USER_AGENT};
use reqwest::Client;
use std::time::Duration;

const USER_AGENTS: &[&str] = &[
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Safari/537.36",
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_5) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Safari/605.1.15",
    "Mozilla/5.0 (X11; Linux x86_64; rv:126.0) Gecko/20100101 Firefox/126.0",
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:126.0) Gecko/20100101 Firefox/126.0",
];

/// Gövdeden en fazla bu kadar bayt okunur (başlık/işaretçi analizi yeterli).
pub const BODY_CAP: usize = 200_000;

#[derive(Debug, Clone)]
pub struct HttpCfg {
    pub tor: bool,
    pub proxy: String,
    pub timeout_secs: u64,
}

impl Default for HttpCfg {
    fn default() -> Self {
        Self {
            tor: false,
            proxy: String::new(),
            timeout_secs: 20,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Keys {
    pub hibp: String,
    pub shodan: String,
    pub numverify: String,
    pub github_token: String,
}

fn default_headers() -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(
        ACCEPT,
        HeaderValue::from_static(
            "text/html,application/xhtml+xml,application/json;q=0.9,*/*;q=0.8",
        ),
    );
    h.insert(
        ACCEPT_LANGUAGE,
        HeaderValue::from_static("en-US,en;q=0.9,tr;q=0.8"),
    );
    let ua = USER_AGENTS
        .choose(&mut rand::thread_rng())
        .copied()
        .unwrap_or(USER_AGENTS[0]);
    if let Ok(v) = HeaderValue::from_str(ua) {
        h.insert(USER_AGENT, v);
    }
    h
}

pub fn build_client(cfg: &HttpCfg) -> Client {
    let mut b = Client::builder()
        .timeout(Duration::from_secs(cfg.timeout_secs.max(5)))
        .redirect(reqwest::redirect::Policy::limited(6))
        .default_headers(default_headers());

    let endpoint = if cfg.tor {
        Some("socks5h://127.0.0.1:9050".to_string())
    } else if !cfg.proxy.trim().is_empty() {
        Some(cfg.proxy.trim().to_string())
    } else {
        None
    };

    if let Some(url) = endpoint {
        if let Ok(p) = reqwest::Proxy::all(&url) {
            b = b.proxy(p);
        }
    }
    b.build().unwrap_or_else(|_| Client::new())
}

/// Siteleri bunaltmamak için küçük rastgele gecikme.
pub async fn polite_delay() {
    let ms = rand::thread_rng().gen_range(80..=350u64);
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

/// GET + gövdenin ilk `cap` baytı. Geçici hatalarda bir kez yeniden dener.
pub async fn get_capped(
    client: &Client,
    url: &str,
    cap: usize,
) -> Result<(u16, String, reqwest::header::HeaderMap), String> {
    let mut last_err = String::new();
    for attempt in 0..2 {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(600)).await;
        }
        match client.get(url).send().await {
            Ok(r) => {
                let code = r.status().as_u16();
                let headers = r.headers().clone();
                let mut body = String::new();
                let mut chunk_stream = r;
                while body.len() < cap {
                    match chunk_stream.chunk().await {
                        Ok(Some(chunk)) => {
                            body.push_str(&String::from_utf8_lossy(&chunk));
                        }
                        Ok(None) => break,
                        Err(e) => {
                            if body.is_empty() {
                                last_err = e.to_string();
                                break;
                            }
                            break; // kısmi gövde yeterli
                        }
                    }
                }
                if code >= 500 || (body.is_empty() && !last_err.is_empty()) {
                    last_err = format!("HTTP {code}");
                    continue;
                }
                return Ok((code, body, headers));
            }
            Err(e) => {
                last_err = short_err(&e);
                if e.is_timeout() || e.is_connect() {
                    continue;
                }
                return Err(last_err);
            }
        }
    }
    Err(last_err)
}

/// Yanıt başlıklarından ilk değer.
pub fn header<'a>(h: &'a reqwest::header::HeaderMap, name: &str) -> Option<&'a str> {
    h.get(name).and_then(|v| v.to_str().ok())
}

/// <title> içerğini çıkarır + sık HTML varlıklarını çözer.
pub fn extract_title(body: &str) -> Option<String> {
    let lower = body.to_ascii_lowercase();
    let start = lower.find("<title")?;
    let gt = lower[start..].find('>')? + start + 1;
    let end = lower[gt..].find("</title>")? + gt;
    let raw = body.get(gt..end)?;
    let decoded = raw
        .replace("&#064;", "@")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'");
    let trimmed: String = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub fn short_err(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        "zaman aşımı".into()
    } else if e.is_connect() {
        "bağlantı hatası".into()
    } else {
        e.to_string()
    }
}
