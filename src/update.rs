//! Otomatik güncelleme: GitHub Releases üzerinden yeni sürüm algılama ve
//! uygulama içinden kurulum.
//!
//! Akış:
//!  1. `releases/latest` sorgulanır, `tag_name` mevcut sürümle karşılaştırılır.
//!  2. Platformun güncelleme dosyası (`mr-elliot-update-<platform>[.exe]`)
//!     ve `SHA256SUMS.txt` indirilir.
//!  3. SHA-256 doğrulanır, dosyanın gerçekten çalıştırılabilir olduğu kontrol edilir.
//!  4. Çalışan program `self-replace` ile (Windows dahil) yerinde değiştirilir.
//!
//! Güvenlik: doğrulanmamış (özet eşleşmeyen / özet dosyası olmayan) hiçbir ikili
//! kurulmaz. Sürüm kontrolü tek bir GitHub API isteğidir; `MRELLIOT_NO_UPDATE=1`
//! ile tamamen kapatılabilir.

use crate::modules::http::{build_client, short_err};
use crate::modules::HttpCfg;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// `kullanıcı/depo`. Derleme sırasında `MRELLIOT_REPO` ile değiştirilebilir.
pub const REPO: &str = match option_env!("MRELLIOT_REPO") {
    Some(r) => r,
    None => "cn-Ky/Mr.Elliot",
};
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

const MAX_ASSET_BYTES: usize = 150 * 1024 * 1024;
const SUMS_NAME: &str = "SHA256SUMS.txt";

#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub page_url: String,
    pub asset_name: String,
    pub asset_url: String,
    pub sums_url: String,
}

#[derive(Debug, Clone)]
pub enum UpdateError {
    Network(String),
    /// Sürüm var ama bu platform için güncelleme dosyası yok.
    NoAsset(String),
    Checksum(String),
    /// Program dizinine yazılamıyor (ör. .deb ile /usr/bin'e kurulu).
    Permission(String),
    Other(String),
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UpdateError::Network(e) => write!(f, "ağ hatası: {e}"),
            UpdateError::NoAsset(e) => write!(f, "{e}"),
            UpdateError::Checksum(e) => write!(f, "doğrulama başarısız: {e}"),
            UpdateError::Permission(e) => write!(
                f,
                "program dizinine yazma izni yok ({e}). Yeni sürümü sürüm sayfasından indirip kurun"
            ),
            UpdateError::Other(e) => write!(f, "{e}"),
        }
    }
}

/// İlerleme paylaşımı: (indirilen bayt, toplam bayt).
#[derive(Clone, Default)]
pub struct Progress {
    pub done: Arc<AtomicU64>,
    pub total: Arc<AtomicU64>,
}

impl Progress {
    pub fn fraction(&self) -> f32 {
        let t = self.total.load(Ordering::Relaxed);
        if t == 0 {
            0.0
        } else {
            (self.done.load(Ordering::Relaxed) as f32 / t as f32).clamp(0.0, 1.0)
        }
    }
}

// ───────────────────────── sürüm karşılaştırma ─────────────────────────

/// "v3.1.0", "3.1.0-beta.1" → (3,1,0, önsürüm?)
pub fn parse_version(s: &str) -> Option<(u64, u64, u64, bool)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let (core, pre) = match s.split_once('-') {
        Some((c, _)) => (c, true),
        None => (s.split_once('+').map(|(c, _)| c).unwrap_or(s), false),
    };
    let mut it = core.split('.');
    let a = it.next()?.parse().ok()?;
    let b = it.next().unwrap_or("0").parse().ok()?;
    let c = it.next().unwrap_or("0").parse().ok()?;
    Some((a, b, c, pre))
}

