#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::str::FromStr;

use bank_adapters::BankSessionState;
use donate_core::{
    all_banks, format_comment, parse_comment, validate_card, BankCode, BankDto,
    CommentFormatOptions, FormattedComment, ParsedDonationComment, ValidatedCard,
};
use integrations::NormalizedDonation;
use serde::Serialize;

#[derive(Debug, Serialize)]
struct AppInfo {
    name: &'static str,
    version: &'static str,
    mode: &'static str,
    initial_bank_state: BankSessionState,
}

#[tauri::command]
fn get_app_info() -> AppInfo {
    AppInfo {
        name: "DiDonate",
        version: env!("CARGO_PKG_VERSION"),
        mode: "Zero-Knowledge Local Core",
        initial_bank_state: BankSessionState::Disconnected,
    }
}

#[tauri::command]
fn get_supported_banks() -> Vec<BankDto> {
    all_banks().iter().map(BankDto::from).collect()
}

#[tauri::command]
fn validate_card_number(raw: String) -> Result<ValidatedCard, String> {
    validate_card(&raw).map_err(|err| err.to_string())
}

#[tauri::command]
fn format_donation_comment(
    nickname: Option<String>,
    message: Option<String>,
    bank_code: Option<String>,
) -> FormattedComment {
    let bank = bank_code
        .as_deref()
        .and_then(|code| BankCode::from_str(code).ok())
        .unwrap_or(BankCode::Custom);

    let opts = CommentFormatOptions {
        bank,
        ..Default::default()
    };

    format_comment(nickname.as_deref(), message.as_deref(), &opts)
}

#[tauri::command]
fn parse_donation_comment(raw_comment: String) -> ParsedDonationComment {
    parse_comment(&raw_comment, None)
}

#[tauri::command]
fn preview_donation_dto(donor_name: Option<String>, message: Option<String>) -> NormalizedDonation {
    NormalizedDonation {
        id: "preview".to_owned(),
        dedup_key: "preview".to_owned(),
        bank_code: BankCode::Tbank,
        amount_minor: 50_000,
        currency: "RUB".to_owned(),
        donor_name,
        message,
        received_at_iso: "2026-12-16T00:00:00Z".to_owned(),
    }
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            get_supported_banks,
            validate_card_number,
            format_donation_comment,
            parse_donation_comment,
            preview_donation_dto
        ])
        .run(tauri::generate_context!())
        .expect("error while running DiDonate desktop application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_commands_smoke_test() {
        let info = get_app_info();
        assert_eq!(info.name, "DiDonate");
        assert_eq!(get_supported_banks().len(), 8);

        let formatted = format_donation_comment(
            Some("TestUser".to_owned()),
            Some("Привет".to_owned()),
            Some("tbank".to_owned()),
        );
        let parsed = parse_donation_comment(formatted.text);
        assert!(parsed.matched_prefix);
        assert_eq!(parsed.donor_name.as_deref(), Some("TestUser"));
        assert_eq!(parsed.message.as_deref(), Some("Привет"));
    }
}
