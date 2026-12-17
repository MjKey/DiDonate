use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BankCode {
    Tbank,
    Sber,
    Alfa,
    Vtb,
    Ozon,
    Yandex,
    Raif,
    Custom,
}

impl BankCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tbank => "tbank",
            Self::Sber => "sber",
            Self::Alfa => "alfa",
            Self::Vtb => "vtb",
            Self::Ozon => "ozon",
            Self::Yandex => "yandex",
            Self::Raif => "raif",
            Self::Custom => "custom",
        }
    }
}

impl fmt::Display for BankCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for BankCode {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "tbank" | "tinkoff" => Ok(Self::Tbank),
            "sber" | "sberbank" => Ok(Self::Sber),
            "alfa" | "alfabank" => Ok(Self::Alfa),
            "vtb" => Ok(Self::Vtb),
            "ozon" => Ok(Self::Ozon),
            "yandex" | "yandex_pay" => Ok(Self::Yandex),
            "raif" | "raiffeisen" => Ok(Self::Raif),
            "custom" | "generic" => Ok(Self::Custom),
            other => Err(CoreError::UnknownBankCode(other.to_owned())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankMeta {
    pub code: BankCode,
    pub name: &'static str,
    pub short_name: &'static str,
    pub accent_color: &'static str,
    pub allowed_domains: &'static [&'static str],
    pub max_comment_length: usize,
    pub supports_interbank_comment: bool,
    pub priority: u8,
}

static TBANK_DOMAINS: &[&str] = &[
    "tbank.ru",
    "*.tbank.ru",
    "tinkoff.ru",
    "*.tinkoff.ru",
    "cdn-tinkoff.ru",
    "*.cdn-tinkoff.ru",
    "t-static.ru",
    "*.t-static.ru",
];
static SBER_DOMAINS: &[&str] = &[
    "online.sberbank.ru",
    "*.sberbank.ru",
    "id.sber.ru",
    "*.sber.ru",
    "*.sbrf.ru",
];
static ALFA_DOMAINS: &[&str] = &["web.alfabank.ru", "*.alfabank.ru", "alfabank.ru"];
static VTB_DOMAINS: &[&str] = &["online.vtb.ru", "*.vtb.ru"];
static OZON_DOMAINS: &[&str] = &["finance.ozon.ru", "*.ozon.ru"];
static YANDEX_DOMAINS: &[&str] = &[
    "bank.yandex.ru",
    "pay.yandex.ru",
    "passport.yandex.ru",
    "id.yandex.ru",
    "*.yandex.ru",
];
static RAIF_DOMAINS: &[&str] = &["online.raiffeisen.ru", "*.raiffeisen.ru"];
static CUSTOM_DOMAINS: &[&str] = &[];

static BANKS: &[BankMeta] = &[
    BankMeta {
        code: BankCode::Tbank,
        name: "Т-Банк (Тинькофф)",
        short_name: "Т-Банк",
        accent_color: "#FFDD2D",
        allowed_domains: TBANK_DOMAINS,
        max_comment_length: 200,
        supports_interbank_comment: false,
        priority: 1,
    },
    BankMeta {
        code: BankCode::Sber,
        name: "Сбербанк Онлайн",
        short_name: "Сбербанк",
        accent_color: "#21A038",
        allowed_domains: SBER_DOMAINS,
        max_comment_length: 150,
        supports_interbank_comment: false,
        priority: 1,
    },
    BankMeta {
        code: BankCode::Alfa,
        name: "Альфа-Банк",
        short_name: "Альфа-Банк",
        accent_color: "#EF3124",
        allowed_domains: ALFA_DOMAINS,
        max_comment_length: 140,
        supports_interbank_comment: false,
        priority: 1,
    },
    BankMeta {
        code: BankCode::Vtb,
        name: "ВТБ Онлайн",
        short_name: "ВТБ",
        accent_color: "#009FDF",
        allowed_domains: VTB_DOMAINS,
        max_comment_length: 140,
        supports_interbank_comment: false,
        priority: 2,
    },
    BankMeta {
        code: BankCode::Ozon,
        name: "Ozon Банк",
        short_name: "Ozon Банк",
        accent_color: "#005BFF",
        allowed_domains: OZON_DOMAINS,
        max_comment_length: 140,
        supports_interbank_comment: false,
        priority: 2,
    },
    BankMeta {
        code: BankCode::Yandex,
        name: "Яндекс Пэй",
        short_name: "Яндекс Пэй",
        accent_color: "#FC3F1D",
        allowed_domains: YANDEX_DOMAINS,
        max_comment_length: 140,
        supports_interbank_comment: false,
        priority: 2,
    },
    BankMeta {
        code: BankCode::Raif,
        name: "Райффайзен Банк",
        short_name: "Райффайзен",
        accent_color: "#FEE600",
        allowed_domains: RAIF_DOMAINS,
        max_comment_length: 140,
        supports_interbank_comment: false,
        priority: 2,
    },
    BankMeta {
        code: BankCode::Custom,
        name: "Другой банк",
        short_name: "Другой",
        accent_color: "#7C5CFF",
        allowed_domains: CUSTOM_DOMAINS,
        max_comment_length: 140,
        supports_interbank_comment: false,
        priority: 3,
    },
];

pub fn all_banks() -> &'static [BankMeta] {
    BANKS
}

pub fn find_bank(code: BankCode) -> &'static BankMeta {
    BANKS
        .iter()
        .find(|bank| bank.code == code)
        .unwrap_or(&BANKS[BANKS.len() - 1])
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn registry_has_eight_unique_banks() {
        let banks = all_banks();
        assert_eq!(banks.len(), 8);
        let codes: HashSet<_> = banks.iter().map(|b| b.code.as_str()).collect();
        assert_eq!(codes.len(), 8);
    }

    #[test]
    fn bank_code_from_str_aliases_work() {
        assert_eq!(BankCode::from_str("tbank").unwrap(), BankCode::Tbank);
        assert_eq!(BankCode::from_str("TINKOFF").unwrap(), BankCode::Tbank);
        assert_eq!(BankCode::from_str("sberbank").unwrap(), BankCode::Sber);
        assert_eq!(BankCode::from_str("generic").unwrap(), BankCode::Custom);
        assert!(BankCode::from_str("unknown_bank").is_err());
    }

    #[test]
    fn p1_banks_have_expected_comment_limits() {
        assert_eq!(find_bank(BankCode::Tbank).max_comment_length, 200);
        assert_eq!(find_bank(BankCode::Sber).max_comment_length, 150);
        assert_eq!(find_bank(BankCode::Alfa).max_comment_length, 140);
        assert_eq!(find_bank(BankCode::Tbank).priority, 1);
    }
}
