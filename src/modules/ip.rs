//! IP modülü: geo/ASN (ip-api + ipwho.is), RDAP netblock, reverse DNS,
//! DNSBL kara liste kontrolleri, Shodan (anahtarlı).

use crate::modules::dns;
use crate::modules::http::{build_client, short_err};
use crate::modules::TaskCtx;
use crate::types::{task, Category, Finding, FindingTask, Status};
use serde_json::Value;

pub fn tasks(ip: &str, ctx: &TaskCtx) -> Vec<FindingTask> {
    let ip = ip.trim().to_string();
    let client = build_client(&ctx.cfg);
    let shodan = ctx.keys.shodan.trim().to_string();
    let mut out = Vec::new();

    // 1) ip-api.com geo/ASN/PTR (ücretsiz, anahtarsız)
    {
        let client = client.clone();
        let ip = ip.clone();
        out.push(task(async move {
            let module = "Geo/ASN (ip-api)";
            let url = format!(
                "http://ip-api.com/json/{ip}?fields=status,country,city,isp,org,as,reverse,proxy,hosting,query"
            );
            match client.get(&url).send().await {
                Ok(r) => match r.json::<Value>().await {
                    Ok(j) => {
                        let ok = j["status"].as_str() == Some("success");
                        let d = format!(
                            "Ülke: {} | Şehir: {} | ISP: {} | AS: {} | PTR: {} | Proxy: {} | Hosting: {}",
                            j["country"].as_str().unwrap_or("-"),
                            j["city"].as_str().unwrap_or("-"),
                            j["isp"].as_str().unwrap_or("-"),
                            j["as"].as_str().unwrap_or("-"),
                            j["reverse"].as_str().unwrap_or("-"),
                            j["proxy"].as_bool().unwrap_or(false),
                            j["hosting"].as_bool().unwrap_or(false)
                        );
                        Finding::new(
                            module,
                            Category::IpAddress,
                            &ip,
                            &url,
                            if ok { Status::Found } else { Status::NotFound },
                            d,
                        )
                    }
                    Err(e) => {
                        Finding::new(module, Category::IpAddress, &ip, &url, Status::Error, e.to_string())
                    }
                },
                Err(e) => {
                    Finding::new(module, Category::IpAddress, &ip, &url, Status::Error, short_err(&e))
                }
            }
        }));
    }

    // 2) ipwho.is — zengin geo (https, anahtarsız)
    {
        let client = client.clone();
        let ip = ip.clone();
        out.push(task(async move {
            let module = "Geo (ipwho.is)";
            let url = format!("https://ipwho.is/{ip}");
            match client.get(&url).send().await {
                Ok(r) => match r.json::<Value>().await {
                    Ok(j) if j["success"].as_bool().unwrap_or(false) => {
                        let d = format!(
                            "Ülke: {} {} | Bölge: {} | Şehir: {} | Koordinat: ({}, {}) | ASN: {} | Zaman dilimi: {}",
                            j["country"].as_str().unwrap_or("-"),
                            j["country_code"].as_str().unwrap_or(""),
                            j["region"].as_str().unwrap_or("-"),
                            j["city"].as_str().unwrap_or("-"),
                            j["latitude"].as_f64().unwrap_or(0.0),
                            j["longitude"].as_f64().unwrap_or(0.0),
                            j["connection"]["asn"].as_u64().map(|a| format!("AS{a}")).unwrap_or("-".into()),
                            j["timezone"]["id"].as_str().unwrap_or("-")
                        );
                        Finding::new(module, Category::IpAddress, &ip, &url, Status::Found, d)
                    }
                    Ok(_) => Finding::new(
                        module,
                        Category::IpAddress,
                        &ip,
                        &url,
                        Status::NotFound,
                        "sorgu başarısız (geçersiz IP olabilir)",
                    ),
                    Err(e) => {
                        Finding::new(module, Category::IpAddress, &ip, &url, Status::Error, e.to_string())
                    }
                },
                Err(e) => {
                    Finding::new(module, Category::IpAddress, &ip, &url, Status::Error, short_err(&e))
                }
            }
        }));
    }

    // 3) RDAP netblock
    {
        let client = client.clone();
        let ip = ip.clone();
        out.push(task(async move {
            let module = "RDAP Netblock";
            let url = format!("https://rdap.org/ip/{ip}");
            match client.get(&url).send().await {
                Ok(r) if r.status().as_u16() == 200 => match r.json::<Value>().await {
                    Ok(j) => {
                        let d = format!(
                            "Ad: {} | Ülke: {} | Aralık: {} – {}",
                            j["name"].as_str().unwrap_or("-"),
                            j["country"].as_str().unwrap_or("-"),
                            j["startAddress"].as_str().unwrap_or("-"),
                            j["endAddress"].as_str().unwrap_or("-")
                        );
                        Finding::new(module, Category::IpAddress, &ip, &url, Status::Found, d)
                    }
                    Err(e) => {
                        Finding::new(module, Category::IpAddress, &ip, &url, Status::Error, e.to_string())
                    }
                },
                Ok(r) => Finding::new(
                    module,
                    Category::IpAddress,
                    &ip,
                    &url,
                    Status::Error,
                    format!("HTTP {}", r.status().as_u16()),
                ),
                Err(e) => {
                    Finding::new(module, Category::IpAddress, &ip, &url, Status::Error, short_err(&e))
                }
            }
        }));
    }

    // 4) Reverse DNS (PTR)
    {
        let client = client.clone();
        let ip = ip.clone();
        out.push(task(async move {
            let module = "Reverse DNS";
            let parts: Result<Vec<u8>, _> = ip.split('.').map(|x| x.parse::<u8>()).collect();
            let rev = match parts {
                Ok(p) if p.len() == 4 => format!("{}.{}.{}.{}.in-addr.arpa", p[3], p[2], p[1], p[0]),
                _ => {
                    return Finding::new(
                        module,
                        Category::IpAddress,
                        &ip,
                        "",
                        Status::NotFound,
                        "IPv4 değil",
                    )
                }
            };
            let url = format!("https://dns.google/resolve?name={rev}&type=PTR");
            match dns::query(&client, &rev, "PTR").await {
                Ok(recs) if recs.is_empty() => {
                    Finding::new(module, Category::IpAddress, &ip, &url, Status::NotFound, "PTR yok")
                }
                Ok(recs) => {
                    Finding::new(module, Category::IpAddress, &ip, &url, Status::Found, recs.join(", "))
                }
                Err(e) => Finding::new(module, Category::IpAddress, &ip, &url, Status::Error, e),
            }
        }));
    }

    // 5) DNSBL kara liste kontrolü (DNS üzerinden, pasif)
    {
        let client = client.clone();
        let ip = ip.clone();
        out.push(task(async move {
            let module = "DNSBL Kara Liste";
            let parts: Result<Vec<u8>, _> = ip.split('.').map(|x| x.parse::<u8>()).collect();
            let rev = match parts {
                Ok(p) if p.len() == 4 => {
                    format!("{}.{}.{}.{}", p[3], p[2], p[1], p[0])
                }
                _ => {
                    return Finding::new(
                        module,
                        Category::IpAddress,
                        &ip,
                        "",
                        Status::NotFound,
                        "IPv4 değil — DNSBL kontrolü atlandı",
                    )
                }
            };
            let mut listed: Vec<String> = Vec::new();
            let mut errors: usize = 0;
            for (list, disp) in [
                ("dnsbl.dronebl.org", "DroneBL"),
                ("bl.spamcop.net", "SpamCop"),
                ("dnsbl.sorbs.net", "SORBS"),
            ] {
                let name = format!("{rev}.{list}");
                match dns::query(&client, &name, "A").await {
                    Ok(recs) if !recs.is_empty() => listed.push(format!(
                        "{disp} [{}]",
                        recs.iter().take(2).cloned().collect::<Vec<_>>().join(",")
                    )),
                    Ok(_) => {}
                    Err(_) => errors += 1,
                }
            }
            let url = "https://dnsbl.info/dnsbl-list.asp".to_string();
            if listed.is_empty() && errors == 3 {
                Finding::new(module, Category::IpAddress, &ip, &url, Status::Error, "tüm DNSBL sorguları başarısız")
            } else if listed.is_empty() {
                Finding::new(
                    module,
                    Category::IpAddress,
                    &ip,
                    &url,
                    Status::NotFound,
                    "kontrol edilen listelerde kayıtlı değil (DroneBL, SpamCop, SORBS)",
                )
            } else {
                Finding::new(
                    module,
                    Category::IpAddress,
                    &ip,
                    &url,
                    Status::Found,
                    format!("LİSTELİ: {}", listed.join(", ")),
                )
            }
        }));
    }

    // 6) Shodan (opsiyonel anahtar)
    {
        let client = client.clone();
        let ip = ip.clone();
        out.push(task(async move {
            let module = "Shodan";
            if shodan.is_empty() {
                return Finding::new(
                    module,
                    Category::IpAddress,
                    &ip,
                    "https://shodan.io",
                    Status::Info,
                    "API anahtarı girilmedi — sorgu atlandı (Ayarlar)",
                );
            }
            let req_url = format!("https://api.shodan.io/shodan/host/{ip}?key={shodan}");
            let disp = format!("https://api.shodan.io/shodan/host/{ip}");
            match client.get(&req_url).send().await {
                Ok(r) => match r.status().as_u16() {
                    200 => match r.json::<Value>().await {
                        Ok(j) => {
                            let ports: Vec<String> = j["ports"]
                                .as_array()
                                .map(|a| {
                                    a.iter()
                                        .filter_map(|v| v.as_u64().map(|x| x.to_string()))
                                        .collect()
                                })
                                .unwrap_or_default();
                            let hosts: Vec<String> = j["hostnames"]
                                .as_array()
                                .map(|a| {
                                    a.iter()
                                        .filter_map(|v| v.as_str().map(str::to_string))
                                        .collect()
                                })
                                .unwrap_or_default();
                            Finding::new(
                                module,
                                Category::IpAddress,
                                &ip,
                                &disp,
                                Status::Found,
                                format!(
                                    "Org: {} | Portlar: {} | Host: {}",
                                    j["org"].as_str().unwrap_or("-"),
                                    ports.join(","),
                                    hosts.join(",")
                                ),
                            )
                        }
                        Err(e) => {
                            Finding::new(module, Category::IpAddress, &ip, &disp, Status::Error, e.to_string())
                        }
                    },
                    401 => {
                        Finding::new(module, Category::IpAddress, &ip, &disp, Status::Error, "geçersiz anahtar (401)")
                    }
                    404 => {
                        Finding::new(module, Category::IpAddress, &ip, &disp, Status::NotFound, "Shodan kaydı yok")
                    }
                    s => Finding::new(
                        module,
                        Category::IpAddress,
                        &ip,
                        &disp,
                        Status::Error,
                        format!("HTTP {s}"),
                    ),
                },
                Err(e) => {
                    Finding::new(module, Category::IpAddress, &ip, &disp, Status::Error, short_err(&e))
                }
            }
        }));
    }

    // Shodan InternetDB (anahtarsız): portlar, CVE, host adları
    out.push(crate::modules::internetdb::task_for(&ip, &client));

    out
}
