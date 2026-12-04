//! Google DNS-over-HTTPS üzerinden kayıt sorgusu (yerel resolver/log yok).

use reqwest::Client;
use serde_json::Value;

pub async fn query(client: &Client, name: &str, rtype: &str) -> Result<Vec<String>, String> {
    let url = format!("https://dns.google/resolve?name={name}&type={rtype}");
    let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;

    let status = json["Status"].as_u64().unwrap_or(1);
    if status != 0 {
        return Ok(Vec::new());
    }

    let mut out = Vec::new();
    if let Some(answers) = json["Answer"].as_array() {
        for a in answers {
            if let Some(d) = a["data"].as_str() {
                out.push(d.to_string());
            }
        }
    }
    Ok(out)
}
