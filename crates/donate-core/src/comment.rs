use serde::{Deserialize, Serialize};

use crate::banks::{find_bank, BankCode};

pub const DEFAULT_COMMENT_PREFIX: &str = "Благотворительный донат [Подарок]";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentFormatOptions {
    pub prefix: String,
    pub bank: BankCode,
    pub max_nick_len: usize,
}

impl Default for CommentFormatOptions {
    fn default() -> Self {
        Self {
            prefix: DEFAULT_COMMENT_PREFIX.to_owned(),
            bank: BankCode::Custom,
            max_nick_len: 32,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormattedComment {
    pub text: String,
    pub char_count: usize,
    pub max_chars: usize,
    pub remaining_for_message: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedDonationComment {
    pub matched_prefix: bool,
    pub donor_name: Option<String>,
    pub message: Option<String>,
    pub is_anonymous: bool,
}

pub fn sanitize_inline_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = true;

    for ch in raw.chars() {
        let normalized = if ch.is_control() || ch.is_whitespace() {
            ' '
        } else {
            ch
        };

        if normalized == ' ' {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(normalized);
            prev_space = false;
        }
    }

    if out.ends_with(' ') {
        out.pop();
    }
    out
}

fn truncate_chars(input: &str, max_chars: usize) -> (String, bool) {
    let count = input.chars().count();
    if count <= max_chars {
        return (input.to_owned(), false);
    }
    let truncated: String = input.chars().take(max_chars).collect();
    (truncated.trim_end().to_owned(), true)
}

pub fn format_comment(
    nickname: Option<&str>,
    message: Option<&str>,
    opts: &CommentFormatOptions,
) -> FormattedComment {
    let max_chars = find_bank(opts.bank).max_comment_length;
    let raw_prefix = sanitize_inline_text(&opts.prefix);
    let prefix = if raw_prefix.is_empty() {
        DEFAULT_COMMENT_PREFIX.to_owned()
    } else {
        raw_prefix
    };

    let clean_nick = nickname
        .map(sanitize_inline_text)
        .filter(|s| !s.is_empty())
        .map(|s| truncate_chars(&s, opts.max_nick_len).0)
        .filter(|s| !s.is_empty());

    let clean_msg = message.map(sanitize_inline_text).filter(|s| !s.is_empty());

    let base_head = match &clean_nick {
        Some(nick) => format!("{prefix} от {nick}"),
        None => prefix,
    };
    let head_len = base_head.chars().count();
    let separator = " - ";
    let sep_len = separator.chars().count();

    let (text, truncated) = match clean_msg {
        Some(msg) => {
            let budget = max_chars.saturating_sub(head_len + sep_len);
            if budget == 0 {
                let (head_cut, was_cut) = truncate_chars(&base_head, max_chars);
                (head_cut, was_cut || !msg.is_empty())
            } else {
                let (msg_cut, was_cut) = truncate_chars(&msg, budget);
                if msg_cut.is_empty() {
                    (base_head, true)
                } else {
                    (format!("{base_head}{separator}{msg_cut}"), was_cut)
                }
            }
        }
        None => truncate_chars(&base_head, max_chars),
    };

    let char_count = text.chars().count();
    let min_with_sep = head_len + sep_len;
    let remaining_for_message = if char_count >= max_chars {
        0
    } else if text.chars().count() > head_len {
        max_chars.saturating_sub(char_count)
    } else {
        max_chars.saturating_sub(min_with_sep)
    };

    FormattedComment {
        text,
        char_count,
        max_chars,
        remaining_for_message,
        truncated,
    }
}

fn starts_with_prefix_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let prefix_lower = prefix.to_lowercase();
    let prefix_char_len = prefix.chars().count();
    let text_prefix: String = text.chars().take(prefix_char_len).collect();
    if text_prefix.to_lowercase() != prefix_lower {
        return None;
    }

    let byte_idx = text
        .char_indices()
        .nth(prefix_char_len)
        .map(|(idx, _)| idx)
        .unwrap_or(text.len());
    let rest = &text[byte_idx..];

    if rest.is_empty()
        || rest.starts_with(' ')
        || rest.starts_with('-')
        || rest.starts_with('–')
        || rest.starts_with('-')
    {
        Some(rest.trim_start())
    } else {
        None
    }
}

fn split_dash_separator(input: &str) -> Option<(&str, &str)> {
    let mut earliest: Option<(usize, usize)> = None;
    for sep in [" - ", " – ", " - "] {
        if let Some(pos) = input.find(sep) {
            match earliest {
                Some((best_pos, _)) if pos >= best_pos => {}
                _ => earliest = Some((pos, sep.len())),
            }
        }
    }
    let (pos, sep_len) = earliest?;
    Some((input[..pos].trim(), input[pos + sep_len..].trim()))
}

pub fn parse_comment(raw_comment: &str, expected_prefix: Option<&str>) -> ParsedDonationComment {
    let cleaned = sanitize_inline_text(raw_comment);
    if cleaned.is_empty() {
        return ParsedDonationComment {
            matched_prefix: false,
            donor_name: None,
            message: None,
            is_anonymous: true,
        };
    }

    let prefix = expected_prefix
        .map(sanitize_inline_text)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_COMMENT_PREFIX.to_owned());

    let Some(rest) = starts_with_prefix_ci(&cleaned, &prefix) else {
        return ParsedDonationComment {
            matched_prefix: false,
            donor_name: None,
            message: None,
            is_anonymous: true,
        };
    };

    if rest.is_empty() {
        return ParsedDonationComment {
            matched_prefix: true,
            donor_name: None,
            message: None,
            is_anonymous: true,
        };
    }

    for lead in ["-", "–", "-"] {
        if let Some(after_dash) = rest.strip_prefix(lead) {
            let msg = after_dash.trim();
            let message = if msg.is_empty() {
                None
            } else {
                Some(msg.to_owned())
            };
            return ParsedDonationComment {
                matched_prefix: true,
                donor_name: None,
                message,
                is_anonymous: true,
            };
        }
    }

    let after_ot = ["от ", "ОТ ", "От "]
        .iter()
        .find_map(|kw| rest.strip_prefix(kw));

    if let Some(after_ot) = after_ot {
        if let Some((nick_part, msg_part)) = split_dash_separator(after_ot) {
            let donor_name = if nick_part.is_empty() {
                None
            } else {
                Some(nick_part.to_owned())
            };
            let message = if msg_part.is_empty() {
                None
            } else {
                Some(msg_part.to_owned())
            };
            let is_anonymous = donor_name.is_none();
            return ParsedDonationComment {
                matched_prefix: true,
                donor_name,
                message,
                is_anonymous,
            };
        }

        let nick_only = after_ot.trim();
        let donor_name = if nick_only.is_empty() {
            None
        } else {
            Some(nick_only.to_owned())
        };
        let is_anonymous = donor_name.is_none();
        return ParsedDonationComment {
            matched_prefix: true,
            donor_name,
            message: None,
            is_anonymous,
        };
    }

    if let Some((left, right)) = split_dash_separator(rest) {
        let msg = if left.is_empty() { right } else { rest };
        let message = if msg.is_empty() {
            None
        } else {
            Some(msg.to_owned())
        };
        return ParsedDonationComment {
            matched_prefix: true,
            donor_name: None,
            message,
            is_anonymous: true,
        };
    }

    ParsedDonationComment {
        matched_prefix: true,
        donor_name: None,
        message: Some(rest.to_owned()),
        is_anonymous: true,
    }
}

pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_all_four_combinations() {
        let opts = CommentFormatOptions {
            bank: BankCode::Tbank,
            ..Default::default()
        };

        let f1 = format_comment(Some("Вася"), Some("На кофе!"), &opts);
        assert_eq!(
            f1.text,
            "Благотворительный донат [Подарок] от Вася - На кофе!"
        );
        assert!(!f1.truncated);

        let f2 = format_comment(Some("Вася"), None, &opts);
        assert_eq!(f2.text, "Благотворительный донат [Подарок] от Вася");

        let f3 = format_comment(None, Some("На кофе!"), &opts);
        assert_eq!(f3.text, "Благотворительный донат [Подарок] - На кофе!");

        let f4 = format_comment(None, None, &opts);
        assert_eq!(f4.text, "Благотворительный донат [Подарок]");
    }

