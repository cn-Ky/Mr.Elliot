//! Profil derinleştirme: kullanıcı adı taramasında "var/yok"un ötesine geçip,
//! herkese açık JSON API'lerinden gerçek profil verisi çıkarır
//! (oluşturulma tarihi, konum, bio, bağlı hesaplar, takipçi sayıları…).
//!
//! Her kaynak için ayrıştırıcı saf bir fonksiyondur (`fn(&Value) -> Option<String>`),
//! böylece ağ olmadan örnek yanıtlarla test edilir.

use super::util::{clip, date_part, fmt_millis, fmt_unix, join_parts, text};
use crate::modules::http::{build_client, short_err};
use crate::modules::TaskCtx;
use crate::types::{task, Category, Finding, FindingTask, Status};
use serde_json::Value;

struct Source {
    name: &'static str,
    /// `{u}` kullanıcı adıyla değiştirilir
    api: &'static str,
    /// İnsanın açacağı profil bağlantısı
    page: &'static str,
    parse: fn(&Value) -> Option<String>,
}

const SOURCES: &[Source] = &[
    Source { name: "Profil · Reddit", api: "https://www.reddit.com/user/{u}/about.json", page: "https://www.reddit.com/user/{u}", parse: reddit },
    Source { name: "Profil · Hacker News", api: "https://hacker-news.firebaseio.com/v0/user/{u}.json", page: "https://news.ycombinator.com/user?id={u}", parse: hackernews },
    Source { name: "Profil · GitLab", api: "https://gitlab.com/api/v4/users?username={u}", page: "https://gitlab.com/{u}", parse: gitlab },
    Source { name: "Profil · Keybase", api: "https://keybase.io/_/api/1.0/user/lookup.json?usernames={u}&fields=basics,profile,proofs_summary", page: "https://keybase.io/{u}", parse: keybase },
    Source { name: "Profil · Docker Hub", api: "https://hub.docker.com/v2/users/{u}/", page: "https://hub.docker.com/u/{u}", parse: dockerhub },
    Source { name: "Profil · Lichess", api: "https://lichess.org/api/user/{u}", page: "https://lichess.org/@/{u}", parse: lichess },
    Source { name: "Profil · Chess.com", api: "https://api.chess.com/pub/player/{u}", page: "https://www.chess.com/member/{u}", parse: chesscom },
    Source { name: "Profil · Codeberg", api: "https://codeberg.org/api/v1/users/{u}", page: "https://codeberg.org/{u}", parse: gitea },
    Source { name: "Profil · DEV", api: "https://dev.to/api/users/by_username?url={u}", page: "https://dev.to/{u}", parse: devto },
    Source { name: "Profil · Bluesky", api: "https://public.api.bsky.app/xrpc/app.bsky.actor.getProfile?actor={u}.bsky.social", page: "https://bsky.app/profile/{u}.bsky.social", parse: bluesky },
];

