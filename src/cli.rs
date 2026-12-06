//! CLI modu: GUI olmadan modül görevlerini akış halinde stdout'a yazar.
//! Betik otomasyonu ve headless ortamlar içindir.

use crate::modules::{tasks_for, HttpCfg, Keys, Tab, TaskCtx};
use crate::types::Status;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Semaphore;

const USAGE: &str = r#"Mr. Elliot v2.1 — OSINT süiti (pasif, herkese açık kaynaklar)

KULLANIM:
  mr-elliot                      GUI'yi başlat
  mr-elliot --cli <modül> <hedef>   CLI modunda çalıştır

MODÜLLER:
  user     kullanıcı adı          ör. torvalds
  email    e-posta adresi         ör. ornek@alanadi.com
  domain   alan adı               ör. example.com
  ip       IPv4/IPv6              ör. 1.1.1.1
  github   GitHub kullanıcı adı   ör. torvalds
  phone    telefon (+E.164)       ör. +905551234567
  archive  alan adı veya URL      ör. example.com

OPSİYONEL ANAHTARLAR (yalnızca RAM'de, ortam değişkeni):
  MRELLIOT_HIBP, MRELLIOT_SHODAN, MRELLIOT_NUMVERIFY, MRELLIOT_GITHUB

ÖRNEKLER:
  mr-elliot --cli domain example.com
  mr-elliot --cli user torvalds
  MRELLIOT_GITHUB=ghp_xxx mr-elliot --cli github torvalds
"#;

fn parse_tab(key: &str) -> Option<Tab> {
    match key.to_lowercase().as_str() {
        "user" | "username" | "kullanici" => Some(Tab::Username),
        "email" | "eposta" => Some(Tab::Email),
        "domain" => Some(Tab::Domain),
        "ip" => Some(Tab::Ip),
        "github" => Some(Tab::Github),
        "phone" | "telefon" => Some(Tab::Phone),
        "archive" | "arsiv" => Some(Tab::Archive),
        _ => None,
    }
}

fn env_key(name: &str) -> String {
    std::env::var(name).unwrap_or_default().trim().to_string()
}

pub fn run(args: &[String]) -> eframe::Result<()> {
    if args.len() != 2 || args[0] == "help" || args[0] == "-h" || args[0] == "--help" {
        print!("{USAGE}");
        std::process::exit(if args.len() != 2 { 2 } else { 0 });
    }
    let Some(tab) = parse_tab(&args[0]) else {
        eprintln!("HATA: bilinmeyen modül «{}» — geçerli: user email domain ip github phone archive", args[0]);
        std::process::exit(2);
    };
    let target = args[1].trim().to_string();
    if target.is_empty() {
        eprintln!("HATA: hedef boş olamaz");
        std::process::exit(2);
    }

    let ctx = TaskCtx {
        cfg: HttpCfg {
            tor: false,
            proxy: std::env::var("MRELLIOT_PROXY").unwrap_or_default().trim().to_string(),
            timeout_secs: 20,
        },
        keys: Keys {
            hibp: env_key("MRELLIOT_HIBP"),
            shodan: env_key("MRELLIOT_SHODAN"),
            numverify: env_key("MRELLIOT_NUMVERIFY"),
            github_token: env_key("MRELLIOT_GITHUB"),
        },
    };

    let tasks = tasks_for(tab, &target, &ctx);
    let total = tasks.len();
    eprintln!("[*] {total} görev başlatılıyor (modül: {}, hedef: {target})…", tab.label());
    let t0 = Instant::now();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");

    rt.block_on(async move {
        let sem = Arc::new(Semaphore::new(10));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        for t in tasks {
            let tx = tx.clone();
            let sem = sem.clone();
            tokio::spawn(async move {
                let _permit = sem.acquire().await;
                let f = t.await;
                let _ = tx.send(f);
            });
        }
        drop(tx);

        let mut found = 0usize;
        let mut notfound = 0usize;
        let mut other = 0usize;
        while let Some(f) = rx.recv().await {
            match f.status {
                Status::Found => {
                    found += 1;
                    println!("[FOUND]     {} :: {}", f.module, f.detail.replace('\n', " "));
                    if !f.url.is_empty() {
                        println!("            → {}", f.url);
                    }
                }
                Status::NotFound => notfound += 1,
                Status::Info => {
                    other += 1;
                    println!("[INFO]      {} :: {}", f.module, f.detail.replace('\n', " "));
                }
                Status::Error => {
                    other += 1;
                    println!("[HATA]      {} :: {}", f.module, f.detail.replace('\n', " "));
                }
            }
        }
        eprintln!(
            "[*] {total} görev {:.1}s'te bitti: {found} eşleşme, {notfound} yok, {other} bilgi/hata",
            t0.elapsed().as_secs_f32()
        );
    });

    Ok(())
}