    #[test]
    fn format_sanitizes_newlines_and_spaces() {
        let opts = CommentFormatOptions::default();
        let res = format_comment(
            Some("  Mega\n\tNick  "),
            Some("Привет\r\n  стример!   Как дела? "),
            &opts,
        );
        assert_eq!(
            res.text,
            "Благотворительный донат [Подарок] от Mega Nick - Привет стример! Как дела?"
        );
    }

    #[test]
    fn format_truncates_utf8_message_within_bank_limit() {
        let opts = CommentFormatOptions {
            bank: BankCode::Alfa, // 140 chars
            ..Default::default()
        };
        let long_msg = "🔥Привет!".repeat(30);
        let res = format_comment(Some("Donor"), Some(&long_msg), &opts);
        assert!(res.truncated);
        assert!(res.char_count <= 140);
        assert_eq!(res.remaining_for_message, 0);
    }

    #[test]
    fn format_truncates_long_nickname() {
        let opts = CommentFormatOptions {
            max_nick_len: 5,
            ..Default::default()
        };
        let res = format_comment(Some("ОченьДлинныйНик"), None, &opts);
        assert_eq!(res.text, "Благотворительный донат [Подарок] от Очень");
    }

    #[test]
    fn format_custom_prefix_and_empty_fallback() {
        let custom = CommentFormatOptions {
            prefix: "Подарок стримеру".to_owned(),
            ..Default::default()
        };
        assert_eq!(
            format_comment(Some("Alex"), Some("GG"), &custom).text,
            "Подарок стримеру от Alex - GG"
        );

        let empty_prefix = CommentFormatOptions {
            prefix: "   ".to_owned(),
            ..Default::default()
        };
        assert_eq!(
            format_comment(None, None, &empty_prefix).text,
            DEFAULT_COMMENT_PREFIX
        );
    }