/// Kullanıcı adı güvenli mi (URL'ye gömülebilir)? Boşluk/slash/sorgu karakterleri reddedilir.
pub fn valid_handle(u: &str) -> bool {
    !u.is_empty()
        && u.len() <= 64
        && u.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

pub fn tasks(user: &str, ctx: &TaskCtx) -> Vec<FindingTask> {
    let user = user.trim().trim_start_matches('@').to_string();
    if !valid_handle(&user) {
        return Vec::new();
    }
    let client = build_client(&ctx.cfg);
    SOURCES
        .iter()
        .map(|src| {
            let client = client.clone();
            let user = user.clone();
            task(async move {
                let api = src.api.replace("{u}", &user);
                let page = src.page.replace("{u}", &user);
                let mk = |status, detail: String| {
                    Finding::new(src.name, Category::Username, &user, &page, status, detail)
                };
                crate::modules::http::polite_delay().await;
                match client.get(&api).send().await {
                    Ok(r) => {
                        let code = r.status().as_u16();
                        if code == 404 || code == 400 {
                            return mk(Status::NotFound, "profil yok".into());
                        }
                        if code == 403 || code == 429 {
                            return mk(Status::Info, format!("API erişimi kısıtlı (HTTP {code}) — bot koruması/istek sınırı"));
                        }
                        if code >= 400 {
                            return mk(Status::Error, format!("HTTP {code}"));
                        }
                        match r.json::<Value>().await {
                            Ok(j) => match (src.parse)(&j) {
                                Some(d) => mk(Status::Found, d),
                                None => mk(Status::NotFound, "profil yok".into()),
                            },
                            Err(e) => mk(Status::Error, format!("yanıt okunamadı: {e}")),
                        }
                    }
                    Err(e) => mk(Status::Error, short_err(&e)),
                }
            })
        })
        .collect()
}

// ───────────────────────── ayrıştırıcılar ─────────────────────────

fn num(v: &Value, k: &str) -> Option<String> {
    v[k].as_i64().map(|n| n.to_string())
}

pub fn reddit(j: &Value) -> Option<String> {
    let d = &j["data"];
    let name = text(d, "name")?;
    Some(join_parts(vec![
        ("Kullanıcı", Some(format!("u/{name}"))),
        ("Hesap açılışı", d["created_utc"].as_f64().map(|t| fmt_unix(t as i64))),
        ("Gönderi karması", num(d, "link_karma")),
        ("Yorum karması", num(d, "comment_karma")),
        ("Bio", d["subreddit"]["public_description"].as_str().map(|s| clip(s, 160))),
    ]))
}

pub fn hackernews(j: &Value) -> Option<String> {
    if j.is_null() {
        return None;
    }
    let id = text(j, "id")?;
    Some(join_parts(vec![
        ("Kullanıcı", Some(id.to_string())),
        ("Hesap açılışı", j["created"].as_i64().map(fmt_unix)),
        ("Karma", num(j, "karma")),
        ("Hakkında", j["about"].as_str().map(|s| clip(&strip_tags(s), 200))),
    ]))
}

pub fn gitlab(j: &Value) -> Option<String> {
    let u = j.as_array()?.first()?;
    Some(join_parts(vec![
        ("Ad", text(u, "name").map(str::to_string)),
        ("Kullanıcı", text(u, "username").map(str::to_string)),
        ("Durum", text(u, "state").map(str::to_string)),
        ("Profil", text(u, "web_url").map(str::to_string)),
    ]))
}

pub fn keybase(j: &Value) -> Option<String> {
    let them = j["them"].as_array()?.first()?;
    if them.is_null() {
        return None;
    }
    let proofs: Vec<String> = them["proofs_summary"]["all"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    Some(format!("{}:{}", p["proof_type"].as_str()?, p["nametag"].as_str()?))
                })
                .collect()
        })
        .unwrap_or_default();
    Some(join_parts(vec![
        ("Ad", text(&them["profile"], "full_name").map(str::to_string)),
        ("Konum", text(&them["profile"], "location").map(str::to_string)),
        ("Bio", text(&them["profile"], "bio").map(|s| clip(s, 160))),
        ("Doğrulanmış hesaplar", (!proofs.is_empty()).then(|| proofs.join(", "))),
    ]))
}

pub fn dockerhub(j: &Value) -> Option<String> {
    let u = text(j, "username")?;
    Some(join_parts(vec![
        ("Kullanıcı", Some(u.to_string())),
        ("Ad", text(j, "full_name").map(str::to_string)),
        ("Konum", text(j, "location").map(str::to_string)),
        ("Şirket", text(j, "company").map(str::to_string)),
        ("Katılım", text(j, "date_joined").map(date_part)),
        ("Tür", text(j, "type").map(str::to_string)),
    ]))
}

pub fn lichess(j: &Value) -> Option<String> {
    let u = text(j, "username")?;
    let p = &j["profile"];
    Some(join_parts(vec![
        ("Kullanıcı", Some(u.to_string())),
        ("Gerçek ad", text(p, "realName").map(str::to_string)),
        ("Konum", text(p, "location").map(str::to_string)),
        ("Ülke", text(p, "country").map(str::to_string)),
        ("Bio", text(p, "bio").map(|s| clip(s, 160))),
        ("Hesap açılışı", j["createdAt"].as_i64().map(fmt_millis)),
        ("Oyun sayısı", j["count"]["all"].as_i64().map(|n| n.to_string())),
    ]))
}

pub fn chesscom(j: &Value) -> Option<String> {
    let u = text(j, "username")?;
    Some(join_parts(vec![
        ("Kullanıcı", Some(u.to_string())),
        ("Ad", text(j, "name").map(str::to_string)),
        ("Konum", text(j, "location").map(str::to_string)),
        ("Ülke", text(j, "country").and_then(|c| c.rsplit('/').next()).map(str::to_string)),
        ("Katılım", j["joined"].as_i64().map(fmt_unix)),
        ("Son çevrimiçi", j["last_online"].as_i64().map(fmt_unix)),
        ("Takipçi", num(j, "followers")),
    ]))
}

/// Gitea/Forgejo (Codeberg) kullanıcı nesnesi.
pub fn gitea(j: &Value) -> Option<String> {
    let u = text(j, "login")?;
    Some(join_parts(vec![
        ("Kullanıcı", Some(u.to_string())),
        ("Ad", text(j, "full_name").map(str::to_string)),
        ("Konum", text(j, "location").map(str::to_string)),
        ("Web", text(j, "website").map(str::to_string)),
        ("Bio", text(j, "description").map(|s| clip(s, 160))),
        ("Katılım", text(j, "created").map(date_part)),
        ("Takipçi", num(j, "followers_count")),
    ]))
}

