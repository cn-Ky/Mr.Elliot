//! Shodan InternetDB (anahtarsız, ücretsiz): bir IP için açık portlar, CPE'ler,
//! host adları, etiketler ve bilinen CVE'ler. Hedefe hiçbir paket gönderilmez —
//! veri Shodan'ın önceden topladığı kayıttır (pasif).

use crate::modules::http::short_err;
use crate::types::{task, Category, Finding, FindingTask, Status};
use serde_json::Value;

pub fn parse(j: &Value) -> Option<String> {
    let list = |k: &str, max: usize| -> Vec<String> {
        j[k].as_array()
            .map(|a| a.iter().take(max).map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())).collect())
            .unwrap_or_default()
    };
    let ports = list("ports", 60);
    let vulns = list("vulns", 25);
    let hosts = list("hostnames", 20);
    let tags = list("tags", 20);
    let cpes = list("cpes", 15);
    if ports.is_empty() && vulns.is_empty() && hosts.is_empty() && tags.is_empty() && cpes.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    if !ports.is_empty() { parts.push(format!("Açık portlar: {}", ports.join(", "))); }
    if !hosts.is_empty() { parts.push(format!("Host adları: {}", hosts.join(", "))); }
    if !tags.is_empty() { parts.push(format!("Etiketler: {}", tags.join(", "))); }
    if !cpes.is_empty() { parts.push(format!("Yazılım (CPE): {}", cpes.join(", "))); }
    if !vulns.is_empty() { parts.push(format!("Olası CVE'ler ({}): {}", j["vulns"].as_array().map(|a| a.len()).unwrap_or(0), vulns.join(", "))); }
    Some(parts.join(" | "))
}

pub fn task_for(ip: &str, client: &reqwest::Client) -> FindingTask {
    let ip = ip.to_string();
    let client = client.clone();
    task(async move {
        let module = "Shodan InternetDB (anahtarsız)";
        let url = format!("https://internetdb.shodan.io/{ip}");
        match client.get(&url).send().await {
            Ok(r) if r.status().as_u16() == 404 => Finding::new(module, Category::IpAddress, &ip, &url, Status::NotFound, "InternetDB'de kayıt yok"),
            Ok(r) if r.status().is_success() => match r.json::<Value>().await {
                Ok(j) => match parse(&j) {
                    Some(d) => Finding::new(module, Category::IpAddress, &ip, &url, Status::Found, d),
                    None => Finding::new(module, Category::IpAddress, &ip, &url, Status::NotFound, "kayıt var ama boş"),
                },
                Err(e) => Finding::new(module, Category::IpAddress, &ip, &url, Status::Error, e.to_string()),
            },
            Ok(r) => Finding::new(module, Category::IpAddress, &ip, &url, Status::Error, format!("HTTP {}", r.status().as_u16())),
            Err(e) => Finding::new(module, Category::IpAddress, &ip, &url, Status::Error, short_err(&e)),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn parses_record() {
        let j = json!({"ip":"1.2.3.4","ports":[80,443],"hostnames":["a.example.com"],"tags":["cloud"],"cpes":["cpe:/a:nginx:nginx"],"vulns":["CVE-2021-1","CVE-2021-2"]});
        let d = parse(&j).unwrap();
        assert!(d.contains("80, 443") && d.contains("a.example.com") && d.contains("CVE'ler (2)"), "{d}");
        assert!(parse(&json!({"ports":[],"vulns":[]})).is_none());
    }
}