    #[test]
    fn parse_all_four_combinations_and_roundtrip() {
        let opts = CommentFormatOptions::default();

        let cases = [
            (Some("SuperViewer"), Some("Го на босса!")),
            (Some("SuperViewer"), None),
            (None, Some("Анонимная поддержка")),
            (None, None),
        ];

        for (nick, msg) in cases {
            let formatted = format_comment(nick, msg, &opts);
            let parsed = parse_comment(&formatted.text, None);
            assert!(parsed.matched_prefix);
            assert_eq!(parsed.donor_name.as_deref(), nick);
            assert_eq!(parsed.message.as_deref(), msg);
            assert_eq!(parsed.is_anonymous, nick.is_none());
        }
    }

    #[test]
    fn parse_supports_various_dashes_and_inner_dashes() {
        let p1 = parse_comment(
            "Благотворительный донат [Подарок] от Кира - Топ стрим - 10/10!",
            None,
        );
        assert!(p1.matched_prefix);
        assert_eq!(p1.donor_name.as_deref(), Some("Кира"));
        assert_eq!(p1.message.as_deref(), Some("Топ стрим - 10/10!"));

        let p2 = parse_comment("Благотворительный донат [Подарок] – Просто так", None);
        assert!(p2.matched_prefix);
        assert_eq!(p2.donor_name, None);
        assert_eq!(p2.message.as_deref(), Some("Просто так"));
    }

    #[test]
    fn parse_is_case_insensitive_on_prefix_and_ot() {
        let parsed = parse_comment(
            "благотворительный донат [подарок] ОТ MjKey - Держи на чай",
            None,
        );
        assert!(parsed.matched_prefix);
        assert_eq!(parsed.donor_name.as_deref(), Some("MjKey"));
        assert_eq!(parsed.message.as_deref(), Some("Держи на чай"));
    }

    #[test]
    fn parse_ignores_non_donation_transfers_and_empty() {
        let regular = parse_comment("Возврат долга за обед", None);
        assert!(!regular.matched_prefix);
        assert_eq!(regular.donor_name, None);
        assert_eq!(regular.message, None);

        let empty = parse_comment("   \n ", None);
        assert!(!empty.matched_prefix);
    }

    #[test]
    fn parse_handles_truncated_comment_without_dash() {
        let parsed = parse_comment("Благотворительный донат [Подарок] от НикБезХвоста", None);
        assert!(parsed.matched_prefix);
        assert_eq!(parsed.donor_name.as_deref(), Some("НикБезХвоста"));
        assert_eq!(parsed.message, None);
    }

    #[test]
    fn escape_html_neutralizes_xss_payload() {
        let xss = "<img src=x onerror=\"alert('xss')\"> & 'test'";
        let escaped = escape_html(xss);
        assert!(!escaped.contains('<'));
        assert!(!escaped.contains('>'));
        assert_eq!(
            escaped,
            "&lt;img src=x onerror=&quot;alert(&#x27;xss&#x27;)&quot;&gt; &amp; &#x27;test&#x27;"
        );
    }
}
