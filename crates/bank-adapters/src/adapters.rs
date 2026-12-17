use donate_core::{sanitize_inline_text, BankCode, DEFAULT_COMMENT_PREFIX};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::RawBankTransaction;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomCandidate {
    pub text: String,
    pub occurred_at_unix: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BankAdapterMeta {
    pub bank_code: BankCode,
    pub adapter_version: &'static str,
    pub start_url: &'static str,
    pub history_url_hints: &'static [&'static str],
    pub login_url_hints: &'static [&'static str],
}

pub fn adapter_meta(bank: BankCode) -> BankAdapterMeta {
    match bank {
        BankCode::Tbank => BankAdapterMeta {
            bank_code: bank,
            adapter_version: "1.0.0",
            start_url: "https://www.tbank.ru/mybank/",
            history_url_hints: &["/api/common/v1/operations", "/api/v1/operations", "operations"],
            login_url_hints: &["id.tbank.ru", "id.tinkoff.ru", "/auth", "/login"],
        },
        BankCode::Sber => BankAdapterMeta {
            bank_code: bank,
            adapter_version: "1.0.0",
            start_url: "https://online.sberbank.ru/",
            history_url_hints: &["/operations", "/history", "uoh-bh"],
            login_url_hints: &["id.sber.ru", "/login", "/auth"],
        },
        BankCode::Alfa => BankAdapterMeta {
            bank_code: bank,
            adapter_version: "1.0.0",
            start_url: "https://web.alfabank.ru/",
            history_url_hints: &["/api/operations", "/statement", "operations"],
            login_url_hints: &["/login", "/auth", "passport"],
        },
        BankCode::Vtb => BankAdapterMeta {
            bank_code: bank,
            adapter_version: "0.9.0",
            start_url: "https://online.vtb.ru/",
            history_url_hints: &["operations", "history", "statement"],
            login_url_hints: &["/login", "/auth"],
        },
        BankCode::Ozon => BankAdapterMeta {
            bank_code: bank,
            adapter_version: "0.9.0",
            start_url: "https://finance.ozon.ru/",
            history_url_hints: &["operations", "history"],
            login_url_hints: &["/login", "/auth"],
        },
        BankCode::Yandex => BankAdapterMeta {
            bank_code: bank,
            adapter_version: "0.9.0",
            start_url: "https://bank.yandex.ru/",
            history_url_hints: &["operations", "history"],
            login_url_hints: &["passport.yandex.ru", "/auth"],
        },
        BankCode::Raif => BankAdapterMeta {
            bank_code: bank,
            adapter_version: "0.9.0",
            start_url: "https://online.raiffeisen.ru/",
            history_url_hints: &["operations", "statement"],
            login_url_hints: &["/login", "/auth"],
        },
        BankCode::Custom => BankAdapterMeta {
            bank_code: bank,
            adapter_version: "1.0.0",
            start_url: "",
            history_url_hints: &["operations", "history", "transactions"],
            login_url_hints: &["/login", "/auth", "/signin"],
        },
    }
}

pub fn is_login_or_expired_url(bank: BankCode, url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    adapter_meta(bank)
        .login_url_hints
        .iter()
        .any(|hint| lower.contains(&hint.to_ascii_lowercase()))
}

pub fn parse_json_payload(bank: BankCode, raw_json: &str) -> Vec<RawBankTransaction> {
    match bank {
        BankCode::Tbank => parse_tbank_json(raw_json),
        BankCode::Sber => parse_sber_json(raw_json),
        BankCode::Alfa => parse_alfa_json(raw_json),
        _ => Vec::new(),
    }
}

