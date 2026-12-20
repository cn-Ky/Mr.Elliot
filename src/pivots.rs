//! Pivot: bulguların içinden yeni sorgulanabilir varlıkları (e-posta, IP,
//! kullanıcı adı) çıkarır; arayüzde tek tıkla yeni sorgu başlatılır.

use crate::modules::Tab;
use crate::types::{Finding, Status};
use regex::Regex;
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pivot {
    pub tab: Tab,
    pub value: String,
    pub count: usize,
}

fn re_email() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"[A-Za-z0-9._%+\-]{1,64}@[A-Za-z0-9\-]+(?:\.[A-Za-z0-9\-]+)*\.[A-Za-z]{2,}").unwrap())
}
fn re_ip() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\b(?:\d{1,3}\.){3}\d{1,3}\b").unwrap())
}
fn re_handle() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?:GitHub|Twitter/X|twitter|github):\s*@?([A-Za-z0-9_.\-]{1,39})").unwrap())
}

fn public_ip(ip: &Ipv4Addr) -> bool {
    !(ip.is_private() || ip.is_loopback() || ip.is_unspecified() || ip.is_link_local() || ip.is_broadcast() || ip.octets()[0] == 0)
}

/// Bulgulardan pivot adayları: en sık geçenler önce; sorgunun kendisi hariç.
pub fn extract(findings: &[Finding], query: &str) -> Vec<Pivot> {
    let q = query.trim().to_lowercase();
    let mut map: HashMap<(u8, String), usize> = HashMap::new();
    let mut bump = |tab: Tab, v: String| {
        if v.to_lowercase() != q {
            let k = (tab_rank(tab), v);
            *map.entry(k).or_insert(0) += 1;
        }
    };
    for f in findings.iter().filter(|f| matches!(f.status, Status::Found | Status::Info)) {
        for m in re_email().find_iter(&f.detail) {
            bump(Tab::Email, m.as_str().to_lowercase());
        }
        for m in re_ip().find_iter(&f.detail) {
            if let Ok(ip) = m.as_str().parse::<Ipv4Addr>() {
                if public_ip(&ip) {
                    bump(Tab::Ip, ip.to_string());
                }
            }
        }
        for c in re_handle().captures_iter(&f.detail) {
            bump(Tab::Username, c[1].to_string());
        }
    }
    let mut v: Vec<Pivot> = map
        .into_iter()
        .map(|((r, value), count)| Pivot { tab: rank_tab(r), value, count })
        .collect();
    v.sort_by(|a, b| b.count.cmp(&a.count).then(a.value.cmp(&b.value)));
    v.truncate(40);
    v
}

fn tab_rank(t: Tab) -> u8 {
    match t { Tab::Email => 0, Tab::Ip => 1, _ => 2 }
}
fn rank_tab(r: u8) -> Tab {
    match r { 0 => Tab::Email, 1 => Tab::Ip, _ => Tab::Username }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Category;

    fn f(detail: &str, st: Status) -> Finding {
        Finding::new("m", Category::Domain, "t", "", st, detail)
    }

    #[test]
    fn extracts_entities() {
        let fs = vec![
            f("İletişim: Admin@Example.com, 8.8.4.4 ve 192.168.1.1", Status::Found),
            f("mail admin@example.com | GitHub: octocat | Twitter/X: @jack", Status::Info),
            f("gizli x@y.org", Status::NotFound),
        ];
        let p = extract(&fs, "example.net");
        let email = p.iter().find(|x| x.tab == Tab::Email).unwrap();
        assert_eq!((email.value.as_str(), email.count), ("admin@example.com", 2));
        assert!(p.iter().any(|x| x.tab == Tab::Ip && x.value == "8.8.4.4"));
        assert!(!p.iter().any(|x| x.value == "192.168.1.1"), "özel IP pivot olmamalı");
        assert!(p.iter().any(|x| x.tab == Tab::Username && x.value == "octocat"));
        assert!(p.iter().any(|x| x.tab == Tab::Username && x.value == "jack"));
        assert!(!p.iter().any(|x| x.value == "x@y.org"), "NotFound'dan çıkarım yok");
        assert!(extract(&fs, "8.8.4.4").iter().all(|x| x.value != "8.8.4.4"));
    }
}
