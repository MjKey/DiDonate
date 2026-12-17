pub mod adapters;
pub mod scripts;

use donate_core::{find_bank, parse_comment, sanitize_inline_text, BankCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub use adapters::{
    adapter_meta, is_login_or_expired_url, parse_alfa_json, parse_generic_dom, parse_json_payload,
    parse_sber_json, parse_tbank_json, BankAdapterMeta, DomCandidate,
};
pub use scripts::build_observer_script;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BankSessionState {
    Disconnected,
    AwaitingLogin,
    BaselineSync,
    Monitoring,
    SessionExpired,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetectionMode {
    Strict,
    StreamMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilterSettings {
    pub mode: DetectionMode,
    pub min_amount_minor: i64,
    pub max_amount_minor: i64,
    pub monitoring_paused: bool,
}

impl Default for FilterSettings {
    fn default() -> Self {
        Self {
            mode: DetectionMode::Strict,
            min_amount_minor: 5_000,
            max_amount_minor: 5_000_000,
            monitoring_paused: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvaluatedDonation {
    pub dedup_key: String,
    pub donor_name: Option<String>,
    pub message: Option<String>,
    pub is_anonymous: bool,
    pub matched_prefix: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawBankTransaction {
    pub bank_code: BankCode,
    pub external_tx_id: Option<String>,
    pub amount_minor: i64,
    pub currency: String,
    pub raw_comment: String,
    pub sender_hint: Option<String>,
    pub occurred_at_unix: i64,
}

pub fn compute_dedup_key(tx: &RawBankTransaction, occurrence_idx: u32) -> String {
    let mut hasher = Sha256::new();
    let bank = tx.bank_code.as_str();

    if let Some(ext_id) = tx
        .external_tx_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        hasher.update(format!("{bank}|id|{ext_id}").as_bytes());
    } else {
        let minute_bucket = tx.occurred_at_unix / 60;
        let normalized_comment = sanitize_inline_text(&tx.raw_comment).to_lowercase();
        let currency = tx.currency.trim().to_ascii_uppercase();
        hasher.update(
            format!(
                "{bank}|dom|{minute_bucket}|{}|{currency}|{normalized_comment}|{occurrence_idx}",
                tx.amount_minor
            )
            .as_bytes(),
        );
    }

    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

pub fn evaluate_transaction(
    tx: &RawBankTransaction,
    occurrence_idx: u32,
    settings: &FilterSettings,
    custom_prefix: Option<&str>,
) -> Option<EvaluatedDonation> {
    if settings.monitoring_paused || tx.amount_minor <= 0 {
        return None;
    }

    let parsed = parse_comment(&tx.raw_comment, custom_prefix);
    let dedup_key = compute_dedup_key(tx, occurrence_idx);

    if parsed.matched_prefix {
        return Some(EvaluatedDonation {
            dedup_key,
            donor_name: parsed.donor_name,
            message: parsed.message,
            is_anonymous: parsed.is_anonymous,
            matched_prefix: true,
        });
    }

    if settings.mode == DetectionMode::StreamMode
        && tx.amount_minor >= settings.min_amount_minor
        && tx.amount_minor <= settings.max_amount_minor
    {
        return Some(EvaluatedDonation {
            dedup_key,
            donor_name: None,
            message: Some("Аноним (без комментария)".to_owned()),
            is_anonymous: true,
            matched_prefix: false,
        });
    }

    None
}

pub fn is_domain_allowed(bank: BankCode, host: &str) -> bool {
    let clean_host = normalize_host(host);
    if clean_host.is_empty() {
        return false;
    }

    let allowlist = find_bank(bank).allowed_domains;
    allowlist.iter().any(|pattern| {
        let pat = pattern.to_ascii_lowercase();
        if let Some(suffix) = pat.strip_prefix("*.") {
            clean_host == suffix || clean_host.ends_with(&format!(".{suffix}"))
        } else {
            clean_host == pat
        }
    })
}

pub fn is_url_allowed(bank: BankCode, url: &str, custom_allowed_host: Option<&str>) -> bool {
    let trimmed = url.trim();
    let Some(rest) = trimmed.strip_prefix("https://") else {
        return false;
    };
    let host_part = rest.split(['/', '?', '#']).next().unwrap_or("");
    let clean_host = normalize_host(host_part);
    if clean_host.is_empty() {
        return false;
    }

    if bank == BankCode::Custom {
        if let Some(allowed) = custom_allowed_host
            .map(normalize_host)
            .filter(|h| !h.is_empty())
        {
            let base = registrable_domain(&allowed);
            return clean_host == base || clean_host.ends_with(&format!(".{base}"));
        }
        return false;
    }

    is_domain_allowed(bank, &clean_host)
}

fn registrable_domain(host: &str) -> &str {
    if host.parse::<std::net::IpAddr>().is_ok() {
        return host;
    }
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() <= 2 {
        return host;
    }
    let tail_len = parts[parts.len() - 2].len() + 1 + parts[parts.len() - 1].len();
    &host[host.len() - tail_len..]
}

pub fn next_poll_delay_ms(seed_u64: u64) -> u64 {
    let base = 15_000 + (seed_u64 % 15_001);
    let jitter = ((seed_u64 >> 16) % 8_001) as i64 - 4_000;
    (base as i64 + jitter).clamp(11_000, 34_000) as u64
}

fn normalize_host(host: &str) -> String {
    host.trim()
        .trim_end_matches('.')
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tx(ext_id: Option<&str>) -> RawBankTransaction {
        RawBankTransaction {
            bank_code: BankCode::Tbank,
            external_tx_id: ext_id.map(str::to_owned),
            amount_minor: 50_000,
            currency: "RUB".to_owned(),
            raw_comment: "Благотворительный донат [Подарок] от Alex - На чай".to_owned(),
            sender_hint: None,
            occurred_at_unix: 1_765_900_030,
        }
    }

    #[test]
    fn dedup_key_with_external_id_is_deterministic_and_64_hex() {
        let tx = sample_tx(Some("op-998877"));
        let k1 = compute_dedup_key(&tx, 0);
        let k2 = compute_dedup_key(&tx, 5);
        assert_eq!(k1, k2);
        assert_eq!(k1.len(), 64);
    }

    #[test]
    fn dedup_key_fallback_normalizes_whitespace_and_uses_occurrence() {
        let mut tx1 = sample_tx(None);
        tx1.raw_comment = "Благотворительный донат [Подарок]   от Alex - На чай".to_owned();
        let tx2 = sample_tx(None);

        assert_eq!(compute_dedup_key(&tx1, 0), compute_dedup_key(&tx2, 0));
        assert_ne!(compute_dedup_key(&tx1, 0), compute_dedup_key(&tx1, 1));
    }

    #[test]
    fn allowlist_accepts_exact_and_wildcard_subdomains() {
        assert!(is_domain_allowed(BankCode::Tbank, "www.tbank.ru"));
        assert!(is_domain_allowed(BankCode::Tbank, "id.tinkoff.ru:443"));
        assert!(is_domain_allowed(BankCode::Sber, "online.sberbank.ru"));
        assert!(is_domain_allowed(BankCode::Alfa, "web.alfabank.ru"));
    }

    #[test]
    fn allowlist_rejects_phishing_and_suffix_lookalikes() {
        assert!(!is_domain_allowed(BankCode::Tbank, "evil-tbank.ru"));
        assert!(!is_domain_allowed(BankCode::Tbank, "tbank.ru.evil.com"));
        assert!(!is_domain_allowed(BankCode::Sber, ""));
        assert!(!is_domain_allowed(BankCode::Custom, "example.com"));
    }

    #[test]
    fn url_allowlist_requires_https_and_supports_custom_host() {
        assert!(is_url_allowed(
            BankCode::Tbank,
            "https://www.tbank.ru/mybank/",
            None
        ));
        assert!(!is_url_allowed(
            BankCode::Tbank,
            "http://www.tbank.ru/mybank/",
            None
        ));
        assert!(is_url_allowed(
            BankCode::Custom,
            "https://online.mybank.ru/history",
            Some("mybank.ru")
        ));
        assert!(is_url_allowed(
            BankCode::Custom,
            "https://passport.yandex.ru/auth",
            Some("bank.yandex.ru")
        ));
        assert!(!is_url_allowed(
            BankCode::Custom,
            "https://evil.ru/history",
            Some("mybank.ru")
        ));
        assert!(!is_url_allowed(
            BankCode::Custom,
            "https://evil.com/auth",
            Some("bank.yandex.ru")
        ));
    }

    #[test]
    fn parses_tbank_sber_alfa_and_generic_fixtures() {
        let tbank = parse_tbank_json(include_str!("../fixtures/tbank_operations.json"));
        assert_eq!(tbank.len(), 2);
        assert_eq!(tbank[0].amount_minor, 50_000);
        assert_eq!(tbank[0].external_tx_id.as_deref(), Some("tb-op-1001"));

        let sber = parse_sber_json(include_str!("../fixtures/sber_operations.json"));
        assert_eq!(sber.len(), 1);
        assert_eq!(sber[0].amount_minor, 25_000);

        let alfa = parse_alfa_json(include_str!("../fixtures/alfa_operations.json"));
        assert_eq!(alfa.len(), 2);
        assert_eq!(alfa[0].currency, "RUB");
        assert_eq!(alfa[0].amount_minor, 100_000);

        let candidates: Vec<DomCandidate> =
            serde_json::from_str(include_str!("../fixtures/generic_dom.json")).unwrap();
        let generic = parse_generic_dom(&candidates, "Благотворительный донат [Подарок]");
        assert_eq!(generic.len(), 2);
        assert_eq!(generic[0].amount_minor, 75_000);
        assert_eq!(generic[1].amount_minor, 125_050);
    }

    #[test]
    fn strict_vs_stream_mode_filtering() {
        let tbank = parse_tbank_json(include_str!("../fixtures/tbank_operations.json"));
        let strict = FilterSettings::default();
        assert!(evaluate_transaction(&tbank[0], 0, &strict, None).is_some());
        assert!(evaluate_transaction(&tbank[1], 0, &strict, None).is_none());

        let stream = FilterSettings {
            mode: DetectionMode::StreamMode,
            ..Default::default()
        };
        let anon = evaluate_transaction(&tbank[1], 0, &stream, None).unwrap();
        assert!(anon.is_anonymous);
        assert!(!anon.matched_prefix);
        assert_eq!(anon.message.as_deref(), Some("Аноним (без комментария)"));
    }

    #[test]
    fn login_url_and_poll_jitter_bounds() {
        assert!(is_login_or_expired_url(
            BankCode::Sber,
            "https://id.sber.ru/CSAFront/index.do"
        ));
        assert!(!is_login_or_expired_url(
            BankCode::Tbank,
            "https://www.tbank.ru/mybank/"
        ));
        for seed in [0_u64, 12345, 999_999, u64::MAX] {
            let delay = next_poll_delay_ms(seed);
            assert!((11_000..=34_000).contains(&delay));
        }
    }
}
