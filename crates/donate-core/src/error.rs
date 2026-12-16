use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
pub enum CoreError {
    #[error("card number is empty")]
    EmptyCardNumber,
    #[error("card number contains non-digit characters")]
    InvalidCardCharacters,
    #[error("card number length {len} is invalid (expected 16..=19 digits)")]
    InvalidCardLength { len: usize },
    #[error("card number failed Luhn checksum validation")]
    InvalidCardLuhn,
    #[error("unknown bank code: {0}")]
    UnknownBankCode(String),
}
