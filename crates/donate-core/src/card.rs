use serde::{Deserialize, Serialize};

use crate::error::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentSystem {
    Mir,
    Visa,
    Mastercard,
    UnionPay,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidatedCard {
    pub normalized: String,
    pub formatted: String,
    pub masked: String,
    pub last4: String,
    pub payment_system: PaymentSystem,
}

pub fn normalize_card_number(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::EmptyCardNumber);
    }

    let mut digits = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if ch.is_whitespace() || ch == '-' {
            continue;
        } else {
            return Err(CoreError::InvalidCardCharacters);
        }
    }

    if digits.is_empty() {
        return Err(CoreError::EmptyCardNumber);
    }

    let len = digits.len();
    if !(16..=19).contains(&len) {
        return Err(CoreError::InvalidCardLength { len });
    }

    Ok(digits)
}

pub fn luhn_check(digits: &str) -> bool {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }

    let mut sum = 0u32;
    let mut double = false;
    for b in digits.bytes().rev() {
        let mut d = u32::from(b - b'0');
        if double {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        sum += d;
        double = !double;
    }
    sum.is_multiple_of(10)
}

pub fn detect_payment_system(digits: &str) -> PaymentSystem {
    if digits.len() < 4 {
        return PaymentSystem::Unknown;
    }

    if let Ok(prefix4) = digits[..4].parse::<u16>() {
        if (2200..=2204).contains(&prefix4) {
            return PaymentSystem::Mir;
        }
        if (2221..=2720).contains(&prefix4) {
            return PaymentSystem::Mastercard;
        }
    }

    if digits.starts_with('4') {
        return PaymentSystem::Visa;
    }

    if let Ok(prefix2) = digits[..2].parse::<u8>() {
        if (51..=55).contains(&prefix2) {
            return PaymentSystem::Mastercard;
        }
        if prefix2 == 62 {
            return PaymentSystem::UnionPay;
        }
    }

    PaymentSystem::Unknown
}

pub fn format_card_groups(digits: &str) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / 4);
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && idx.is_multiple_of(4) {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

pub fn mask_card(digits: &str) -> String {
    let last4 = digits
        .get(digits.len().saturating_sub(4)..)
        .unwrap_or(digits);
    format!("•••• •••• •••• {last4}")
}

pub fn validate_card(raw: &str) -> Result<ValidatedCard, CoreError> {
    let normalized = normalize_card_number(raw)?;
    if !luhn_check(&normalized) {
        return Err(CoreError::InvalidCardLuhn);
    }
    let last4 = normalized[normalized.len() - 4..].to_owned();
    let formatted = format_card_groups(&normalized);
    let masked = mask_card(&normalized);
    let payment_system = detect_payment_system(&normalized);

    Ok(ValidatedCard {
        normalized,
        formatted,
        masked,
        last4,
        payment_system,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_mir_with_spaces() {
        let res = validate_card("2202 2012 3456 7895").unwrap();
        assert_eq!(res.normalized, "2202201234567895");
        assert_eq!(res.formatted, "2202 2012 3456 7895");
        assert_eq!(res.masked, "•••• •••• •••• 7895");
        assert_eq!(res.last4, "7895");
        assert_eq!(res.payment_system, PaymentSystem::Mir);
    }

    #[test]
    fn validates_19_digit_mir_with_dashes() {
        let res = validate_card("2200-7001-2345-6789-012").unwrap();
        assert_eq!(res.normalized, "2200700123456789012");
        assert_eq!(res.formatted, "2200 7001 2345 6789 012");
        assert_eq!(res.last4, "9012");
        assert_eq!(res.payment_system, PaymentSystem::Mir);
    }

    #[test]
    fn validates_visa() {
        let res = validate_card("4276380012345679").unwrap();
        assert_eq!(res.payment_system, PaymentSystem::Visa);
    }

    #[test]
    fn validates_mastercard_5x_and_2221_range() {
        let mc5 = validate_card("5536913812345672").unwrap();
        assert_eq!(mc5.payment_system, PaymentSystem::Mastercard);

        let mc2 = validate_card("2221001234567896").unwrap();
        assert_eq!(mc2.payment_system, PaymentSystem::Mastercard);
    }

    #[test]
    fn validates_unionpay_and_unknown() {
        let up = validate_card("6200001234567892").unwrap();
        assert_eq!(up.payment_system, PaymentSystem::UnionPay);

        let unk = validate_card("3500001234567896").unwrap();
        assert_eq!(unk.payment_system, PaymentSystem::Unknown);
    }

    #[test]
    fn rejects_invalid_luhn() {
        let err = validate_card("2202 2012 3456 7890").unwrap_err();
        assert_eq!(err, CoreError::InvalidCardLuhn);
    }

    #[test]
    fn rejects_invalid_lengths() {
        assert_eq!(
            validate_card("220220123456789").unwrap_err(),
            CoreError::InvalidCardLength { len: 15 }
        );
        assert_eq!(
            validate_card("22022012345678901234").unwrap_err(),
            CoreError::InvalidCardLength { len: 20 }
        );
    }

    #[test]
    fn rejects_empty_and_non_digits() {
        assert_eq!(
            validate_card("   ").unwrap_err(),
            CoreError::EmptyCardNumber
        );
        assert_eq!(
            validate_card("---").unwrap_err(),
            CoreError::EmptyCardNumber
        );
        assert_eq!(
            validate_card("2202 2012 abcd 7895").unwrap_err(),
            CoreError::InvalidCardCharacters
        );
    }
}
