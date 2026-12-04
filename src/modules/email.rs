//! E-posta modülü: MX doğrulaması, Gravatar, HIBP breach (resmî anahtar ile).

use crate::modules::dns;
use crate::modules::http::{build_client, short_err};
use crate::modules::TaskCtx;
use crate::types::{task, Category, Finding, FindingTask, Status};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn tasks(email: &str, ctx: &TaskCtx) -> Vec<FindingTask> {
    let client = build_client(&ctx.cfg);
    let target = email.trim().to_string();
    let hibp_key = ctx.keys.hibp.trim().to_string();
    let mut out: Vec<FindingTask> = Vec::new();

    // 1) MX (DoH)
    {
        let client = client.clone();
        let target = target.clone();
        out.push(task(async move {
            let domain = target.split('@').nth(1).unwrap_or("").trim().to_string();
            if domain.is_empty() {
                return Finding::new("DNS/MX", Category::Email, &target, "", Status::Error, "geçersiz adres");
            }
            let url = format!("https://dns.google/resolve?name={domain}&type=MX");
            match dns::query(&client, &domain, "MX").await {
                Ok(recs) => {
                    let status = if recs.is_empty() { Status::NotFound } else { Status::Info };
                    let detail = if recs.is_empty() {
                        "MX kaydı yok".to_string()
                    } else {
                        recs.join(", ")
                    };
                    Finding::new("DNS/MX", Category::Email, &target, &url, status, detail)
                }
                Err(e) => Finding::new("DNS/MX", Category::Email, &target, &url, Status::Error, e),
            }
        }));
    }

    // 2) Gravatar (SHA-256)
    {
        let client = client.clone();
        let target = target.clone();
        out.push(task(async move {
            let mut h = Sha256::new();
            h.update(target.trim().to_lowercase().as_bytes());
            let hash = hex(&h.finalize());
            let url = format!("https://www.gravatar.com/avatar/{hash}?d=404");
            match client.get(&url).send().await {
                Ok(r) => {
                    let code = r.status().as_u16();
                    let status = if code == 200 {
                        Status::Found
                    } else if code == 404 {
                        Status::NotFound
                    } else {
                        Status::Info
                    };
                    Finding::new("Gravatar", Category::Email, &target, &url, status, format!("HTTP {code}"))
                }
                Err(e) => Finding::new("Gravatar", Category::Email, &target, &url, Status::Error, short_err(&e)),
            }
        }));
    }

    // 3) HIBP breaches (opsiyonel anahtar)
    {
        let client = client.clone();
        let target = target.clone();
        out.push(task(async move {
            let module = "HIBP Breach";
            if hibp_key.is_empty() {
                return Finding::new(module, Category::Email, &target, "https://haveibeenpwned.com",
                    Status::Info, "API anahtarı girilmedi — sorgu atlandı (Ayarlar)");
            }
            let url = format!("https://haveibeenpwned.com/api/v3/breachedaccount/{target}?truncateResponse=false");
            match client
                .get(&url)
                .header("hibp-api-key", hibp_key.as_str())
                .header("user-agent", "mr-elliot-osint")
                .send()
                .await
            {
                Ok(r) => match r.status().as_u16() {
                    200 => {
                        let breaches: Vec<Value> = r.json().await.unwrap_or_default();
                        let names: Vec<String> = breaches
                            .iter()
                            .filter_map(|b| b["Name"].as_str().map(str::to_string))
                            .collect();
                        Finding::new(module, Category::Email, &target, &url, Status::Found,
                            format!("{} breach: {}", names.len(), names.join(", ")))
                    }
                    404 => Finding::new(module, Category::Email, &target, &url, Status::NotFound, "breach yok"),
                    401 => Finding::new(module, Category::Email, &target, &url, Status::Error, "API anahtarı geçersiz (401)"),
                    s => Finding::new(module, Category::Email, &target, &url, Status::Error, format!("HTTP {s}")),
                },
                Err(e) => Finding::new(module, Category::Email, &target, &url, Status::Error, short_err(&e)),
            }
        }));
    }

    out
}
