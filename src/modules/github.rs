//! GitHub modülü: profil, commit e-postası sızıntısı, gist ve repo özeti.

use crate::modules::http::{build_client, short_err};
use crate::modules::TaskCtx;
use crate::types::{task, Category, Finding, FindingTask, Status};
use serde_json::Value;

fn authed(rb: reqwest::RequestBuilder, token: &str) -> reqwest::RequestBuilder {
    if token.is_empty() {
        rb
    } else {
        rb.bearer_auth(token)
    }
}

pub fn tasks(user: &str, ctx: &TaskCtx) -> Vec<FindingTask> {
    let user = user.trim().trim_start_matches('@').to_string();
    let client = build_client(&ctx.cfg);
    let token = ctx.keys.github_token.trim().to_string();
    let mut out = Vec::new();

    // 1) Profil
    {
        let client = client.clone();
        let token = token.clone();
        let user = user.clone();
        out.push(task(async move {
            let module = "GitHub Profil";
            let url = format!("https://api.github.com/users/{user}");
            match authed(client.get(&url), &token).send().await {
                Ok(r) if r.status().as_u16() == 200 => {
                    let j: Value = r.json().await.unwrap_or_default();
                    let d = format!(
                        "İsim: {} | Bio: {} | Repo: {} | Takipçi: {} | Konum: {} | Firma: {}",
                        j["name"].as_str().unwrap_or("-"),
                        j["bio"].as_str().unwrap_or("-"),
                        j["public_repos"].as_u64().unwrap_or(0),
                        j["followers"].as_u64().unwrap_or(0),
                        j["location"].as_str().unwrap_or("-"),
                        j["company"].as_str().unwrap_or("-")
                    );
                    Finding::new(module, Category::Github, &user, &url, Status::Found, d)
                }
                Ok(r) if r.status().as_u16() == 404 => {
                    Finding::new(module, Category::Github, &user, &url, Status::NotFound, "kullanıcı yok")
                }
                Ok(r) if r.status().as_u16() == 403 => {
                    Finding::new(module, Category::Github, &user, &url, Status::Info,
                        "hız limiti (403) — GitHub token'ı ekleyerek 60/s → 500/s çıkar")
                }
                Ok(r) => Finding::new(module, Category::Github, &user, &url, Status::Error,
                    format!("HTTP {}", r.status().as_u16())),
                Err(e) => Finding::new(module, Category::Github, &user, &url, Status::Error, short_err(&e)),
            }
        }));
    }

    // 2) Commit e-postası sızıntısı (public events)
    {
        let client = client.clone();
        let token = token.clone();
        let user = user.clone();
        out.push(task(async move {
            let module = "GitHub E-posta";
            let url = format!("https://api.github.com/users/{user}/events/public?per_page=100");
            match authed(client.get(&url), &token).send().await {
                Ok(r) if r.status().as_u16() == 200 => {
                    let events: Value = r.json().await.unwrap_or_default();
                    let mut emails = std::collections::BTreeSet::new();
                    if let Some(arr) = events.as_array() {
                        for ev in arr {
                            if let Some(commits) = ev["payload"]["commits"].as_array() {
                                for c in commits {
                                    if let Some(em) = c["author"]["email"].as_str() {
                                        if !em.contains("noreply") {
                                            emails.insert(em.to_string());
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if emails.is_empty() {
                        Finding::new(module, Category::Github, &user, &url, Status::NotFound,
                            "son 100 olayda commit e-postası bulunamadı")
                    } else {
                        Finding::new(module, Category::Github, &user, &url, Status::Found,
                            emails.into_iter().collect::<Vec<_>>().join(", "))
                    }
                }
                Ok(r) => Finding::new(module, Category::Github, &user, &url, Status::Error,
                    format!("HTTP {}", r.status().as_u16())),
                Err(e) => Finding::new(module, Category::Github, &user, &url, Status::Error, short_err(&e)),
            }
        }));
    }

    // 3) Gist özeti
    {
        let client = client.clone();
        let token = token.clone();
        let user = user.clone();
        out.push(task(async move {
            let module = "GitHub Gists";
            let url = format!("https://api.github.com/users/{user}/gists?per_page=20");
            match authed(client.get(&url), &token).send().await {
                Ok(r) if r.status().as_u16() == 200 => {
                    let gists: Value = r.json().await.unwrap_or_default();
                    let count = gists.as_array().map_or(0, |a| a.len());
                    Finding::new(module, Category::Github, &user, &url,
                        if count > 0 { Status::Found } else { Status::NotFound },
                        format!("{count} gist"))
                }
                Ok(r) => Finding::new(module, Category::Github, &user, &url, Status::Error,
                    format!("HTTP {}", r.status().as_u16())),
                Err(e) => Finding::new(module, Category::Github, &user, &url, Status::Error, short_err(&e)),
            }
        }));
    }

    // 4) Public SSH anahtarları
    {
        let client = client.clone();
        let token = token.clone();
        let user = user.clone();
        out.push(task(async move {
            let module = "GitHub SSH Anahtarları";
            let url = format!("https://api.github.com/users/{user}/keys");
            match authed(client.get(&url), &token).send().await {
                Ok(r) if r.status().as_u16() == 200 => {
                    let keys: Value = r.json().await.unwrap_or_default();
                    let items: Vec<String> = keys
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|k| {
                                    let key = k["key"].as_str()?;
                                    let kind = if key.starts_with("ssh-ed25519") {
                                        "ed25519"
                                    } else if key.starts_with("ssh-rsa") {
                                        "RSA"
                                    } else if key.starts_with("ecdsa") {
                                        "ECDSA"
                                    } else {
                                        "?"
                                    };
                                    // Anahtarın son 16 karakteri parmak izi ipucu verir
                                    let tail: String = key.chars().rev().take(16).collect::<Vec<_>>().into_iter().rev().collect();
                                    Some(format!("[{kind} …{tail}]"))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    if items.is_empty() {
                        Finding::new(module, Category::Github, &user, &url, Status::NotFound,
                            "public SSH anahtarı yok")
                    } else {
                        Finding::new(module, Category::Github, &user, &url, Status::Found,
                            format!("{} anahtar: {}", items.len(), items.join(", ")))
                    }
                }
                Ok(r) => Finding::new(module, Category::Github, &user, &url, Status::Error,
                    format!("HTTP {}", r.status().as_u16())),
                Err(e) => Finding::new(module, Category::Github, &user, &url, Status::Error, short_err(&e)),
            }
        }));
    }

    // 5) Organizasyonlar
    {
        let client = client.clone();
        let token = token.clone();
        let user = user.clone();
        out.push(task(async move {
            let module = "GitHub Organizasyonları";
            let url = format!("https://api.github.com/users/{user}/orgs?per_page=50");
            match authed(client.get(&url), &token).send().await {
                Ok(r) if r.status().as_u16() == 200 => {
                    let orgs: Value = r.json().await.unwrap_or_default();
                    let logins: Vec<String> = orgs
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|o| o["login"].as_str().map(str::to_string))
                                .collect()
                        })
                        .unwrap_or_default();
                    if logins.is_empty() {
                        Finding::new(module, Category::Github, &user, &url, Status::NotFound,
                            "organizasyon üyeliği yok")
                    } else {
                        Finding::new(module, Category::Github, &user, &url, Status::Found,
                            format!("{} org: {}", logins.len(), logins.join(", ")))
                    }
                }
                Ok(r) => Finding::new(module, Category::Github, &user, &url, Status::Error,
                    format!("HTTP {}", r.status().as_u16())),
                Err(e) => Finding::new(module, Category::Github, &user, &url, Status::Error, short_err(&e)),
            }
        }));
    }

    // 6) Repo özeti (yıldız sıralı ilk 10)
    {
        let client = client.clone();
        let token = token.clone();
        let user = user.clone();
        out.push(task(async move {
            let module = "GitHub Repoları";
            let url = format!("https://api.github.com/users/{user}/repos?per_page=100&sort=updated");
            match authed(client.get(&url), &token).send().await {
                Ok(r) if r.status().as_u16() == 200 => {
                    let repos: Value = r.json().await.unwrap_or_default();
                    let mut items: Vec<(u64, String)> = repos
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|rp| {
                                    Some((
                                        rp["stargazers_count"].as_u64().unwrap_or(0),
                                        rp["name"].as_str()?.to_string(),
                                    ))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    items.sort_by(|a, b| b.0.cmp(&a.0));
                    let summary: Vec<String> = items
                        .iter()
                        .take(10)
                        .map(|(s, n)| format!("{n}(★{s})"))
                        .collect();
                    if items.is_empty() {
                        Finding::new(module, Category::Github, &user, &url, Status::NotFound, "repo yok")
                    } else {
                        Finding::new(module, Category::Github, &user, &url, Status::Found,
                            format!("{} repo (ilk 10): {}", items.len(), summary.join(", ")))
                    }
                }
                Ok(r) => Finding::new(module, Category::Github, &user, &url, Status::Error,
                    format!("HTTP {}", r.status().as_u16())),
                Err(e) => Finding::new(module, Category::Github, &user, &url, Status::Error, short_err(&e)),
            }
        }));
    }

    out
}
