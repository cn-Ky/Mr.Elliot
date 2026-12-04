//! Modül kayıt defteri: sekme → görev listesi eşlemesi.

pub mod archive;
pub mod dns;
pub mod domain;
pub mod email;
pub mod github;
pub mod http;
pub mod image;
pub mod ip;
pub mod phone;
pub mod username;

pub use http::{HttpCfg, Keys};

use crate::types::FindingTask;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Username,
    Email,
    Domain,
    Ip,
    Github,
    Phone,
    Image,
    Archive,
}

impl Tab {
    pub const ALL: [Tab; 8] = [
        Tab::Username,
        Tab::Email,
        Tab::Domain,
        Tab::Ip,
        Tab::Github,
        Tab::Phone,
        Tab::Image,
        Tab::Archive,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Username => "Kullanıcı Adı",
            Tab::Email => "E-posta",
            Tab::Domain => "Domain",
            Tab::Ip => "IP",
            Tab::Github => "GitHub",
            Tab::Phone => "Telefon",
            Tab::Image => "Görsel",
            Tab::Archive => "Arşiv & Paste",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Tab::Username => "kullanıcı adı (örn. mr_robot)",
            Tab::Email => "ornek@alanadi.com",
            Tab::Domain => "example.com",
            Tab::Ip => "1.1.1.1",
            Tab::Github => "github kullanıcı adı",
            Tab::Phone => "+905551234567",
            Tab::Image => "/tam/yol/fotograf.jpg",
            Tab::Archive => "alan adı veya URL",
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
