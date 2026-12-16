use donate_core::{find_bank, sanitize_inline_text, BankCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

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

pub fn is_domain_allowed(bank: BankCode, host: &str) -> bool {
    let clean_host = host
        .trim()
        .trim_end_matches('.')
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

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
}