pub fn parse_tbank_json(raw_json: &str) -> Vec<RawBankTransaction> {
    let Ok(root) = serde_json::from_str::<Value>(raw_json) else {
        return Vec::new();
    };
    let Some(items) = extract_array(&root, &["payload", "operations", "items"]) else {
        return Vec::new();
    };

    let mut result = Vec::new();
    for item in items {
        let op_type = item
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if op_type != "credit" && op_type != "in" && op_type != "incoming" {
            continue;
        }
        let status = item
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("OK")
            .to_ascii_uppercase();
        if status == "FAILED" || status == "CANCELLED" {
            continue;
        }

        let amount_minor = item
            .get("amount")
            .and_then(parse_amount_minor_from_value)
            .unwrap_or(0);
        if amount_minor <= 0 {
            continue;
        }

        let currency = item
            .pointer("/amount/currency/name")
            .and_then(Value::as_str)
            .map(normalize_currency)
            .unwrap_or_else(|| "RUB".to_owned());

        let occurred_at_unix = item
            .pointer("/operationTime/milliseconds")
            .and_then(Value::as_i64)
            .map(|ms| ms / 1000)
            .or_else(|| item.get("occurredAt").and_then(Value::as_i64))
            .unwrap_or(0);

        let raw_comment = first_non_empty_str(
            item,
            &["message", "comment", "purpose", "description"],
        );
        let sender_hint = first_non_empty_opt(item, &["senderDetails", "description"]);
        let external_tx_id = first_non_empty_opt(item, &["id", "operationId"]);

        result.push(RawBankTransaction {
            bank_code: BankCode::Tbank,
            external_tx_id,
            amount_minor,
            currency,
            raw_comment,
            sender_hint,
            occurred_at_unix,
        });
    }
    result
}

pub fn parse_sber_json(raw_json: &str) -> Vec<RawBankTransaction> {
    let Ok(root) = serde_json::from_str::<Value>(raw_json) else {
        return Vec::new();
    };
    let Some(items) = extract_array(&root, &["operations", "items", "payload"]) else {
        return Vec::new();
    };

    let mut result = Vec::new();
    for item in items {
        if !is_incoming_direction(item) {
            continue;
        }
        let amount_minor = item
            .get("amount")
            .and_then(parse_amount_minor_from_value)
            .unwrap_or(0);
        if amount_minor <= 0 {
            continue;
        }

        let currency = item
            .get("currency")
            .and_then(Value::as_str)
            .or_else(|| item.pointer("/amount/currency").and_then(Value::as_str))
            .map(normalize_currency)
            .unwrap_or_else(|| "RUB".to_owned());

        let occurred_at_unix = item
            .get("timestamp")
            .and_then(Value::as_i64)
            .or_else(|| item.get("occurredAt").and_then(Value::as_i64))
            .unwrap_or(0);

        let raw_comment = first_non_empty_str(
            item,
            &["comment", "message", "purpose", "description"],
        );
        let sender_hint = first_non_empty_opt(item, &["senderName", "senderDetails"]);
        let external_tx_id = first_non_empty_opt(item, &["id", "operationId"]);

        result.push(RawBankTransaction {
            bank_code: BankCode::Sber,
            external_tx_id,
            amount_minor,
            currency,
            raw_comment,
            sender_hint,
            occurred_at_unix,
        });
    }
    result
}

pub fn parse_alfa_json(raw_json: &str) -> Vec<RawBankTransaction> {
    let Ok(root) = serde_json::from_str::<Value>(raw_json) else {
        return Vec::new();
    };
    let Some(items) = extract_array(&root, &["operations", "items", "payload"]) else {
        return Vec::new();
    };

    let mut result = Vec::new();
    for item in items {
        if !is_incoming_direction(item) {
            continue;
        }
        let amount_minor = item
            .get("amount")
            .and_then(parse_alfa_amount_minor)
            .unwrap_or(0);
        if amount_minor <= 0 {
            continue;
        }

        let currency = item
            .pointer("/amount/currency")
            .and_then(Value::as_str)
            .or_else(|| item.get("currency").and_then(Value::as_str))
            .map(normalize_currency)
            .unwrap_or_else(|| "RUB".to_owned());

        let occurred_at_unix = item
            .get("executedAt")
            .and_then(Value::as_i64)
            .or_else(|| item.get("timestamp").and_then(Value::as_i64))
            .unwrap_or(0);

        let raw_comment = first_non_empty_str(
            item,
            &["purpose", "comment", "message", "description"],
        );
        let sender_hint = first_non_empty_opt(item, &["counterpartyName", "senderName"]);
        let external_tx_id = first_non_empty_opt(item, &["operationId", "id"]);

        result.push(RawBankTransaction {
            bank_code: BankCode::Alfa,
            external_tx_id,
            amount_minor,
            currency,
            raw_comment,
            sender_hint,
            occurred_at_unix,
        });
    }
    result
}

