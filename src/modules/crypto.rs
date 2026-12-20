//! Kripto adres modülü: Bitcoin (Blockstream herkese açık API) ve Ethereum
//! (doğrulama + gezgin bağlantıları). Anahtarsız, pasif.

use super::util::fmt_unix;
use crate::modules::http::{build_client, short_err};
use crate::modules::TaskCtx;
use crate::types::{task, Category, Finding, FindingTask, Status};
use serde_json::Value;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Chain {
    Bitcoin,
    Ethereum,
}

/// Adres biçimine göre zincir tahmini (sağlama toplamı doğrulaması yapılmaz).
pub fn detect(addr: &str) -> Option<Chain> {
    let a = addr.trim();
    let is_eth = a.len() == 42
        && a.starts_with("0x")
        && a[2..].chars().all(|c| c.is_ascii_hexdigit());
    if is_eth {
        return Some(Chain::Ethereum);
    }
    const B58: &str = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    let legacy = (26..=35).contains(&a.len())
        && (a.starts_with('1') || a.starts_with('3'))
        && a.chars().all(|c| B58.contains(c));
    let lower = a.to_ascii_lowercase();
    let bech = (lower.starts_with("bc1q") && (42..=62).contains(&a.len())
        || lower.starts_with("bc1p") && a.len() == 62)
        && lower[3..].chars().all(|c| "qpzry9x8gf2tvdw0s3jn54khce6mua7l".contains(c));
    (legacy || bech).then_some(Chain::Bitcoin)
}

/// Satoshi → "0.12345678 BTC"
pub fn btc(sat: i64) -> String {
    format!("{}{}.{:08} BTC", if sat < 0 { "-" } else { "" }, sat.abs() / 100_000_000, sat.abs() % 100_000_000)
}

/// Blockstream `/address/{a}` yanıtı → özet.
pub fn parse_btc(j: &Value) -> Option<String> {
    let c = &j["chain_stats"];
    let m = &j["mempool_stats"];
    let funded = c["funded_txo_sum"].as_i64()?;
    let spent = c["spent_txo_sum"].as_i64()?;
    let txs = c["tx_count"].as_i64()?;
    Some(format!(
        "İşlem sayısı: {txs} | Toplam alınan: {} | Toplam harcanan: {} | Bakiye: {} | Bekleyen işlem: {}",
        btc(funded),
        btc(spent),
        btc(funded - spent),
        m["tx_count"].as_i64().unwrap_or(0)
    ))
}

/// En eski/en yeni işlem zamanı için `/address/{a}/txs` (en yeni 25) yanıtı.
pub fn parse_btc_txs(j: &Value) -> Option<String> {
    let txs = j.as_array()?;
    let times: Vec<i64> = txs
        .iter()
        .filter_map(|t| t["status"]["block_time"].as_i64())
        .collect();
    let newest = times.iter().max()?;
    let oldest = times.iter().min()?;
    Some(format!(
        "Son {} onaylı işlem aralığı: {} → {}",
        times.len(),
        fmt_unix(*oldest),
        fmt_unix(*newest)
    ))
}

pub fn tasks(addr: &str, ctx: &TaskCtx) -> Vec<FindingTask> {
    let addr = addr.trim().to_string();
    let client = build_client(&ctx.cfg);
    let mut out: Vec<FindingTask> = Vec::new();
    match detect(&addr) {
        Some(Chain::Bitcoin) => {
            for (name, path) in [("Bitcoin · bakiye/işlem", ""), ("Bitcoin · işlem zamanları", "/txs")] {
                let client = client.clone();
                let addr = addr.clone();
                out.push(task(async move {
                    let api = format!("https://blockstream.info/api/address/{addr}{path}");
                    let page = format!("https://blockstream.info/address/{addr}");
                    let mk = |s, d: String| Finding::new(name, Category::Crypto, &addr, &page, s, d);
                    match client.get(&api).send().await {
                        Ok(r) if r.status().is_success() => match r.json::<Value>().await {
                            Ok(j) => {
                                let d = if path.is_empty() { parse_btc(&j) } else { parse_btc_txs(&j) };
                                match d {
                                    Some(d) => mk(Status::Found, d),
                                    None => mk(Status::NotFound, "işlem geçmişi yok".into()),
                                }
                            }
                            Err(e) => mk(Status::Error, e.to_string()),
                        },
                        Ok(r) => mk(Status::Error, format!("HTTP {}", r.status().as_u16())),
                        Err(e) => mk(Status::Error, short_err(&e)),
                    }
                }));
            }
            out.push(task({
                let addr = addr.clone();
                async move {
                    Finding::new(
                        "Bitcoin · arama bağlantıları",
                        Category::Crypto,
                        &addr,
                        format!("https://www.walletexplorer.com/address/{addr}"),
                        Status::Info,
                        "WalletExplorer (küme/etiket), OXT ve arama dork'ları için bağlantı",
                    )
                }
            }));
        }
        Some(Chain::Ethereum) => {
            out.push(task({
                let addr = addr.clone();
                async move {
                    Finding::new(
                        "Ethereum · geçerli adres",
                        Category::Crypto,
                        &addr,
                        format!("https://etherscan.io/address/{addr}"),
                        Status::Info,
                        "Biçim geçerli (0x + 40 hex). Bakiye/işlem için Etherscan bağlantısını açın; etiket için Arkham/Breadcrumbs'ı deneyin",
                    )
                }
            }));
        }
        None => out.push(task({
            let addr = addr.clone();
            async move {
                Finding::new("Kripto", Category::Crypto, &addr, "", Status::Error,
                    "Tanınan bir Bitcoin (1…/3…/bc1…) ya da Ethereum (0x…) adresi değil")
            }
        })),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn detects_chains() {
        assert_eq!(detect("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"), Some(Chain::Bitcoin));
        assert_eq!(detect("3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy"), Some(Chain::Bitcoin));
        assert_eq!(detect("bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq"), Some(Chain::Bitcoin));
        assert_eq!(detect("0xde0B295669a9FD93d5F28D9Ec85E40f4cb697BAe"), Some(Chain::Ethereum));
        assert_eq!(detect("0xde0B29"), None);
        assert_eq!(detect("example.com"), None);
        assert_eq!(detect("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfN0"), None); // '0' base58'de yok
    }

    #[test]
    fn btc_math_and_parse() {
        assert_eq!(btc(150_000_000), "1.50000000 BTC");
        assert_eq!(btc(1), "0.00000001 BTC");
        let j = json!({"chain_stats":{"funded_txo_sum":500_000_000i64,"spent_txo_sum":200_000_000i64,"tx_count":7},"mempool_stats":{"tx_count":1}});
        let d = parse_btc(&j).unwrap();
        assert!(d.contains("İşlem sayısı: 7") && d.contains("Bakiye: 3.00000000 BTC") && d.contains("Bekleyen işlem: 1"), "{d}");
        let t = json!([{"status":{"block_time":1700000000}},{"status":{"block_time":1600000000}},{"status":{}}]);
        let d = parse_btc_txs(&t).unwrap();
        assert!(d.contains("2020-09-13") && d.contains("2023-11-14"), "{d}");
        assert!(parse_btc_txs(&json!([])).is_none());
    }
}
