//! Kullanıcı adı enumeration: 46 herkese açık platformda profil varlığı.

use crate::modules::http::{build_client, polite_delay, probe};
use crate::modules::TaskCtx;
use crate::types::{task, Category, Finding, FindingTask};

const OK: &[u16] = &[200];

const SITES: &[(&str, &str, &'static [u16])] = &[
    ("GitHub", "https://github.com/{u}", OK),
    ("Reddit", "https://www.reddit.com/user/{u}", OK),
    ("X/Twitter", "https://x.com/{u}", OK),
    ("Instagram", "https://www.instagram.com/{u}/", OK),
    ("Telegram", "https://t.me/{u}", OK),
    ("GitLab", "https://gitlab.com/{u}", OK),
    ("Pastebin", "https://pastebin.com/u/{u}", OK),
    ("Steam", "https://steamcommunity.com/id/{u}", OK),
    ("Keybase", "https://keybase.io/{u}", OK),
    ("SoundCloud", "https://soundcloud.com/{u}", OK),
    ("Bandcamp", "https://bandcamp.com/{u}", OK),
    ("Behance", "https://www.behance.net/{u}", OK),
    ("Docker Hub", "https://hub.docker.com/u/{u}", OK),
    ("Chess.com", "https://www.chess.com/member/{u}", OK),
    ("Gravatar", "https://en.gravatar.com/{u}", OK),
    ("Bluesky", "https://bsky.app/profile/{u}.bsky.social", OK),
    ("Medium", "https://medium.com/@{u}", OK),
    ("Dev.to", "https://dev.to/{u}", OK),
    ("Hacker News", "https://news.ycombinator.com/user?id={u}", OK),
    ("HackerOne", "https://hackerone.com/{u}", OK),
    ("Bugcrowd", "https://bugcrowd.com/{u}", OK),
    ("TryHackMe", "https://tryhackme.com/p/{u}", OK),
    ("Spotify", "https://open.spotify.com/user/{u}", OK),
    ("Twitch", "https://www.twitch.tv/{u}", OK),
    ("YouTube", "https://www.youtube.com/@{u}", OK),
    ("Pinterest", "https://www.pinterest.com/{u}/", OK),
    ("TikTok", "https://www.tiktok.com/@{u}", OK),
    ("VK", "https://vk.com/{u}", OK),
    ("Ok.ru", "https://ok.ru/{u}", OK),
    ("Flickr", "https://www.flickr.com/people/{u}", OK),
    ("Vimeo", "https://vimeo.com/{u}", OK),
    ("Dribbble", "https://dribbble.com/{u}", OK),
    ("Patreon", "https://www.patreon.com/{u}", OK),
    ("Ko-fi", "https://ko-fi.com/{u}", OK),
    ("BuyMeACoffee", "https://buymeacoffee.com/{u}", OK),
    ("Goodreads", "https://www.goodreads.com/{u}", OK),
    ("Letterboxd", "https://letterboxd.com/{u}/", OK),
    ("Wattpad", "https://www.wattpad.com/user/{u}", OK),
    ("Slideshare", "https://www.slideshare.net/{u}", OK),
    ("SourceForge", "https://sourceforge.net/u/{u}/profile", OK),
    ("NPM", "https://www.npmjs.com/~{u}", OK),
    ("PyPI", "https://pypi.org/user/{u}/", OK),
    ("RubyGems", "https://rubygems.org/profiles/{u}", OK),
    ("Replit", "https://replit.com/@{u}", OK),
    ("Bitbucket", "https://bitbucket.org/{u}/", OK),
    ("LeetCode", "https://leetcode.com/{u}/", OK),
];

pub fn tasks(username: &str, ctx: &TaskCtx) -> Vec<FindingTask> {
    let client = build_client(&ctx.cfg);
    let user = username.trim().to_string();
    let mut out = Vec::with_capacity(SITES.len());

    for &(name, tpl, ok) in SITES {
        let client = client.clone();
        let url = tpl.replace("{u}", &user);
        let target = user.clone();
        let module = name.to_string();
        out.push(task(async move {
            polite_delay().await;
            let (status, detail) = probe(&client, &url, ok).await;
            Finding::new(module, Category::Username, target, url, status, detail)
        }));
    }
    out
}
