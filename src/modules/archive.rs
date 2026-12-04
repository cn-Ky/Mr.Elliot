//! Arşiv & paste modülü: Wayback CDX sorgusu + arama bağlantıları.

use crate::modules::http::{build_client, short_err};
use crate::modules::TaskCtx;
use crate::types::{task, Category, Finding, FindingTask, Status};
use serde_json::Value;

fn enc(s: &str) -> String {
    s.replace(' ', "%20").replace('"', "%22")
}

pub fn tasks(term: &str, ctx: &TaskCtx) -> Vec<FindingTask> {
    let term = term.trim().trim_start_matches("http://").trim_start_matches("https://").to_string();
    let client = build_client(&ctx.cfg);
    let mut out = Vec::new();

    // 1) Wayback CDX
    {
        let client = client.clone();
        let t = term.clone();
        out.push(task(async move {
            let module = "Wayback CDX";
            let url = format!(
                "https://web.archive.org/cdx/search/cdx?url={t}/*&output=json&fl=timestamp,original&collapse=urlkey&limit=1000"
            );
            match client.get(&url).send().await {
                Ok(r) if r.status().as_u16() == 200 => match r.json::<Value>().await {
                    Ok(v) => {
                        let rows = v.as_array().cloned().unwrap_or_default();
                        if rows.len() <= 1 {
                            return Finding::new(module, Category::Archive, &t, &url,
                                Status::NotFound, "arşivlenmiş anlık görüntü yok");
                        }
                        let sample: Vec<String> = rows
                            .iter()
                            .skip(1)
                            .take(12)
                            .filter_map(|r| r.get(1).and_then(|x| x.as_str()).map(str::to_string))
                            .collect();
                        Finding::new(module, Category::Archive, &t, &url, Status::Found,
                            format!("~{} kayıt (ilk 12): {}", rows.len() - 1, sample.join(" · ")))
                    }
                    Err(e) => Finding::new(module, Category::Archive, &t, &url, Status::Error, e.to_string()),
                },
                Ok(r) => Finding::new(module, Category::Archive, &t, &url, Status::Error,
                    format!("HTTP {}", r.status().as_u16())),
                Err(e) => Finding::new(module, Category::Archive, &t, &url, Status::Error, short_err(&e)),
            }
        }));
    }

    // 2) Bağlantı çıktıları (tarayıcıda açılır)
    for (name, url) in [
        ("archive.today", format!("https://archive.ph/{term}")),
        ("Paste Dork (Google)", format!(
            "https://www.google.com/search?q=%22{}%22%20(site:pastebin.com%20OR%20site:ghostbin.com%20OR%20site:paste.ee%20OR%20site:justpaste.it)",
            enc(&term)
        )),
        ("GitHub Code", format!(
            "https://github.com/search?q=%22{}%22&type=code",
            enc(&term)
        )),
        ("grep.app", format!("https://grep.app/search?q={}", enc(&term))),
    ] {
        let t = term.clone();
        out.push(task(async move {
            Finding::new(name, Category::Archive, &t, &url, Status::Info,
                "tarayıcıda aç (linke tıkla)")
        }));
    }

    out
}
