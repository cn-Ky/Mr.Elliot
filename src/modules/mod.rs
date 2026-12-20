//! Modül kayıt defteri: sekme → görev listesi eşlemesi.

pub mod archive;
pub mod auto;
pub mod crypto;
pub mod dns;
pub mod domain;
pub mod email;
pub mod github;
pub mod http;
pub mod image;
pub mod internetdb;
pub mod ip;
pub mod phone;
pub mod profiles;
pub mod username;
pub mod util;

pub use http::{HttpCfg, Keys};

use crate::types::FindingTask;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Auto,
    Username,
    Email,
    Domain,
    Ip,
    Github,
    Phone,
    Image,
    Archive,
    Crypto,
}

impl Tab {
    pub const ALL: [Tab; 10] = [
        Tab::Auto,
        Tab::Username,
        Tab::Email,
        Tab::Domain,
        Tab::Ip,
        Tab::Github,
        Tab::Phone,
        Tab::Image,
        Tab::Archive,
        Tab::Crypto,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Auto => "⚡ Akıllı",
            Tab::Username => "Kullanıcı Adı",
            Tab::Email => "E-posta",
            Tab::Domain => "Domain",
            Tab::Ip => "IP",
            Tab::Github => "GitHub",
            Tab::Phone => "Telefon",
            Tab::Image => "Görsel",
            Tab::Archive => "Arşiv & Paste",
            Tab::Crypto => "Kripto",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Tab::Auto => "herhangi bir hedef — tür otomatik tanınır",
            Tab::Username => "kullanıcı adı (örn. mr_robot)",
            Tab::Email => "ornek@alanadi.com",
            Tab::Domain => "example.com",
            Tab::Ip => "1.1.1.1",
            Tab::Github => "github kullanıcı adı",
            Tab::Phone => "+905551234567",
            Tab::Image => "/tam/yol/fotograf.jpg",
            Tab::Archive => "alan adı veya URL",
            Tab::Crypto => "bc1q… / 1… / 0x… adresi",
        }
    }
}

#[derive(Clone)]
pub struct TaskCtx {
    pub cfg: HttpCfg,
    pub keys: Keys,
}

pub fn tasks_for(tab: Tab, target: &str, ctx: &TaskCtx) -> Vec<FindingTask> {
    match tab {
        Tab::Auto => {
            let kinds = auto::detect(target);
            if kinds.is_empty() {
                return vec![crate::types::task({
                    let t = target.to_string();
                    async move {
                        crate::types::Finding::new("Akıllı", crate::types::Category::Domain, t, "",
                            crate::types::Status::Error, "Girdi türü tanınamadı — ilgili sekmeyi elle seçin")
                    }
                })];
            }
            kinds.into_iter().flat_map(|k| tasks_for(k, &auto::target_for(k, target), ctx)).collect()
        }
        Tab::Crypto => crypto::tasks(target, ctx),
        Tab::Username => username::tasks(target, ctx),
        Tab::Email => email::tasks(target, ctx),
        Tab::Domain => domain::tasks(target, ctx),
        Tab::Ip => ip::tasks(target, ctx),
        Tab::Github => github::tasks(target, ctx),
        Tab::Phone => phone::tasks(target, ctx),
        Tab::Image => image::tasks(target, ctx),
        Tab::Archive => archive::tasks(target, ctx),
    }
}
