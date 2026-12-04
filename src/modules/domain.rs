//! Domain modülü: DNS kayıtları, RDAP whois, crt.sh, güvenlik dosyaları.

use crate::modules::dns;
use crate::modules::http::{build_client, short_err};
use crate::modules::TaskCtx;
use crate::types::{task, Category, Finding, FindingTask, Status};
use serde_json::Value;

pub fn tasks(domain: &str, ctx: &TaskCtx) -> Vec<FindingTask> {
    let domain = domain
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_end_matches('/')
        .trim_start_matches("www.")
        .to_string();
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
                Ok(recs) => Finding::new(module, Category::Domain, &d, &url, Status::Info, recs.join(" | ")),
                Err(e) => Finding::new(module, Category::Domain, &d, &url, Status::Error, e),
            }
        }));
    }

    // 2) RDAP whois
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
                        Finding::new(module, Category::Domain, &d, &url, Status::Found,
                            format!("Registrar: {registrar} | NS: {} | {}",
                                ns.join(", "), events.join(", ")))
                    }
                    Err(e) => Finding::new(module, Category::Domain, &d, &url, Status::Error, e.to_string()),
                },
                Ok(r) => Finding::new(module, Category::Domain, &d, &url, Status::Error,
                    format!("HTTP {}", r.status().as_u16())),
                Err(e) => Finding::new(module, Category::Domain, &d, &url, Status::Error, short_err(&e)),
            }
        }));
    }

    // 3) crt.sh sertifika şeffaflığı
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
                                    .filter_map(|e| e["name_value"].as_str().map(str::to_string))
                                    .flat_map(|s| s.split('\n').map(str::to_string).collect::<Vec<_>>())
                                    .collect()
                            })
                            .unwrap_or_default();
                        names.sort();
                        names.dedup();
                        if names.is_empty() {
                            Finding::new(module, Category::Domain, &d, &url, Status::NotFound, "kayıt yok")
                        } else {
                            Finding::new(module, Category::Domain, &d, &url, Status::Found,
                                format!("{} benzersiz ad (ilk 25): {}",
                                    names.len(),
                                    names.iter().take(25).cloned().collect::<Vec<_>>().join(", ")))
                        }
                    }
                    Err(e) => Finding::new(module, Category::Domain, &d, &url, Status::Error, e.to_string()),
                },
                Ok(r) => {
                    let s = r.status().as_u16();
                    Finding::new(module, Category::Domain, &d, &url, Status::Error,
                        if s == 504 { "crt.sh yoğun (504), tekrar dene".into() } else { format!("HTTP {s}") })
                }
                Err(e) => Finding::new(module, Category::Domain, &d, &url, Status::Error, short_err(&e)),
            }
        }));
    }

    // 4) Güvenlik/bilgi dosyaları (pasif içerik okuması)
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
                        Finding::new(module, Category::Domain, &d, &url, Status::NotFound, format!("HTTP {code}"))
                    }
                }
                Err(e) => Finding::new(module, Category::Domain, &d, &url, Status::Error, short_err(&e)),
            }
        }));
    }

    out
}
