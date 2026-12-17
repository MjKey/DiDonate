use std::str::FromStr;

use chrono::Utc;
use donate_core::BankCode;
use integrations::NormalizedDonation;
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

use crate::local_db::{LocalDb, ModerationRuleRecord, StoredDonation};
use crate::AppState;

pub const CACHE_MODERATION_CONFIG: &str = "moderation_config";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModerationConfig {
    pub premoderation_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModerationOutcome {
    pub blocked: bool,
    pub sanitized_message: Option<String>,
    pub matched_rules: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModerationState {
    pub config: ModerationConfig,
    pub rules: Vec<ModerationRuleRecord>,
    pub pending: Vec<StoredDonation>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewModerationRule {
    pub rule_type: String,
    pub pattern: String,
    pub action: String,
}

pub fn load_config(db: &LocalDb) -> ModerationConfig {
    db.get_cache::<ModerationConfig>(CACHE_MODERATION_CONFIG)
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub fn apply_moderation(
    rules: &[ModerationRuleRecord],
    donor_name: Option<&str>,
    message: Option<&str>,
) -> ModerationOutcome {
    let mut blocked = false;
    let mut matched_rules = Vec::new();
    let mut current_msg = message.map(str::to_owned);

    let donor_lower = donor_name.unwrap_or("").trim().to_lowercase();

    for rule in rules.iter().filter(|r| r.is_enabled) {
        let pattern = rule.pattern.trim();
        if pattern.is_empty() {
            continue;
        }
        let pattern_lower = pattern.to_lowercase();
        match rule.rule_type.as_str() {
            "blocked_nick" => {
                if !donor_lower.is_empty() && donor_lower == pattern_lower {
                    blocked = true;
                    matched_rules.push(rule.id.clone());
                }
            }
            "stop_word" => {
                if let Some(ref text) = current_msg {
                    if text.to_lowercase().contains(&pattern_lower) {
                        matched_rules.push(rule.id.clone());
                        if rule.action == "block" {
                            blocked = true;
                        } else {
                            current_msg = Some(mask_case_insensitive(text, pattern));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    ModerationOutcome {
        blocked,
        sanitized_message: current_msg.filter(|s| !s.trim().is_empty()),
        matched_rules,
    }
}

fn mask_case_insensitive(haystack: &str, needle: &str) -> String {
    let lower_hay = haystack.to_lowercase();
    let lower_needle = needle.to_lowercase();
    if lower_needle.is_empty() {
        return haystack.to_owned();
    }
    if lower_hay.len() != haystack.len() {
        return haystack
            .split_whitespace()
            .map(|word| {
                if word.to_lowercase().contains(&lower_needle) {
                    "***".to_owned()
                } else {
                    word.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
    }

    let mut out = String::with_capacity(haystack.len());
    let mut cursor = 0;
    while let Some(pos) = lower_hay[cursor..].find(&lower_needle) {
        let abs = cursor + pos;
        out.push_str(&haystack[cursor..abs]);
        out.push_str("***");
        cursor = abs + lower_needle.len();
    }
    out.push_str(&haystack[cursor..]);
    out
}

fn build_state(db: &LocalDb) -> Result<ModerationState, String> {
    Ok(ModerationState {
        config: load_config(db),
        rules: db.list_moderation_rules()?,
        pending: db.list_pending_moderation_donations()?,
    })
}

#[tauri::command]
pub fn moderation_get_state(state: State<'_, AppState>) -> Result<ModerationState, String> {
    build_state(&state.db)
}

#[tauri::command]
pub fn moderation_set_config(
    state: State<'_, AppState>,
    config: ModerationConfig,
) -> Result<ModerationState, String> {
    state.db.set_cache(CACHE_MODERATION_CONFIG, &config)?;
    build_state(&state.db)
}

#[tauri::command]
pub fn moderation_add_rule(
    state: State<'_, AppState>,
    input: NewModerationRule,
) -> Result<ModerationState, String> {
    let pattern = input.pattern.trim().to_owned();
    if pattern.is_empty() {
        return Err("Укажите слово или никнейм для правила".to_owned());
    }
    let rule_type = match input.rule_type.as_str() {
        "blocked_nick" => "blocked_nick".to_owned(),
        _ => "stop_word".to_owned(),
    };
    let action = match input.action.as_str() {
        "block" => "block".to_owned(),
        _ => "mask".to_owned(),
    };
    let rule = ModerationRuleRecord {
        id: Uuid::new_v4().to_string(),
        rule_type,
        pattern,
        action,
        is_enabled: true,
    };
    state.db.upsert_moderation_rule(&rule)?;
    build_state(&state.db)
}

#[tauri::command]
pub fn moderation_delete_rule(
    state: State<'_, AppState>,
    id: String,
) -> Result<ModerationState, String> {
    state.db.delete_moderation_rule(&id)?;
    build_state(&state.db)
}

#[tauri::command]
pub fn moderation_decide(
    state: State<'_, AppState>,
    donation_id: String,
    decision: String,
) -> Result<ModerationState, String> {
    let stored = state
        .db
        .get_donation(&donation_id)?
        .ok_or_else(|| "Донат не найден".to_owned())?;

    match decision.as_str() {
        "approve" => {
            state
                .db
                .update_donation_moderation(&stored.id, "approved", "queued", None)?;
            push_approved_to_queue(&state, stored, true);
        }
        "hide_text" => {
            state
                .db
                .update_donation_moderation(&stored.id, "approved", "queued", Some(None))?;
            push_approved_to_queue(&state, stored, false);
        }
        "reject" => {
            state
                .db
                .update_donation_moderation(&stored.id, "rejected", "rejected", None)?;
        }
        _ => return Err("Неизвестное решение премодерации".to_owned()),
    }

    build_state(&state.db)
}

fn push_approved_to_queue(state: &AppState, stored: StoredDonation, keep_message: bool) {
    let _ = state.db.add_donation_to_active_goals(stored.amount_minor);
    state.forwarder.enqueue_donation(&state.db, &stored.id);
    let normalized = NormalizedDonation {
        id: stored.id,
        dedup_key: stored.dedup_key,
        bank_code: BankCode::from_str(&stored.bank_code).unwrap_or(BankCode::Custom),
        amount_minor: stored.amount_minor,
        currency: stored.currency,
        donor_name: stored.donor_name,
        message: if keep_message { stored.message } else { None },
        received_at_iso: if stored.received_at.is_empty() {
            Utc::now().to_rfc3339()
        } else {
            stored.received_at
        },
    };
    state.alert_queue.push(normalized);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(id: &str, rule_type: &str, pattern: &str, action: &str) -> ModerationRuleRecord {
        ModerationRuleRecord {
            id: id.to_owned(),
            rule_type: rule_type.to_owned(),
            pattern: pattern.to_owned(),
            action: action.to_owned(),
            is_enabled: true,
        }
    }

    #[test]
    fn stop_words_mask_and_block() {
        let mask_rules = vec![rule("1", "stop_word", "badword", "mask")];
        let masked = apply_moderation(&mask_rules, Some("Viewer"), Some("Hello BADWORD world"));
        assert!(!masked.blocked);
        assert_eq!(masked.sanitized_message.as_deref(), Some("Hello *** world"));

        let block_rules = vec![rule("2", "stop_word", "banme", "block")];
        let blocked = apply_moderation(&block_rules, Some("Viewer"), Some("banme please"));
        assert!(blocked.blocked);
    }

    #[test]
    fn blocked_nick_rejects_donation() {
        let rules = vec![rule("1", "blocked_nick", "TrollUser", "block")];
        let outcome = apply_moderation(&rules, Some("trolluser"), Some("Привет"));
        assert!(outcome.blocked);
        assert_eq!(outcome.matched_rules, vec!["1"]);
    }
}
