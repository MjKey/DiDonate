use donate_core::{
    all_banks, find_bank, format_comment, luhn_check, parse_comment, sanitize_inline_text,
    validate_card, BankCode, CommentFormatOptions, CoreError, DEFAULT_COMMENT_PREFIX,
};

#[test]
fn all_eight_banks_can_format_default_comment() {
    for meta in all_banks() {
        let opts = CommentFormatOptions {
            bank: meta.code,
            ..Default::default()
        };
        let res = format_comment(Some("Viewer"), Some("Hello!"), &opts);
        assert!(res.text.starts_with(DEFAULT_COMMENT_PREFIX));
        assert!(res.char_count <= meta.max_comment_length);
    }
}

#[test]
fn remaining_for_message_decreases_as_text_grows() {
    let opts = CommentFormatOptions {
        bank: BankCode::Alfa,
        ..Default::default()
    };
    let empty = format_comment(Some("Bob"), None, &opts);
    let small = format_comment(Some("Bob"), Some("Hi"), &opts);
    assert!(empty.remaining_for_message > small.remaining_for_message);
    assert_eq!(empty.remaining_for_message - small.remaining_for_message, 2);
}

#[test]
fn extremely_long_custom_prefix_still_bounds_output() {
    let opts = CommentFormatOptions {
        prefix: "Префикс ".repeat(40),
        bank: BankCode::Alfa,
        ..Default::default()
    };
    let res = format_comment(Some("Nick"), Some("Msg"), &opts);
    assert!(res.truncated);
    assert!(res.char_count <= find_bank(BankCode::Alfa).max_comment_length);
}

#[test]
fn sanitize_collapses_unicode_spaces_and_control_chars() {
    let cleaned = sanitize_inline_text(" \u{0007}Привет\u{00A0}\u{00A0}мир\n\r\t! ");
    assert_eq!(cleaned, "Привет мир !");
}

#[test]
fn parse_comment_with_custom_prefix_works() {
    let parsed = parse_comment(
        "Донат стримеру от Лера - Спасибо за контент",
        Some("Донат стримеру"),
    );
    assert!(parsed.matched_prefix);
    assert_eq!(parsed.donor_name.as_deref(), Some("Лера"));
    assert_eq!(parsed.message.as_deref(), Some("Спасибо за контент"));
}

#[test]
fn parse_comment_prefix_must_not_match_partial_word() {
    let parsed = parse_comment("Благотворительный донат [Подарок]extra от Вася", None);
    assert!(!parsed.matched_prefix);
}

#[test]
fn parse_comment_handles_prefix_followed_by_dash_without_spaces() {
    let parsed = parse_comment("Благотворительный донат [Подарок]-Быстрый текст", None);
    assert!(parsed.matched_prefix);
    assert_eq!(parsed.donor_name, None);
    assert_eq!(parsed.message.as_deref(), Some("Быстрый текст"));
}

#[test]
fn luhn_rejects_empty_and_non_ascii_strings() {
    assert!(!luhn_check(""));
    assert!(!luhn_check("2202 2012 3456 7895"));
    assert!(!luhn_check("1234abcd"));
}

#[test]
fn validate_card_supports_tab_and_newline_whitespace_around_digits() {
    let card = validate_card(" 2202\t2012\n3456 7895 ").unwrap();
    assert_eq!(card.last4, "7895");
}

#[test]
fn validate_card_rejects_short_and_long_boundaries() {
    assert_eq!(
        validate_card("123456789012345").unwrap_err(),
        CoreError::InvalidCardLength { len: 15 }
    );
    assert_eq!(
        validate_card("12345678901234567890").unwrap_err(),
        CoreError::InvalidCardLength { len: 20 }
    );
}
