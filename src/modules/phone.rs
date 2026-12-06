//! Telefon modülü: E.164 doğrulama, ülke tahmini, numverify (anahtarlı),
//! web araması bağlantıları.

use crate::modules::http::{build_client, short_err};
use crate::modules::TaskCtx;
use crate::types::{task, Category, Finding, FindingTask, Status};
use regex::Regex;
use serde_json::Value;

/// (ön ek, ülke) — en uzun ön ek eşleşir.
const CC: &[(&str, &str)] = &[
    ("1", "ABD/Kanada"), ("7", "Rusya/Kazakistan"), ("20", "Mısır"),
    ("27", "Güney Afrika"), ("30", "Yunanistan"), ("31", "Hollanda"),
    ("32", "Belçika"), ("33", "Fransa"), ("34", "İspanya"),
    ("351", "Portekiz"), ("352", "Lüksemburg"), ("353", "İrlanda"),
    ("354", "İzlanda"), ("355", "Arnavutluk"), ("356", "Malta"),
    ("357", "Kıbrıs"), ("358", "Finlandiya"), ("359", "Bulgaristan"),
    ("36", "Macaristan"), ("370", "Litvanya"), ("371", "Letonya"),
    ("372", "Estonya"), ("380", "Ukrayna"), ("381", "Sırbistan"),
    ("385", "Hırvatistan"), ("386", "Slovenya"), ("387", "Bosna-Hersek"),
    ("389", "Kuzey Makedonya"), ("39", "İtalya"), ("40", "Romanya"),
    ("41", "İsviçre"), ("420", "Çekya"), ("421", "Slovakya"),
    ("423", "Lihtenştayn"), ("43", "Avusturya"), ("44", "İngiltere"),
    ("45", "Danimarka"), ("46", "İsveç"), ("47", "Norveç"),
    ("48", "Polonya"), ("49", "Almanya"), ("51", "Peru"),
    ("52", "Meksika"), ("55", "Brezilya"), ("57", "Kolombiya"),
    ("58", "Venezuela"), ("60", "Malezya"), ("61", "Avustralya"),
    ("62", "Endonezya"), ("63", "Filipinler"), ("64", "Yeni Zelanda"),
    ("65", "Singapur"), ("66", "Tayland"), ("81", "Japonya"),
    ("82", "Güney Kore"), ("84", "Vietnam"), ("852", "Hong Kong"),
    ("855", "Kamboçya"), ("856", "Laos"), ("86", "Çin"),
    ("880", "Bangladeş"), ("886", "Tayvan"), ("90", "Türkiye"),
    ("91", "Hindistan"), ("92", "Pakistan"), ("93", "Afganistan"),
    ("94", "Sri Lanka"), ("95", "Myanmar"), ("98", "İran"),
    ("211", "Güney Sudan"), ("212", "Fas"), ("213", "Cezayir"),
    ("216", "Tunus"), ("218", "Libya"), ("220", "Gambiya"),
    ("223", "Mali"), ("225", "Fildişi Sahili"), ("233", "Gana"),
    ("234", "Nijerya"), ("250", "Ruanda"), ("254", "Kenya"),
    ("255", "Tanzanya"), ("256", "Uganda"), ("260", "Zambiya"),
    ("263", "Zimbabve"), ("267", "Botsvana"), ("290", "St. Helena"),
    ("960", "Maldivler"), ("961", "Lübnan"), ("962", "Ürdün"),
    ("963", "Suriye"), ("964", "Irak"), ("965", "Kuveyt"),
    ("966", "S. Arabistan"), ("967", "Yemen"), ("968", "Umman"),
    ("970", "Filistin"), ("971", "BAE"), ("972", "İsrail"),
    ("973", "Bahreyn"), ("974", "Katar"), ("975", "Bhutan"),
    ("976", "Moğolistan"), ("977", "Nepal"), ("995", "Gürcistan"),
    ("996", "Kırgızistan"), ("998", "Özbekistan"),
];

