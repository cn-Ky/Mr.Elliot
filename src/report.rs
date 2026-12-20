//! Kendi içinde tam (tek dosya, harici kaynak yok) HTML rapor üretimi.
//! Kullanıcı açıkça "Rapor" derse diske yazılır.

use crate::types::{Finding, Status};

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// Yalnızca http(s) bağlantıları tıklanabilir yapılır (javascript: vb. engellenir).
fn safe_href(u: &str) -> Option<&str> {
    (u.starts_with("https://") || u.starts_with("http://")).then_some(u)
}

pub fn html(query: &str, module_label: &str, findings: &[Finding], version: &str, when: &str) -> String {
    let count = |s: Status| findings.iter().filter(|f| f.status == s).count();
    let mut sorted: Vec<&Finding> = findings.iter().collect();
    sorted.sort_by_key(|f| match f.status { Status::Found => 0, Status::Info => 1, Status::Error => 2, Status::NotFound => 3 });
    let mut rows = String::new();
    for f in sorted {
        let (cls, label) = match f.status {
            Status::Found => ("found", "FOUND"),
            Status::Info => ("info", "INFO"),
            Status::Error => ("err", "ERROR"),
            Status::NotFound => ("nf", "NOT FOUND"),
        };
        let link = match safe_href(&f.url) {
            Some(u) => format!("<a href=\"{0}\" rel=\"noreferrer noopener\">{0}</a>", esc(u)),
            None => String::new(),
        };
        rows.push_str(&format!(
            "<tr class=\"{cls}\"><td>{}</td><td><span class=\"b {cls}\">{label}</span></td><td>{}</td><td>{link}</td></tr>\n",
            esc(&f.module), esc(&f.detail)
        ));
    }
    format!(r#"<!doctype html>
<html lang="tr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Mr. Elliot — {q}</title>
<style>
:root{{color-scheme:dark}}
body{{margin:0;background:#0a0a0c;color:#e8e8ea;font:14px/1.5 ui-monospace,SFMono-Regular,Menlo,Consolas,monospace}}
header{{padding:28px 32px;border-bottom:2px solid #e83e3e;background:linear-gradient(#1a0508,#0a0a0c)}}
h1{{margin:0;font-size:26px;color:#e83e3e;letter-spacing:.04em}}
.meta{{color:#9a9aa2;margin-top:6px}}
.stats{{display:flex;gap:12px;flex-wrap:wrap;padding:16px 32px}}
.stat{{border:1px solid #2a2a30;border-radius:8px;padding:8px 14px;background:#111115}}
.stat b{{font-size:20px;display:block}}
table{{border-collapse:collapse;width:calc(100% - 64px);margin:0 32px 40px}}
th,td{{text-align:left;padding:7px 10px;border-bottom:1px solid #1f1f25;vertical-align:top;word-break:break-word}}
th{{color:#9a9aa2;font-weight:600}}
a{{color:#ff6b6b}}
.b{{padding:1px 8px;border-radius:99px;font-size:12px;font-weight:700}}
.b.found{{background:#12351f;color:#5adc78}}.b.info{{background:#3a3112;color:#e6c85a}}
.b.err{{background:#3a1414;color:#e85a5a}}.b.nf{{background:#1f1f25;color:#8a8a92}}
tr.nf td{{opacity:.55}}
footer{{padding:0 32px 32px;color:#7a7a82;font-size:12px}}
</style></head><body>
<header><h1>MR. ELLIOT</h1>
<div class="meta">Hedef: <b>{q}</b> · Modül: {m} · {when} · v{ver}</div></header>
<div class="stats">
<div class="stat"><b>{found}</b>FOUND</div><div class="stat"><b>{info}</b>INFO</div>
<div class="stat"><b>{err}</b>ERROR</div><div class="stat"><b>{nf}</b>NOT FOUND</div></div>
<table><thead><tr><th>Modül</th><th>Durum</th><th>Detay</th><th>Bağlantı</th></tr></thead><tbody>
{rows}</tbody></table>
<footer>Yalnızca herkese açık kaynaklardan pasif toplama. Bulguları kullanmadan önce doğrulayın ve yetkinizin olduğundan emin olun.</footer>
</body></html>
"#,
        q = esc(query), m = esc(module_label), when = esc(when), ver = esc(version),
        found = count(Status::Found), info = count(Status::Info), err = count(Status::Error), nf = count(Status::NotFound),
        rows = rows
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Category;

    #[test]
    fn report_escapes_everything() {
        let f = vec![
            Finding::new("<b>m</b>", Category::Domain, "t", "javascript:alert(1)", Status::Found, "<script>alert(1)</script>"),
            Finding::new("ok", Category::Domain, "t", "https://a.example/?q=\"x\"", Status::Info, "x"),
        ];
        let h = html("<img src=x onerror=1>", "Domain", &f, "3.0.0", "2026-01-01");
        assert!(!h.contains("<script>alert") && !h.contains("<img src=x"));
        assert!(h.contains("&lt;script&gt;") && h.contains("&lt;b&gt;m&lt;/b&gt;"));
        assert!(!h.contains("href=\"javascript:"));
        assert!(h.contains("href=\"https://a.example/?q=&quot;x&quot;\""));
    }
}