/// `candidate`, `current`'tan kesinlikle daha yeni mi?
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some((a, b, c, pre1)), Some((x, y, z, pre2))) => {
            if (a, b, c) != (x, y, z) {
                (a, b, c) > (x, y, z)
            } else {
                // aynı çekirdek sürüm: kararlı sürüm, önsürümden yenidir
                pre2 && !pre1
            }
        }
        _ => false,
    }
}

// ───────────────────────── platform ─────────────────────────

pub fn platform_id() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("linux-x86_64"),
        ("windows", "x86_64") => Some("windows-x86_64"),
        ("macos", "aarch64") => Some("macos-arm64"),
        ("macos", "x86_64") => Some("macos-x86_64"),
        _ => None,
    }
}

pub fn asset_name_for(platform: &str) -> String {
    let ext = if platform.starts_with("windows") { ".exe" } else { "" };
    format!("mr-elliot-update-{platform}{ext}")
}

// ───────────────────────── GitHub yanıtı ─────────────────────────

/// `releases/latest` JSON'unu ayrıştırır (ağdan bağımsız → test edilebilir).
pub fn parse_release(json: &Value, platform: &str) -> Result<Release, UpdateError> {
    let tag = json["tag_name"]
        .as_str()
        .ok_or_else(|| UpdateError::Other("sürüm bilgisi okunamadı (tag_name yok)".into()))?;
    let want = asset_name_for(platform);
    let assets = json["assets"].as_array().cloned().unwrap_or_default();
    let find = |name: &str| -> Option<String> {
        assets
            .iter()
            .find(|a| a["name"].as_str() == Some(name))
            .and_then(|a| a["browser_download_url"].as_str())
            .map(str::to_string)
    };
    let asset_url = find(&want).ok_or_else(|| {
        UpdateError::NoAsset(format!("{tag} sürümünde bu platform için «{want}» dosyası yok"))
    })?;
    let sums_url = find(SUMS_NAME)
        .ok_or_else(|| UpdateError::NoAsset(format!("{tag} sürümünde {SUMS_NAME} yok")))?;
    Ok(Release {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        notes: json["body"].as_str().unwrap_or("").trim().to_string(),
        page_url: json["html_url"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| format!("https://github.com/{REPO}/releases/latest")),
        asset_name: want,
        asset_url,
        sums_url,
    })
}