pub fn tasks(phone: &str, ctx: &TaskCtx) -> Vec<FindingTask> {
    let digits = phone.trim().replace([' ', '-', '(', ')', '.'], "");
    let client = build_client(&ctx.cfg);
    let numverify = ctx.keys.numverify.trim().to_string();
    let mut out = Vec::new();

    // 1) E.164 format kontrolü
    {
        let digits = digits.clone();
        let raw = phone.trim().to_string();
        out.push(task(async move {
            let re = Regex::new(r"^\+\d{6,15}$").unwrap();
            let ok = re.is_match(&digits);
            Finding::new(
                "E.164 Format",
                Category::Phone,
                &raw,
                "https://www.itu.int/en/ITU-T/inr/Pages/num.aspx",
                if ok { Status::Info } else { Status::Error },
                if ok {
                    "geçerli uluslararası format".to_string()
                } else {
                    "+ ile başlayan 6-15 hane bekleniyor".to_string()
                },
            )
        }));
    }

    // 2) Ülke tahmini
    {
        let digits = digits.clone();
        let raw = phone.trim().to_string();
        out.push(task(async move {
            if !digits.starts_with('+') {
                return Finding::new("Ülke Tahmini", Category::Phone, &raw, "", Status::NotFound,
                    "ülke kodu çözülemedi");
            }
            let body = &digits[1..];
            let mut best: Option<&(&str, &str)> = None;
            for entry in CC {
                if body.starts_with(entry.0) {
                    best = match best {
                        Some(b) if b.0.len() >= entry.0.len() => Some(b),
                        _ => Some(entry),
                    };
                }
            }
            match best {
                Some((code, name)) => Finding::new("Ülke Tahmini", Category::Phone, &raw,
                    "https://en.wikipedia.org/wiki/List_of_country_calling_codes",
                    Status::Info, format!("+{code} → {name}")),
                None => Finding::new("Ülke Tahmini", Category::Phone, &raw, "", Status::NotFound,
                    "bilinmeyen ülke kodu"),
            }
        }));
    }

    // 3) Numverify (opsiyonel)
    {
        let client = client.clone();
        let digits = digits.clone();
        let raw = phone.trim().to_string();
        out.push(task(async move {
            let module = "Numverify";
            if numverify.is_empty() {
                return Finding::new(module, Category::Phone, &raw, "https://numverify.com",
                    Status::Info, "API anahtarı girilmedi — sorgu atlandı (Ayarlar)");
            }
            let num = digits.trim_start_matches('+');
            let url = format!("http://apilayer.net/api/validate?access_key={numverify}&number={num}");
            match client.get(&url).send().await {
                Ok(r) => match r.json::<Value>().await {
                    Ok(j) => {
                        let valid = j["valid"].as_bool().unwrap_or(false);
                        let d = format!(
                            "Operatör: {} | Tip: {} | Uluslararası: {}",
                            j["carrier"].as_str().unwrap_or("-"),
                            j["line_type"].as_str().unwrap_or("-"),
                            j["international_format"].as_str().unwrap_or("-")
                        );
                        Finding::new(module, Category::Phone, &raw, &url,
                            if valid { Status::Found } else { Status::NotFound }, d)
                    }
                    Err(e) => Finding::new(module, Category::Phone, &raw, &url, Status::Error, e.to_string()),
                },
                Err(e) => Finding::new(module, Category::Phone, &raw, &url, Status::Error, short_err(&e)),
            }
        }));
    }

    // 4) Web araması (tarayıcıda açılır)
    {
        let raw = phone.trim().to_string();
        out.push(task(async move {
            let q = raw.replace('+', "");
            let url = format!("https://www.google.com/search?q=%22{q}%22");
            Finding::new("Web Arama", Category::Phone, &raw, &url, Status::Info,
                "numarayı web'de ara (linke tıkla)")
        }));
    }

    out
}
