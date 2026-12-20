//! Kullanıcı adı enumeration: 62 herkese açık platformda profil varlığı.
//!
//! Tespit stratejisi (gerçek yanıt davranışlarıyla doğrulandı):
//! - `Status`    : 404 → yok, 200 → var (API benzeri, güvenilir siteler)
//! - `Rule`      : gövde işaretçileri (yumuşak 404 / bot duvarı / varlık)
//! - `TitleHasUser`: başlıkta kullanıcı adı geçmeli (JS kabuğu siteler)
//! - `Unreliable`: anonim istekte ayırt edilemiyor — dürüstçe bildirilir

use crate::modules::http::{build_client, extract_title, get_capped, polite_delay};
use crate::modules::TaskCtx;
use crate::types::{task, Category, Finding, FindingTask, Status};

struct Rule {
    /// Bu işaretçilerden biri gövdede → NotFound (yumuşak 404)
    nf: &'static [&'static str],
    /// Bu işaretçilerden biri gövdede → Info (bot koruması / çerez duvarı)
    inc: &'static [&'static str],
    /// Bu işaretçilerden biri gövdede → Found (kısa devre)
    ok: &'static [&'static str],
}

enum Kind {
    Status,
    Rule(Rule),
    TitleHasUser,
    Unreliable,
}

struct Site {
    name: &'static str,
    tpl: &'static str,
    kind: Kind,
}

macro_rules! s {
    ($n:literal, $t:literal) => {
        Site { name: $n, tpl: $t, kind: Kind::Status }
    };
    ($n:literal, $t:literal, title_user) => {
        Site { name: $n, tpl: $t, kind: Kind::TitleHasUser }
    };
    ($n:literal, $t:literal, nf:[$($nf:literal),*], inc:[$($inc:literal),*], ok:[$($ok:literal),*]) => {
        Site { name: $n, tpl: $t, kind: Kind::Rule(Rule { nf: &[$($nf),*], inc: &[$($inc),*], ok: &[$($ok),*] }) }
    };
    ($n:literal, $t:literal, unreliable) => {
        Site { name: $n, tpl: $t, kind: Kind::Unreliable }
    };
}

const SITES: &[Site] = &[
    s!("GitHub", "https://github.com/{u}"),
    s!("X/Twitter", "https://x.com/{u}"),
    s!("Instagram", "https://www.instagram.com/{u}/", title_user),
    s!("Telegram", "https://t.me/{u}", nf: [], inc: [], ok: ["tgme_page_photo"]),
    s!("Steam", "https://steamcommunity.com/id/{u}", nf: ["steam community :: error", "the specified profile could not be found"], inc: [], ok: []),
    s!("Twitch", "https://www.twitch.tv/{u}", title_user),
    s!("YouTube", "https://www.youtube.com/@{u}", nf: [], inc: ["consent.youtube.com", "before you continue to youtube"], ok: []),
    s!("Pinterest", "https://www.pinterest.com/{u}/", title_user),
    s!("Bluesky", "https://bsky.app/profile/{u}.bsky.social", title_user),
    s!("GitLab", "https://gitlab.com/{u}"),
    s!("Keybase", "https://keybase.io/{u}"),
    s!("SoundCloud", "https://soundcloud.com/{u}"),
    s!("Pastebin", "https://pastebin.com/u/{u}"),
    s!("Bandcamp", "https://bandcamp.com/{u}"),
    s!("Behance", "https://www.behance.net/{u}"),
    s!("Docker Hub", "https://hub.docker.com/u/{u}"),
    s!("Chess.com", "https://www.chess.com/member/{u}"),
    s!("Lichess", "https://lichess.org/@/{u}"),
    s!("Gravatar", "https://en.gravatar.com/{u}"),
    s!("Medium", "https://medium.com/@{u}"),
    s!("Dev.to", "https://dev.to/{u}"),
    s!("Hacker News", "https://news.ycombinator.com/user?id={u}"),
    s!("HackerOne", "https://hackerone.com/{u}"),
    s!("Bugcrowd", "https://bugcrowd.com/{u}"),
    s!("TryHackMe", "https://tryhackme.com/p/{u}"),
    s!("TikTok", "https://www.tiktok.com/@{u}", unreliable),
    s!("Reddit", "https://www.reddit.com/user/{u}", unreliable),
    s!("Spotify", "https://open.spotify.com/user/{u}", unreliable),
    s!("VK", "https://vk.com/{u}"),
    s!("Ok.ru", "https://ok.ru/{u}"),
    s!("Flickr", "https://www.flickr.com/people/{u}"),
    s!("Vimeo", "https://vimeo.com/{u}"),
    s!("Dribbble", "https://dribbble.com/{u}"),
    s!("Patreon", "https://www.patreon.com/{u}"),
    s!("Ko-fi", "https://ko-fi.com/{u}"),
    s!("BuyMeACoffee", "https://buymeacoffee.com/{u}"),
    s!("Linktree", "https://linktr.ee/{u}"),
    s!("Goodreads", "https://www.goodreads.com/{u}"),
    s!("Letterboxd", "https://letterboxd.com/{u}/"),
    s!("Last.fm", "https://www.last.fm/user/{u}"),
    s!("Wattpad", "https://www.wattpad.com/user/{u}"),
    s!("Slideshare", "https://www.slideshare.net/{u}"),
    s!("SourceForge", "https://sourceforge.net/u/{u}/profile"),
    s!("NPM", "https://www.npmjs.com/~{u}"),
    s!("PyPI", "https://pypi.org/user/{u}/"),
    s!("RubyGems", "https://rubygems.org/profiles/{u}"),
    s!("Replit", "https://replit.com/@{u}"),
    s!("Bitbucket", "https://bitbucket.org/{u}/"),
    s!("LeetCode", "https://leetcode.com/{u}/"),
    s!("Codewars", "https://www.codewars.com/users/{u}"),
    s!("Exercism", "https://exercism.org/profiles/{u}"),
    s!("AtCoder", "https://atcoder.jp/users/{u}"),
    s!("Kaggle", "https://www.kaggle.com/{u}"),
    s!("Hugging Face", "https://huggingface.co/{u}"),
    s!("itch.io", "https://{u}.itch.io/"),
    s!("MyAnimeList", "https://myanimelist.net/profile/{u}"),
    s!("Untappd", "https://untappd.com/user/{u}"),
    s!("Foursquare", "https://foursquare.com/{u}"),
    s!("Trello", "https://trello.com/{u}"),
    s!("Mastodon", "https://mastodon.social/@{u}"),
    s!("Cash App", "https://cash.app/${u}"),
    s!("Venmo", "https://account.venmo.com/{u}"),
];