pub fn parse_generic_dom(candidates: &[DomCandidate], prefix: &str) -> Vec<RawBankTransaction> {
    let clean_prefix = sanitize_inline_text(prefix);
    let needle = if clean_prefix.is_empty() {
        DEFAULT_COMMENT_PREFIX.to_owned()
    } else {
        clean_prefix
    };
    let needle_lower = needle.to_lowercase();

    let mut result = Vec::new();
    for candidate in candidates {
        let normalized = sanitize_inline_text(&candidate.text);
        if normalized.is_empty() {
            continue;
        }
        let lower = normalized.to_lowercase();
        let Some(pos) = lower.find(&needle_lower) else {
            continue;
        };
        let Some(amount_minor) = extract_rub_amount_minor(&normalized[..pos])
            .or_else(|| extract_rub_amount_minor(&normalized))
        else {
            continue;
        };
        if amount_minor <= 0 {
            continue;
        }

        let raw_comment = normalized[pos..].trim().to_owned();
        result.push(RawBankTransaction {
            bank_code: BankCode::Custom,
            external_tx_id: None,
            amount_minor,
            currency: "RUB".to_owned(),
            raw_comment,
            sender_hint: None,
            occurred_at_unix: candidate.occurred_at_unix,
        });
    }
    result
}

fn extract_array<'a>(root: &'a Value, keys: &[&str]) -> Option<&'a Vec<Value>> {
    if let Some(arr) = root.as_array() {
        return Some(arr);
    }
    for key in keys {
        if let Some(arr) = root.get(*key).and_then(Value::as_array) {
            return Some(arr);
        }
    }
    None
}

fn is_incoming_direction(item: &Value) -> bool {
    if item.get("isIncoming").and_then(Value::as_bool) == Some(true) {
        return true;
    }
    let dir = item
        .get("direction")
        .or_else(|| item.get("type"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    matches!(dir.as_str(), "in" | "incoming" | "credit" | "inbound")
}

fn parse_amount_minor_from_value(val: &Value) -> Option<i64> {
    if let Some(num) = val.as_f64() {
        return Some((num * 100.0).round() as i64);
    }
    if let Some(minor) = val.get("minor").and_then(Value::as_i64) {
        return Some(minor);
    }
    val.get("value")
        .and_then(Value::as_f64)
        .map(|num| (num * 100.0).round() as i64)
}

fn parse_alfa_amount_minor(val: &Value) -> Option<i64> {
    if let (Some(value), Some(minor_units)) = (
        val.get("value").and_then(Value::as_i64),
        val.get("minorUnits").and_then(Value::as_i64),
    ) {
        return match minor_units {
            100 => Some(value),
            1 => Some(value * 100),
            units if units > 0 => Some(value * 100 / units),
            _ => None,
        };
    }
    parse_amount_minor_from_value(val)
}

fn normalize_currency(raw: &str) -> String {
    let upper = raw.trim().to_ascii_uppercase();
    if upper.is_empty() || upper == "RUR" {
        "RUB".to_owned()
    } else {
        upper
    }
}

fn first_non_empty_str(item: &Value, keys: &[&str]) -> String {
    first_non_empty_opt(item, keys).unwrap_or_default()
}

fn first_non_empty_opt(item: &Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(raw) = item.get(*key).and_then(Value::as_str) {
            let cleaned = sanitize_inline_text(raw);
            if !cleaned.is_empty() {
                return Some(cleaned);
            }
        }
    }
    None
}

fn extract_rub_amount_minor(text: &str) -> Option<i64> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let negative = i > 0 && (chars[i - 1] == '-' || chars[i - 1] == '−');
            let mut end = i;
            let mut raw = String::new();
            while end < chars.len() {
                let c = chars[end];
                if c.is_ascii_digit() {
                    raw.push(c);
                    end += 1;
                } else if (c == ' ' || c == '\u{a0}')
                    && end + 1 < chars.len()
                    && chars[end + 1].is_ascii_digit()
                {
                    end += 1;
                } else if (c == ',' || c == '.') && !raw.contains('.') {
                    if end + 1 < chars.len() && chars[end + 1].is_ascii_digit() {
                        raw.push('.');
                        end += 1;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            if !negative {
                let tail: String = chars[end..].iter().take(8).collect();
                let tail_trimmed = tail.trim_start().to_ascii_lowercase();
                if tail_trimmed.starts_with('₽')
                    || tail_trimmed.starts_with("rub")
                    || tail_trimmed.starts_with("руб")
                {
                    if let Ok(rub) = raw.parse::<f64>() {
                        return Some((rub * 100.0).round() as i64);
                    }
                }
            }
            i = end;
        } else {
            i += 1;
        }
    }
    None
}
