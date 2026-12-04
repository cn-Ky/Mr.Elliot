//! Görsel modülü: yerel dosya analizi — SHA-256, EXIF, ters arama bağlantıları.
//! Ağ erişimi yoktur; ters aramalar tarayıcıda açılır.

use crate::modules::TaskCtx;
use crate::types::{task, Category, Finding, FindingTask, Status};
use sha2::{Digest, Sha256};
use std::io::BufReader;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn tasks(path: &str, _ctx: &TaskCtx) -> Vec<FindingTask> {
    let path = path.trim().to_string();
    let mut out = Vec::new();

    // 1) SHA-256
    {
        let p = path.clone();
        out.push(task(async move {
            match std::fs::File::open(&p) {
                Ok(file) => {
                    let mut h = Sha256::new();
                    let mut reader = BufReader::new(file);
                    std::io::copy(&mut reader, &mut h).ok();
                    Finding::new("SHA-256", Category::Image, &p, "", Status::Info, hex(&h.finalize()))
                }
                Err(e) => Finding::new("SHA-256", Category::Image, &p, "", Status::Error, e.to_string()),
            }
        }));
    }

    // 2) EXIF
    {
        let p = path.clone();
        out.push(task(async move {
            let module = "EXIF";
            let file = match std::fs::File::open(&p) {
                Ok(f) => f,
                Err(e) => return Finding::new(module, Category::Image, &p, "", Status::Error, e.to_string()),
            };
            let mut buf = BufReader::new(file);
            match exif::Reader::new().read_from_container(&mut buf) {
                Ok(ex) => {
                    let mut lines: Vec<String> = Vec::new();
                    for f in ex.fields() {
                        if lines.len() >= 25 {
                            break;
                        }
                        let val = format!("{}", f.display_value());
                        let val: String = val.chars().take(120).collect();
                        lines.push(format!("{}: {}", f.tag, val));
                    }
                    if lines.is_empty() {
                        Finding::new(module, Category::Image, &p, "", Status::NotFound, "EXIF alanı yok")
                    } else {
                        Finding::new(module, Category::Image, &p, "", Status::Info, lines.join(" | "))
                    }
                }
                Err(_) => Finding::new(module, Category::Image, &p, "", Status::NotFound,
                    "EXIF okunamadı (JPEG/TIFF olmayabilir)"),
            }
        }));
    }

    // 3) Ters arama şablonları (INFO — görsel bir URL'de barınıyorsa)
    for (name, tpl) in [
        ("Yandex Görsel", "https://yandex.com/images/search?rpt=imageview&url={URL}"),
        ("Google Lens", "https://lens.google.com/uploadbyurl?url={URL}"),
        ("Bing Görsel", "https://www.bing.com/images/search?q=imgurl:{URL}&view=detailv2&iss=sbi"),
        ("TinEye", "https://tineye.com/search?url={URL}"),
    ] {
        let p = path.clone();
        out.push(task(async move {
            Finding::new(name, Category::Image, &p, tpl, Status::Info,
                "{URL} yerine görselin web adresini koyup tarayıcıda aç")
        }));
    }

    out
}