pub fn devto(j: &Value) -> Option<String> {
    let u = text(j, "username")?;
    Some(join_parts(vec![
        ("Kullanıcı", Some(u.to_string())),
        ("Ad", text(j, "name").map(str::to_string)),
        ("Konum", text(j, "location").map(str::to_string)),
        ("Özet", text(j, "summary").map(|s| clip(s, 160))),
        ("GitHub", text(j, "github_username").map(str::to_string)),
        ("Twitter/X", text(j, "twitter_username").map(str::to_string)),
        ("Web", text(j, "website_url").map(str::to_string)),
        ("Katılım", text(j, "joined_at").map(str::to_string)),
    ]))
}

pub fn bluesky(j: &Value) -> Option<String> {
    let h = text(j, "handle")?;
    Some(join_parts(vec![
        ("Handle", Some(h.to_string())),
        ("Görünen ad", text(j, "displayName").map(str::to_string)),
        ("Bio", text(j, "description").map(|s| clip(s, 160))),
        ("Takipçi", num(j, "followersCount")),
        ("Takip", num(j, "followsCount")),
        ("Gönderi", num(j, "postsCount")),
        ("Hesap açılışı", text(j, "createdAt").map(date_part)),
        ("DID", text(j, "did").map(str::to_string)),
    ]))
}

/// HN "about" alanındaki basit HTML etiketlerini ve varlıklarını temizler.
fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&#x2F;", "/").replace("&amp;", "&").replace("&quot;", "\"").replace("&#x27;", "'")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn handle_validation() {
        assert!(valid_handle("mr_robot.01"));
        assert!(!valid_handle("a b"));
        assert!(!valid_handle("a/b"));
        assert!(!valid_handle("a?x=1"));
        assert!(!valid_handle(""));
    }

    #[test]
    fn reddit_profile() {
        let j = json!({"kind":"t2","data":{"name":"spez","created_utc":1118030400.0,"link_karma":100,"comment_karma":200,"subreddit":{"public_description":"hi"}}});
        let d = reddit(&j).unwrap();
        assert!(d.contains("u/spez") && d.contains("2005-06-06") && d.contains("Yorum karması: 200"), "{d}");
        assert!(reddit(&json!({"error":404})).is_none());
    }

    #[test]
    fn hn_profile_and_null() {
        let j = json!({"id":"pg","created":1160418111,"karma":157316,"about":"Bug <i>fixer</i> &amp; writer"});
        let d = hackernews(&j).unwrap();
        assert!(d.contains("2006-10-09") && d.contains("Bug fixer & writer"), "{d}");
        assert!(hackernews(&Value::Null).is_none());
    }

    #[test]
    fn gitlab_empty_vs_hit() {
        assert!(gitlab(&json!([])).is_none());
        let d = gitlab(&json!([{"name":"A B","username":"ab","state":"active","web_url":"https://gitlab.com/ab"}])).unwrap();
        assert!(d.contains("Ad: A B") && d.contains("gitlab.com/ab"));
    }

    #[test]
    fn keybase_proofs() {
        assert!(keybase(&json!({"them":[null]})).is_none());
        let j = json!({"them":[{"profile":{"full_name":"X Y","location":"Berlin","bio":"b"},
            "proofs_summary":{"all":[{"proof_type":"twitter","nametag":"xy"},{"proof_type":"github","nametag":"xyz"}]}}]});
        let d = keybase(&j).unwrap();
        assert!(d.contains("Berlin") && d.contains("twitter:xy, github:xyz"), "{d}");
    }

    #[test]
    fn misc_profiles() {
        let d = dockerhub(&json!({"username":"u","full_name":"F","date_joined":"2015-03-01T10:00:00Z","type":"User"})).unwrap();
        assert!(d.contains("Katılım: 2015-03-01"));
        let d = lichess(&json!({"username":"L","createdAt":1700000000000i64,"profile":{"country":"TR","bio":"x"},"count":{"all":42}})).unwrap();
        assert!(d.contains("2023-11-14") && d.contains("Oyun sayısı: 42"));
        let d = chesscom(&json!({"username":"c","country":"https://api.chess.com/pub/country/TR","joined":1700000000,"followers":3})).unwrap();
        assert!(d.contains("Ülke: TR") && d.contains("Takipçi: 3"));
        let d = gitea(&json!({"login":"g","website":"https://g.dev","created":"2021-05-05T00:00:00Z"})).unwrap();
        assert!(d.contains("https://g.dev") && d.contains("2021-05-05"));
        let d = devto(&json!({"username":"d","github_username":"gh","twitter_username":"tw"})).unwrap();
        assert!(d.contains("GitHub: gh") && d.contains("Twitter/X: tw"));
        let d = bluesky(&json!({"handle":"a.bsky.social","followersCount":5,"createdAt":"2023-04-01T00:00:00.000Z"})).unwrap();
        assert!(d.contains("2023-04-01") && d.contains("Takipçi: 5"));
        assert!(bluesky(&json!({"error":"InvalidRequest"})).is_none());
    }
}