fn verdict(site: &Site, code: u16, body: &str, user_lower: &str) -> (Status, String) {
    let title = extract_title(body);
    let title_snip = title
        .as_deref()
        .map(|t| {
            let t: String = t.chars().take(100).collect();
            format!(" — «{t}»")
        })
        .unwrap_or_default();

    match code {
        404 | 410 => (Status::NotFound, "profil sayfası yok (HTTP 404)".into()),
        401 | 403 | 429 => (
            Status::Info,
            format!("HTTP {code} — bot koruması, manuel doğrulama gerekli"),
        ),
        200 => match &site.kind {
            Kind::Unreliable => (
                Status::Info,
                "platform anonim istekte varlık/yokluk ayırt ettirmiyor — elle doğrulayın".into(),
            ),
            Kind::Status => (Status::Found, format!("profil sayfası yanıt verdi{title_snip}")),
            Kind::TitleHasUser => {
                let has = title
                    .as_deref()
                    .map(|t| t.to_lowercase().contains(user_lower))
                    .unwrap_or(false);
                if has {
                    (Status::Found, format!("başlıkta profil kimliği doğrulandı{title_snip}"))
                } else {
                    (Status::NotFound, "başlık profil kimliği içermiyor".into())
                }
            }
            Kind::Rule(r) => {
                let lower = body.to_ascii_lowercase();
                if r.nf.iter().any(|m| lower.contains(m)) {
                    return (Status::NotFound, "yumuşak 404 işareti bulundu".into());
                }
                if r.inc.iter().any(|m| lower.contains(m)) {
                    return (
                        Status::Info,
                        format!("bot/çerez duvarı — sonuç belirsiz{title_snip}"),
                    );
                }
                if r.ok.iter().any(|m| lower.contains(m)) {
                    return (Status::Found, format!("varlık işareti bulundu{title_snip}"));
                }
                (Status::Found, format!("profil sayfası yanıt verdi{title_snip}"))
            }
        },
        c => (Status::Info, format!("HTTP {c} — manuel doğrulama gerekli")),
    }
}

pub fn tasks(username: &str, ctx: &TaskCtx) -> Vec<FindingTask> {
    let client = build_client(&ctx.cfg);
    let user = username.trim().trim_start_matches('@').to_string();
    let user_lower = user.to_lowercase();
    let mut out = Vec::with_capacity(SITES.len());

    for site in SITES {
        let client = client.clone();
        let url = site.tpl.replace("{u}", &user);
        let target = user.clone();
        let module = site.name.to_string();
        let user_lower = user_lower.clone();
        out.push(task(async move {
            polite_delay().await;
            let f = match get_capped(&client, &url, crate::modules::http::BODY_CAP).await {
                Ok((code, body, _hdr)) => {
                    let (status, detail) = verdict(site, code, &body, &user_lower);
                    Finding::new(module, Category::Username, target, url, status, detail)
                }
                Err(e) => Finding::new(
                    module,
                    Category::Username,
                    target,
                    url,
                    Status::Error,
                    e,
                ),
            };
            f
        }));
    }
    // Derin profil verisi (herkese açık JSON API'leri)
    out.extend(crate::modules::profiles::tasks(&user, ctx));
    out
}
