use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use sha2::{Digest, Sha256};

use crate::error::ApiError;

static RESERVED_SLUGS: &[&str] = &[
    "api",
    "dashboard",
    "login",
    "logout",
    "u",
    "admin",
    "health",
    "static",
    "_next",
    "auth",
    "settings",
    "app",
    "about",
    "terms",
    "privacy",
];

pub fn validate_slug(raw: &str) -> Result<String, ApiError> {
    let normalized = raw.trim().to_ascii_lowercase();
    let len = normalized.len();
    if !(3..=32).contains(&len) {
        return Err(ApiError::bad_request(
            "invalid_slug",
            "Адрес страницы должен содержать от 3 до 32 символов",
        ));
    }

    let valid_chars = normalized
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
    if !valid_chars {
        return Err(ApiError::bad_request(
            "invalid_slug",
            "Разрешены только латинские буквы, цифры, '-' и '_'",
        ));
    }

    if RESERVED_SLUGS.contains(&normalized.as_str()) {
        return Err(ApiError::bad_request(
            "reserved_slug",
            "Этот адрес зарезервирован системой",
        ));
    }

    Ok(normalized)
}

pub fn generate_initial_slug(twitch_login: &str) -> String {
    let mut clean: String = twitch_login
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_' || *c == '-')
        .take(28)
        .collect();

    if clean.len() < 3 {
        clean = format!("streamer_{clean}");
    }
    if RESERVED_SLUGS.contains(&clean.as_str()) {
        clean = format!("{clean}_live");
    }
    clean
}

pub fn pkce_code_challenge(code_verifier: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(code_verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_validation_accepts_and_rejects_correctly() {
        assert_eq!(validate_slug("  MjKey_99 ").unwrap(), "mjkey_99");
        assert!(validate_slug("ab").is_err());
        assert!(validate_slug("dashboard").is_err());
        assert!(validate_slug("bad/slug").is_err());
        assert!(validate_slug("стример").is_err());
    }

    #[test]
    fn initial_slug_handles_reserved_and_short_logins() {
        assert_eq!(generate_initial_slug("Admin"), "admin_live");
        assert_eq!(generate_initial_slug("xy"), "streamer_xy");
        assert_eq!(generate_initial_slug("MjKey"), "mjkey");
    }

    #[test]
    fn pkce_challenge_matches_rfc7636_vector() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            pkce_code_challenge(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }
}