/// `SHA256SUMS.txt` içinden dosyanın özetini bulur ("<hex>  <ad>" / "<hex> *<ad>").
pub fn find_checksum(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let mut p = l.split_whitespace();
        let hash = p.next()?;
        let file = p.next()?.trim_start_matches('*');
        (file == name && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// İndirilen dosya gerçekten bir yürütülebilir mi? (HTML hata sayfası vb. engellenir.)
pub fn looks_like_executable(b: &[u8]) -> bool {
    b.len() > 1024
        && (b.starts_with(b"\x7fELF")                // Linux
            || b.starts_with(b"MZ")                  // Windows PE
            || b.starts_with(&[0xCF, 0xFA, 0xED, 0xFE]) // Mach-O 64 (LE)
            || b.starts_with(&[0xCA, 0xFE, 0xBA, 0xBE]) // Mach-O fat
            || b.starts_with(&[0xFE, 0xED, 0xFA, 0xCF]))
}

// ───────────────────────── ağ işlemleri ─────────────────────────

/// Yeni sürüm var mı? `Ok(None)` → güncel (ya da henüz hiç release yok).
pub async fn check(cfg: &HttpCfg) -> Result<Option<Release>, UpdateError> {
    let Some(platform) = platform_id() else {
        return Ok(None);
    };
    let client = build_client(cfg);
    // MRELLIOT_API_BASE: test / kurumsal yansı (GitHub Enterprise) için
    let base = std::env::var("MRELLIOT_API_BASE")
        .ok()
        .filter(|b| b.starts_with("http"))
        .unwrap_or_else(|| "https://api.github.com".to_string());
    let url = format!("{}/repos/{REPO}/releases/latest", base.trim_end_matches('/'));
    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await
        .map_err(|e| UpdateError::Network(short_err(&e)))?;
    match resp.status().as_u16() {
        404 => return Ok(None),
        403 | 429 => {
            return Err(UpdateError::Network(
                "GitHub istek sınırı aşıldı, daha sonra tekrar denenecek".into(),
            ))
        }
        c if c >= 400 => return Err(UpdateError::Network(format!("HTTP {c}"))),
        _ => {}
    }
    let json: Value = resp
        .json()
        .await
        .map_err(|e| UpdateError::Network(e.to_string()))?;
    let tag = json["tag_name"].as_str().unwrap_or("");
    if !is_newer(tag, CURRENT) {
        return Ok(None);
    }
    parse_release(&json, platform).map(Some)
}

async fn download(
    client: &reqwest::Client,
    url: &str,
    progress: Option<&Progress>,
) -> Result<Vec<u8>, UpdateError> {
    let mut r = client
        .get(url)
        .header("Accept", "application/octet-stream")
        .send()
        .await
        .map_err(|e| UpdateError::Network(short_err(&e)))?;
    if !r.status().is_success() {
        return Err(UpdateError::Network(format!("HTTP {}", r.status().as_u16())));
    }
    if let (Some(p), Some(len)) = (progress, r.content_length()) {
        p.total.store(len, Ordering::Relaxed);
    }
    let mut buf = Vec::new();
    while let Some(chunk) = r
        .chunk()
        .await
        .map_err(|e| UpdateError::Network(e.to_string()))?
    {
        buf.extend_from_slice(&chunk);
        if buf.len() > MAX_ASSET_BYTES {
            return Err(UpdateError::Other("güncelleme dosyası beklenenden büyük".into()));
        }
        if let Some(p) = progress {
            p.done.store(buf.len() as u64, Ordering::Relaxed);
        }
    }
    Ok(buf)
}

/// İndir → doğrula → yerinde değiştir. Başarılı olursa yeniden başlatma gerekir.
pub async fn install(rel: &Release, cfg: &HttpCfg, progress: &Progress) -> Result<(), UpdateError> {
    let client = build_client(&HttpCfg {
        timeout_secs: 120,
        ..cfg.clone()
    });

    let sums = download(&client, &rel.sums_url, None).await?;
    let sums = String::from_utf8_lossy(&sums).to_string();
    let expected = find_checksum(&sums, &rel.asset_name).ok_or_else(|| {
        UpdateError::Checksum(format!("{SUMS_NAME} içinde {} yok", rel.asset_name))
    })?;

    let bytes = download(&client, &rel.asset_url, Some(progress)).await?;
    let actual = sha256_hex(&bytes);
    if actual != expected {
        return Err(UpdateError::Checksum(format!(
            "SHA-256 uyuşmuyor (beklenen {}…, gelen {}…)",
            &expected[..12],
            &actual[..12]
        )));
    }
    if !looks_like_executable(&bytes) {
        return Err(UpdateError::Checksum("dosya bir yürütülebilir değil".into()));
    }

    // Geçici dosya → self-replace (çalışan exe'yi güvenle değiştirir)
    let tmp = std::env::temp_dir().join(format!(
        "mr-elliot-update-{}{}",
        std::process::id(),
        if cfg!(windows) { ".exe" } else { "" }
    ));
    std::fs::write(&tmp, &bytes).map_err(|e| UpdateError::Other(format!("geçici dosya: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
    }
    let res = self_replace::self_replace(&tmp);
    let _ = std::fs::remove_file(&tmp);
    res.map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            UpdateError::Permission(e.to_string())
        } else {
            UpdateError::Other(format!("değiştirme başarısız: {e}"))
        }
    })
}

// ───────────────────────── yeniden başlatma ─────────────────────────

/// Linux'ta güncelleme sonrası `/proc/self/exe` "… (deleted)" görünebilir.
pub fn clean_exe_path(p: &std::path::Path) -> std::path::PathBuf {
    let s = p.to_string_lossy();
    match s.strip_suffix(" (deleted)") {
        Some(t) => std::path::PathBuf::from(t),
        None => p.to_path_buf(),
    }
}

/// Güncellenmiş programı başlatır. macOS'ta .app paketi varsa `open` ile açılır.
pub fn relaunch(exe: &std::path::Path) -> std::io::Result<()> {
    let exe = clean_exe_path(exe);
    #[cfg(target_os = "macos")]
    {
        let s = exe.to_string_lossy();
        if let Some(idx) = s.find(".app/Contents/MacOS/") {
            let bundle = &s[..idx + 4];
            std::process::Command::new("open").args(["-n", bundle]).spawn()?;
            return Ok(());
        }
    }
    std::process::Command::new(exe).spawn().map(|_| ())
}

// ───────────────────────── testler ─────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn version_parsing_and_order() {
        assert_eq!(parse_version("v3.0.1"), Some((3, 0, 1, false)));
        assert_eq!(parse_version("3.1"), Some((3, 1, 0, false)));
        assert_eq!(parse_version("v3.1.0-beta.2"), Some((3, 1, 0, true)));
        assert!(parse_version("abc").is_none());
        assert!(is_newer("v3.0.1", "3.0.0"));
        assert!(is_newer("v3.10.0", "3.9.9"));
        assert!(!is_newer("v3.0.0", "3.0.0"));
        assert!(!is_newer("v2.9.9", "3.0.0"));
        assert!(!is_newer("v3.1.0-beta.1", "3.1.0"));
        assert!(is_newer("v3.1.0", "3.1.0-beta.1"));
        assert!(!is_newer("garbage", "3.0.0"));
    }

    #[test]
    fn release_json_is_parsed() {
        let j = json!({
            "tag_name": "v3.1.0",
            "html_url": "https://github.com/x/y/releases/tag/v3.1.0",
            "body": "notlar",
            "assets": [
                {"name": "mr-elliot-update-linux-x86_64", "browser_download_url": "https://e/bin"},
                {"name": "SHA256SUMS.txt", "browser_download_url": "https://e/sums"}
            ]
        });
        let r = parse_release(&j, "linux-x86_64").unwrap();
        assert_eq!(r.version, "3.1.0");
        assert_eq!(r.asset_url, "https://e/bin");
        assert_eq!(r.sums_url, "https://e/sums");
        assert!(matches!(
            parse_release(&j, "windows-x86_64"),
            Err(UpdateError::NoAsset(_))
        ));
        assert_eq!(asset_name_for("windows-x86_64"), "mr-elliot-update-windows-x86_64.exe");
    }

    #[test]
    fn checksum_lookup_and_hash() {
        let h = sha256_hex(b"abc");
        assert_eq!(h, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let sums = format!("{h}  mr-elliot-update-linux-x86_64\n{h} *other.bin\n");
        assert_eq!(find_checksum(&sums, "mr-elliot-update-linux-x86_64"), Some(h.clone()));
        assert_eq!(find_checksum(&sums, "other.bin"), Some(h));
        assert_eq!(find_checksum(&sums, "missing"), None);
        assert_eq!(find_checksum("zz  file", "file"), None);
    }

    #[test]
    fn executable_sniffing() {
        let mut elf = b"\x7fELF".to_vec();
        elf.resize(4096, 0);
        assert!(looks_like_executable(&elf));
        assert!(!looks_like_executable(b"<html>404</html>"));
        let mut html = b"<!DOCTYPE html>".to_vec();
        html.resize(4096, b' ');
        assert!(!looks_like_executable(&html));
    }

    #[test]
    fn deleted_suffix_is_stripped() {
        let p = std::path::Path::new("/opt/mr-elliot (deleted)");
        assert_eq!(clean_exe_path(p), std::path::PathBuf::from("/opt/mr-elliot"));
    }
}
