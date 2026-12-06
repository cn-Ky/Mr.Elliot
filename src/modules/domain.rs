//! Domain modülü: DNS kayıtları, e-posta güvenlik kayıtları (SPF/DMARC/DKIM),
//! RDAP whois, crt.sh, HackerTarget subdomain, urlscan.io, ana sayfa istihbaratı.

use crate::modules::dns;
use crate::modules::http::{build_client, extract_title, get_capped, header, short_err};
use crate::modules::TaskCtx;
use crate::types::{task, Category, Finding, FindingTask, Status};
use serde_json::Value;

fn clean_domain(raw: &str) -> String {
    raw.trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_end_matches('/')
        .trim_start_matches("www.")
        .to_string()
}

pub fn tasks(domain: &str, ctx: &TaskCtx) -> Vec<FindingTask> {
    let domain = clean_domain(domain);
    let client = build_client(&ctx.cfg);
    let mut out = Vec::new();

    // 1) DNS kayıt türleri
    for rtype in ["A", "AAAA", "MX", "TXT", "NS", "SOA"] {
        let client = client.clone();
        let d = domain.clone();
        out.push(task(async move {
            let module = format!("DNS/{rtype}");
            let url = format!("https://dns.google/resolve?name={d}&type={rtype}");
            match dns::query(&client, &d, rtype).await {
                Ok(recs) if recs.is_empty() => {
                    Finding::new(module, Category::Domain, &d, &url, Status::NotFound, "-")
                }
                Ok(recs) => Finding::new(
                    module,
                    Category::Domain,
                    &d,
                    &url,
                    Status::Info,
                    recs.join(" | "),
                ),
                Err(e) => Finding::new(module, Category::Domain, &d, &url, Status::Error, e),
            }
        }));
    }

    // 2) E-posta güvenlik kayıtları: SPF, DMARC, DKIM
    {
        let client = client.clone();
        let d = domain.clone();
        out.push(task(async move {
            let module = "E-posta Güvenliği";
            let mut found: Vec<String> = Vec::new();
            let mut missing: Vec<&str> = Vec::new();

            // SPF: alan adının TXT kayıtlarında
            match dns::query(&client, &d, "TXT").await {
                Ok(recs) => {
                    let spf: Vec<&String> =
                        recs.iter().filter(|r| r.starts_with("v=spf1")).collect();
                    if spf.is_empty() {
                        missing.push("SPF");
                    } else {
                        found.push(format!(
                            "SPF: {}",
                            spf.iter().map(|s| s.chars().take(140).collect::<String>().clone()).collect::<Vec<_>>().join(" ;; ")
                        ));
                    }
                }
                Err(_) => missing.push("SPF"),
            }

            // DMARC
            let dmarc_name = format!("_dmarc.{d}");
            match dns::query(&client, &dmarc_name, "TXT").await {
                Ok(recs) if recs.iter().any(|r| r.starts_with("v=DMARC1")) => {
                    found.push(format!(
                        "DMARC: {}",
                        recs.iter().find(|r| r.starts_with("v=DMARC1")).map(|s| s.chars().take(120).collect::<String>()).unwrap_or_default()
                    ));
                }
                _ => missing.push("DMARC"),
            }

            // DKIM: bilinen seçicilerden ilk bulduklar
            let mut dkim_hits: Vec<String> = Vec::new();
            for sel in ["google", "default", "k1", "selector1", "selector2", "mail", "dkim"] {
                let name = format!("{sel}._domainkey.{d}");
                if let Ok(recs) = dns::query(&client, &name, "TXT").await {
                    if !recs.is_empty() {
                        dkim_hits.push(format!("{sel} (p=…{})",
                            recs[0].chars().rev().take(24).collect::<String>().chars().rev().collect::<String>()));
                        break;
                    }
                }
            }
            if dkim_hits.is_empty() {
                missing.push("DKIM (bilinen seçiciler)");
            } else {
                found.push(format!("DKIM: {}", dkim_hits.join(", ")));
            }

            let detail = if found.is_empty() && missing.is_empty() {
                "sorgu başarısız".to_string()
            } else {
                let f = if found.is_empty() { "-".to_string() } else { found.join(" | ") };
                let m = if missing.is_empty() { String::new() } else { format!(" | eksik: {}", missing.join(", ")) };
                format!("{f}{m}")
            };
            let status = if found.is_empty() { Status::Info } else { Status::Found };
            Finding::new(module, Category::Domain, &d, &format!("https://dns.google/resolve?name={d}&type=TXT"), status, detail)
        }));
    }

    // 3) RDAP whois
    {
        let client = client.clone();
        let d = domain.clone();
        out.push(task(async move {
            let module = "RDAP Whois";
            let url = format!("https://rdap.org/domain/{d}");
            match client.get(&url).send().await {
                Ok(r) if r.status().as_u16() == 200 => match r.json::<Value>().await {
                    Ok(j) => {
                        let registrar = j["entities"]
                            .as_array()
                            .and_then(|ents| {
                                ents.iter()
                                    .find(|e| {
                                        e["roles"].as_array().map_or(false, |roles| {
                                            roles.iter().any(|x| x.as_str() == Some("registrar"))
                                        })
                                    })
                                    .and_then(|e| e["vcardArray"][1].as_array())
                                    .and_then(|cards| {
                                        cards.iter().find_map(|c| {
                                            if c.get(0).and_then(|x| x.as_str()) == Some("fn") {
                                                c.get(3).and_then(|x| x.as_str())
                                            } else {
                                                None
                                            }
                                        })
                                    })
                            })
                            .unwrap_or("-");
                        let ns: Vec<String> = j["nameservers"]
                            .as_array()
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|n| n["ldhName"].as_str().map(str::to_string))
                                    .collect()
                            })
                            .unwrap_or_default();
                        let events: Vec<String> = j["events"]
                            .as_array()
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|e| {
                                        Some(format!(
                                            "{}: {}",
                                            e["eventAction"].as_str()?,
                                            e["eventDate"].as_str()?
                                        ))
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        let status_list: Vec<String> = j["status"]
                            .as_array()
                            .map(|a| {
                                a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()
                            })
                            .unwrap_or_default();
                        Finding::new(
                            module,
                            Category::Domain,
                            &d,
                            &url,
                            Status::Found,
                            format!(
                                "Registrar: {registrar} | NS: {} | {}{}",
                                ns.join(", "),
                                events.join(", "),
                                if status_list.is_empty() { String::new() } else { format!(" | durum: {}", status_list.join(",")) }
                            ),
                        )
                    }
                    Err(e) => {
                        Finding::new(module, Category::Domain, &d, &url, Status::Error, e.to_string())
                    }
                },
                Ok(r) => Finding::new(
                    module,
                    Category::Domain,
                    &d,
                    &url,
                    Status::Error,
                    format!("HTTP {}", r.status().as_u16()),
                ),
                Err(e) => {
                    Finding::new(module, Category::Domain, &d, &url, Status::Error, short_err(&e))
                }
            }
        }));
    }

    // 4) crt.sh sertifika şeffaflığı
    {
        let client = client.clone();
        let d = domain.clone();
        out.push(task(async move {
            let module = "crt.sh";
            let url = format!("https://crt.sh/?q=%25.{d}&output=json");
            match client.get(&url).send().await {
                Ok(r) if r.status().as_u16() == 200 => match r.json::<Value>().await {
                    Ok(j) => {
                        let mut names: Vec<String> = j
                            .as_array()
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|e| {
                                        e["name_value"].as_str().map(str::to_string)
                                    })
                                    .flat_map(|s| {
                                        s.split('\n').map(str::to_string).collect::<Vec<_>>()
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        names.sort();
                        names.dedup();
                        if names.is_empty() {
                            Finding::new(
                                module,
                                Category::Domain,
                                &d,
                                &url,
                                Status::NotFound,
                                "kayıt yok",
                            )
                        } else {
                            Finding::new(
                                module,
                                Category::Domain,
                                &d,
                                &url,
                                Status::Found,
                                format!(
                                    "{} benzersiz ad (ilk 25): {}",
                                    names.len(),
                                    names.iter().take(25).cloned().collect::<Vec<_>>().join(", ")
                                ),
                            )
                        }
                    }
                    Err(e) => {
                        Finding::new(module, Category::Domain, &d, &url, Status::Error, e.to_string())
                    }
                },
                Ok(r) => {
                    let s = r.status().as_u16();
                    Finding::new(
                        module,
                        Category::Domain,
                        &d,
                        &url,
                        Status::Error,
                        if s == 504 {
                            "crt.sh yoğun (504), tekrar dene".into()
                        } else {
                            format!("HTTP {s}")
                        },
                    )
                }
                Err(e) => {
                    Finding::new(module, Category::Domain, &d, &url, Status::Error, short_err(&e))
                }
            }
        }));
    }

    // 5) HackerTarget subdomain araması (ücretsiz API)
    {
        let client = client.clone();
        let d = domain.clone();
        out.push(task(async move {
            let module = "HackerTarget Subdomain";
            let url = format!("https://api.hackertarget.com/hostsearch/?q={d}");
            match client.get(&url).send().await {
                Ok(r) if r.status().as_u16() == 200 => {
                    let body = r.text().await.unwrap_or_default();
                    if body.contains("API count exceeded") {
                        return Finding::new(
                            module,
                            Category::Domain,
                            &d,
                            &url,
                            Status::Info,
                            "günlük ücretsiz kota doldu",
                        );
                    }
                    let mut hosts: Vec<String> = body
                        .lines()
                        .filter_map(|l| l.split(',').next())
                        .filter(|h| h.contains('.'))
                        .map(str::to_string)
                        .collect();
                    hosts.sort();
                    hosts.dedup();
                    if hosts.is_empty() {
                        Finding::new(module, Category::Domain, &d, &url, Status::NotFound, "sonuç yok")
                    } else {
                        Finding::new(
                            module,
                            Category::Domain,
                            &d,
                            &url,
                            Status::Found,
                            format!(
                                "{} subdomain (ilk 20): {}",
                                hosts.len(),
                                hosts.iter().take(20).cloned().collect::<Vec<_>>().join(", ")
                            ),
                        )
                    }
                }
                Ok(r) => Finding::new(
                    module,
                    Category::Domain,
                    &d,
                    &url,
                    Status::Error,
                    format!("HTTP {}", r.status().as_u16()),
                ),
                Err(e) => {
                    Finding::new(module, Category::Domain, &d, &url, Status::Error, short_err(&e))
                }
            }
        }));
    }

    // 6) urlscan.io geçmiş taramaları (ücretsiz arama)
    {
        let client = client.clone();
        let d = domain.clone();
        out.push(task(async move {
            let module = "urlscan.io";
            let url = format!("https://urlscan.io/api/v1/search/?q=domain:{d}&size=100");
            match client.get(&url).send().await {
                Ok(r) if r.status().as_u16() == 200 => match r.json::<Value>().await {
                    Ok(j) => {
                        let mut pages: Vec<String> = Vec::new();
                        let mut ips: std::collections::BTreeSet<String> = Default::default();
                        if let Some(results) = j["results"].as_array() {
                            for res in results {
                                if let Some(u) = res["page"]["url"].as_str() {
                                    if pages.len() < 10 {
                                        pages.push(u.to_string());
                                    }
                                }
                                if let Some(ip) = res["page"]["ip"].as_str() {
                                    ips.insert(ip.to_string());
                                }
                            }
                        }
                        let total = j["total"].as_u64().unwrap_or(0);
                        if total == 0 {
                            Finding::new(module, Category::Domain, &d, &url, Status::NotFound, "tarama kaydı yok")
                        } else {
                            Finding::new(
                                module,
                                Category::Domain,
                                &d,
                                &url,
                                Status::Found,
                                format!(
                                    "{} kayıt (ilk 10 URL): {} | IP'ler: {}",
                                    total,
                                    pages.join(", "),
                                    if ips.is_empty() { "-".into() } else { ips.into_iter().take(6).collect::<Vec<_>>().join(", ") }
                                ),
                            )
                        }
                    }
                    Err(e) => {
                        Finding::new(module, Category::Domain, &d, &url, Status::Error, e.to_string())
                    }
                },
                Ok(r) => Finding::new(
                    module,
                    Category::Domain,
                    &d,
                    &url,
                    Status::Error,
                    format!("HTTP {}", r.status().as_u16()),
                ),
                Err(e) => {
                    Finding::new(module, Category::Domain, &d, &url, Status::Error, short_err(&e))
                }
            }
        }));
    }

    // 7) Ana sayfa istihbaratı — başlık, teknoloji, e-posta, sosyal hesaplar
    {
        let client = client.clone();
        let d = domain.clone();
        out.push(task(async move {
            let module = "Ana Sayfa/HTML";
            let url = format!("https://{d}/");
            match get_capped(&client, &url, crate::modules::http::BODY_CAP).await {
                Ok((code, body, _hdrs)) => {
                    if code >= 400 {
                        return Finding::new(
                            module,
                            Category::Domain,
                            &d,
                            &url,
                            Status::Info,
                            format!("HTTP {code} — ana sayfa yüklenemedi"),
                        );
                    }
                    let title = extract_title(&body).unwrap_or_else(|| "-".into());
                    let desc = body
                        .to_ascii_lowercase()
                        .find("name=\"description\"")
                        .and_then(|i| {
                            let seg = &body[i..(i + 400).min(body.len())];
                            let cs = seg.find("content=\"")? + 9;
                            let ce = seg[cs..].find('"')? + cs;
                            Some(seg[cs..ce].chars().take(150).collect::<String>())
                        })
                        .unwrap_or_else(|| "-".into());
                    let generator = body
                        .to_ascii_lowercase()
                        .find("name=\"generator\"")
                        .and_then(|i| {
                            let seg = &body[i..(i + 300).min(body.len())];
                            let cs = seg.find("content=\"")? + 9;
                            let ce = seg[cs..].find('"')? + cs;
                            Some(seg[cs..ce].to_string())
                        });
                    Finding::new(
                        module,
                        Category::Domain,
                        &d,
                        &url,
                        Status::Found,
                        format!(
                            "HTTP {code} | Başlık: {title} | Açıklama: {desc}{}",
                            generator.map(|g| format!(" | Üretici: {g}")).unwrap_or_default()
                        ),
                    )
                }
                Err(_) => {
                    // HTTPS başarısızsa HTTP dene
                    let url2 = format!("http://{d}/");
                    match get_capped(&client, &url2, crate::modules::http::BODY_CAP).await {
                        Ok((code, body, _)) => {
                            let title = extract_title(&body).unwrap_or_else(|| "-".into());
                            Finding::new(
                                module,
                                Category::Domain,
                                &d,
                                &url2,
                                Status::Info,
                                format!("HTTPS erişilemedi, HTTP {code} | Başlık: {title}"),
                            )
                        }
                        Err(e) => Finding::new(
                            module,
                            Category::Domain,
                            &d,
                            &url,
                            Status::Error,
                            short_err_msg(&e),
                        ),
                    }
                }
            }
        }));
    }

    {
        let client = client.clone();
        let d = domain.clone();
        out.push(task(async move {
            let module = "Ana Sayfa/Teknoloji";
            let url = format!("https://{d}/");
            match get_capped(&client, &url, 50_000).await {
                Ok((code, _body, hdrs)) => {
                    let server = header(&hdrs, "server").unwrap_or("-");
                    let powered = header(&hdrs, "x-powered-by").unwrap_or("-");
                    let cf = if hdrs.contains_key("cf-ray") { "Cloudflare" } else { "-" };
                    let via = header(&hdrs, "via").unwrap_or("-");
                    Finding::new(
                        module,
                        Category::Domain,
                        &d,
                        &url,
                        Status::Found,
                        format!(
                            "HTTP {code} | Server: {server} | X-Powered-By: {powered} | CDN/Via: {cf}/{via}"
                        ),
                    )
                }
                Err(e) => Finding::new(
                    module,
                    Category::Domain,
                    &d,
                    &format!("https://{d}/"),
                    Status::Error,
                    short_err_msg(&e),
                ),
            }
        }));
    }

    {
        let client = client.clone();
        let d = domain.clone();
        out.push(task(async move {
            let module = "Ana Sayfa/E-posta";
            let url = format!("https://{d}/");
            match get_capped(&client, &url, crate::modules::http::BODY_CAP).await {
                Ok((code, body, _)) if code < 400 => {
                    let re = regex::Regex::new(
                        r"[a-zA-Z0-9._%+\-]+@[a-zA-Z0-9.\-]+\.[a-zA-Z]{2,}",
                    )
                    .unwrap();
                    let mut found: Vec<String> = re
                        .find_iter(&body)
                        .map(|m| m.as_str().to_lowercase())
                        .filter(|m| {
                            !m.contains("example.") && !m.contains("noreply") && !m.contains("no-reply")
                        })
                        .collect();
                    found.sort();
                    found.dedup();
                    if found.is_empty() {
                        Finding::new(module, Category::Domain, &d, &url, Status::NotFound, "sayfada e-posta yok")
                    } else {
                        Finding::new(
                            module,
                            Category::Domain,
                            &d,
                            &url,
                            Status::Found,
                            format!("{} adres (ilk 10): {}", found.len(),
                                found.iter().take(10).cloned().collect::<Vec<_>>().join(", ")),
                        )
                    }
                }
                Ok((code, _, _)) => Finding::new(
                    module,
                    Category::Domain,
                    &d,
                    &url,
                    Status::Info,
                    format!("HTTP {code} — sayfa okunamadı"),
                ),
                Err(e) => Finding::new(
                    module,
                    Category::Domain,
                    &d,
                    &url,
                    Status::Error,
                    short_err_msg(&e),
                ),
            }
        }));
    }

    {
        let client = client.clone();
        let d = domain.clone();
        out.push(task(async move {
            let module = "Ana Sayfa/Sosyal";
            let url = format!("https://{d}/");
            match get_capped(&client, &url, crate::modules::http::BODY_CAP).await {
                Ok((code, body, _)) if code < 400 => {
                    let re = regex::Regex::new(
                        r#"https?://(?:www\.)?(?:twitter|x|instagram|linkedin|github|facebook|youtube|tiktok|t)\.com?/[A-Za-z0-9_./@\-]+"#,
                    )
                    .unwrap();
                    let mut found: Vec<String> = re
                        .find_iter(&body)
                        .map(|m| m.as_str().trim_end_matches(&['"', '\'', '>', ' '][..]).to_string())
                        .filter(|u| {
                            !u.contains("/intent") && !u.contains("/share") && !u.contains("plugins")
                        })
                        .collect();
                    found.sort();
                    found.dedup();
                    if found.is_empty() {
                        Finding::new(module, Category::Domain, &d, &url, Status::NotFound, "sosyal hesap bağlantısı yok")
                    } else {
                        Finding::new(
                            module,
                            Category::Domain,
                            &d,
                            &url,
                            Status::Found,
                            format!("{} bağlantı (ilk 8): {}", found.len(),
                                found.iter().take(8).cloned().collect::<Vec<_>>().join(", ")),
                        )
                    }
                }
                Ok((code, _, _)) => Finding::new(
                    module,
                    Category::Domain,
                    &d,
                    &url,
                    Status::Info,
                    format!("HTTP {code} — sayfa okunamadı"),
                ),
                Err(e) => Finding::new(
                    module,
                    Category::Domain,
                    &d,
                    &url,
                    Status::Error,
                    short_err_msg(&e),
                ),
            }
        }));
    }

    // 8) Güvenlik/bilgi dosyaları (pasif içerik okuması)
    for path in ["/robots.txt", "/sitemap.xml", "/.well-known/security.txt"] {
        let client = client.clone();
        let d = domain.clone();
        out.push(task(async move {
            let module = format!("Dosya:{path}");
            let url = format!("https://{d}{path}");
            match client.get(&url).send().await {
                Ok(r) => {
                    let code = r.status().as_u16();
                    if code == 200 {
                        let body = r.text().await.unwrap_or_default();
                        let preview: String = body.chars().take(280).collect();
                        let preview = preview.replace(['\n', '\t'], " ");
                        Finding::new(module, Category::Domain, &d, &url, Status::Info, preview)
                    } else {
                        Finding::new(
                            module,
                            Category::Domain,
                            &d,
                            &url,
                            Status::NotFound,
                            format!("HTTP {code}"),
                        )
                    }
                }
                Err(e) => {
                    Finding::new(module, Category::Domain, &d, &url, Status::Error, short_err(&e))
                }
            }
        }));
    }

    out
}

fn short_err_msg(e: &str) -> String {
    e.to_string()
}
