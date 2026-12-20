//! Ortak veri tipleri. Hiçbir tür diske serileştirilmez; serde yalnızca
//! ileride isteğe bağlı dışa aktarma için hazır tutulur.

use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;

pub type FindingTask = Pin<Box<dyn Future<Output = Finding> + Send>>;

pub fn task<F>(f: F) -> FindingTask
where
    F: Future<Output = Finding> + Send + 'static,
{
    Box::pin(f)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Category {
    Username,
    Email,
    Domain,
    IpAddress,
    Github,
    Phone,
    Image,
    Archive,
    Crypto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Found,
    NotFound,
    Info,
    Error,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Found => "FOUND",
            Status::NotFound => "NOT_FOUND",
            Status::Info => "INFO",
            Status::Error => "ERROR",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub module: String,
    pub category: Category,
    pub target: String,
    pub url: String,
    pub status: Status,
    pub detail: String,
}

impl Finding {
    pub fn new(
        module: impl Into<String>,
        category: Category,
        target: impl Into<String>,
        url: impl Into<String>,
        status: Status,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            module: module.into(),
            category,
            target: target.into(),
            url: url.into(),
            status,
            detail: detail.into(),
        }
    }

    pub fn matches(&self, needle_lower: &str) -> bool {
        [&self.module, &self.detail, &self.url, &self.target]
            .iter()
            .any(|s| s.to_lowercase().contains(needle_lower))
    }
}
