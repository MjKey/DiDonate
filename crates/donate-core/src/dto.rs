use serde::Serialize;

use crate::banks::{BankCode, BankMeta};

#[derive(Debug, Clone, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub version: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct BankDto {
    pub code: BankCode,
    pub name: &'static str,
    pub short_name: &'static str,
    pub accent_color: &'static str,
    pub max_comment_length: usize,
    pub supports_interbank_comment: bool,
    pub priority: u8,
}

impl From<&BankMeta> for BankDto {
    fn from(meta: &BankMeta) -> Self {
        Self {
            code: meta.code,
            name: meta.name,
            short_name: meta.short_name,
            accent_color: meta.accent_color,
            max_comment_length: meta.max_comment_length,
            supports_interbank_comment: meta.supports_interbank_comment,
            priority: meta.priority,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BanksResponse {
    pub banks: Vec<BankDto>,
}
