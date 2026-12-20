//! Akıllı tarama: girdinin türünü otomatik tanır ve ilgili tüm modülleri çalıştırır.

use super::{crypto, Tab};

/// Girdiyi sınıflandırır; birden fazla yorum mümkünse hepsi döner (ilki en olası).
pub fn detect(input: &str) -> Vec<Tab> {
    let s = input.trim();
    if s.is_empty() {
        return vec![];
    }
    if crypto::detect(s).is_some() {
        return vec![Tab::Crypto];
    }
    if s.starts_with('+') && s[1..].chars().all(|c| c.is_ascii_digit() || matches!(c, ' ' | '-' | '(' | ')')) && s.len() >= 8 {
        return vec![Tab::Phone];
    }
    if s.parse::<std::net::IpAddr>().is_ok() {
        return vec![Tab::Ip];
    }
    if s.starts_with('/') || s.starts_with("~/") || (s.len() > 2 && s.as_bytes()[1] == b':' && s.contains(['\\', '/']))
        || [".jpg", ".jpeg", ".png", ".heic", ".tif", ".tiff", ".webp"].iter().any(|e| s.to_lowercase().ends_with(e))
    {
        return vec![Tab::Image];
    }
    if let Some((local, dom)) = s.split_once('@') {
        if !local.is_empty() && !local.contains(char::is_whitespace) && is_domain(dom) {
            // e-posta: yerel kısım aynı zamanda olası kullanıcı adıdır
            return vec![Tab::Email, Tab::Domain];
        }
    }
    if s.starts_with("http://") || s.starts_with("https://") {
        return vec![Tab::Archive, Tab::Domain];
    }
    if is_domain(s) {
        return vec![Tab::Domain, Tab::Archive];
    }
    if super::profiles::valid_handle(s.trim_start_matches('@')) {
        return vec![Tab::Username, Tab::Github];
    }
    vec![]
}

/// Tür için hedefi uyarlar: e-postadan alan adı, URL'den host.
pub fn target_for(kind: Tab, input: &str) -> String {
    let s = input.trim();
    match kind {
        Tab::Domain => {
            let host = s.split_once("://").map(|(_, r)| r).unwrap_or(s);
            let host = host.split(['/', '?', '#']).next().unwrap_or(host);
            host.rsplit('@').next().unwrap_or(host).split(':').next().unwrap_or(host).to_string()
        }
        _ => s.to_string(),
    }
}

fn is_domain(s: &str) -> bool {
    let labels: Vec<&str> = s.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|l| !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-')
            && l.chars().all(|c| c.is_alphanumeric() || c == '-'))
        && labels.last().map(|t| t.len() >= 2 && t.chars().all(|c| c.is_alphabetic())).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn targets_are_adapted() {
        assert_eq!(target_for(Tab::Domain, "a@example.com"), "example.com");
        assert_eq!(target_for(Tab::Domain, "https://sub.example.com:8080/x?y=1"), "sub.example.com");
        assert_eq!(target_for(Tab::Email, "a@example.com"), "a@example.com");
    }

    #[test]
    fn classifies_inputs() {
        assert_eq!(detect("1.1.1.1"), vec![Tab::Ip]);
        assert_eq!(detect("2606:4700:4700::1111"), vec![Tab::Ip]);
        assert_eq!(detect("example.com"), vec![Tab::Domain, Tab::Archive]);
        assert_eq!(detect("sub.example.co.uk"), vec![Tab::Domain, Tab::Archive]);
        assert_eq!(detect("a@example.com"), vec![Tab::Email, Tab::Domain]);
        assert_eq!(detect("+905551234567"), vec![Tab::Phone]);
        assert_eq!(detect("+90 555 123 45 67"), vec![Tab::Phone]);
        assert_eq!(detect("torvalds"), vec![Tab::Username, Tab::Github]);
        assert_eq!(detect("@mr_robot"), vec![Tab::Username, Tab::Github]);
        assert_eq!(detect("https://example.com/x"), vec![Tab::Archive, Tab::Domain]);
        assert_eq!(detect("/home/u/foto.jpg"), vec![Tab::Image]);
        assert_eq!(detect("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"), vec![Tab::Crypto]);
        assert!(detect("").is_empty());
        assert!(detect("two words").is_empty());
    }
}
