use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::api_client::{ApiPage, ApiPaymentMethod, ApiUser};
use crate::secrets;

pub const CACHE_PROFILE: &str = "profile";
pub const CACHE_CARDS: &str = "cards";
pub const CACHE_FINGERPRINT: &str = "cards_fingerprint";
pub const CACHE_STORAGE_MODE: &str = "storage_mode";
pub const CACHE_PUBLISH_ENABLED: &str = "publish_enabled";
pub const CACHE_BANK_FILTER: &str = "bank_filter";

const SCHEMA_V1: &str = r#"
CREATE TABLE IF NOT EXISTS app_cache (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS donations (
    id TEXT PRIMARY KEY,
    dedup_key TEXT UNIQUE NOT NULL,
    bank_code TEXT NOT NULL,
    external_tx_id TEXT,
    amount_minor INTEGER NOT NULL,
    currency TEXT NOT NULL DEFAULT 'RUB',
    donor_name TEXT,
    message TEXT,
    raw_comment TEXT NOT NULL DEFAULT '',
    is_anonymous INTEGER NOT NULL DEFAULT 0,
    is_test INTEGER NOT NULL DEFAULT 0,
    moderation_status TEXT NOT NULL DEFAULT 'approved',
    alert_status TEXT NOT NULL DEFAULT 'queued',
    received_at TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS seen_transactions (
    dedup_key TEXT PRIMARY KEY,
    bank_code TEXT NOT NULL,
    first_seen_at TEXT NOT NULL,
    is_baseline INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS widgets (
    id TEXT PRIMARY KEY,
    widget_type TEXT NOT NULL,
    name TEXT NOT NULL,
    config_json TEXT NOT NULL,
    is_enabled INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS alert_variations (
    id TEXT PRIMARY KEY,
    widget_id TEXT NOT NULL REFERENCES widgets(id) ON DELETE CASCADE,
    priority INTEGER NOT NULL,
    condition_type TEXT NOT NULL,
    condition_value_json TEXT NOT NULL,
    config_json TEXT NOT NULL,
    is_enabled INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS donation_goals (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    target_minor INTEGER NOT NULL,
    current_minor INTEGER NOT NULL DEFAULT 0,
    manual_offset_minor INTEGER NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'RUB',
    starts_at TEXT,
    ends_at TEXT,
    style_json TEXT NOT NULL,
    is_active INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS integrations (
    id TEXT PRIMARY KEY,
    provider TEXT NOT NULL,
    is_enabled INTEGER NOT NULL DEFAULT 0,
    config_json TEXT NOT NULL,
    secret_ref TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS forward_deliveries (
    id TEXT PRIMARY KEY,
    donation_id TEXT NOT NULL REFERENCES donations(id) ON DELETE CASCADE,
    integration_id TEXT NOT NULL REFERENCES integrations(id) ON DELETE CASCADE,
    status TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    next_retry_at TEXT,
    delivered_at TEXT
);

CREATE TABLE IF NOT EXISTS moderation_rules (
    id TEXT PRIMARY KEY,
    rule_type TEXT NOT NULL,
    pattern TEXT NOT NULL,
    action TEXT NOT NULL,
    is_enabled INTEGER NOT NULL DEFAULT 1
);
"#;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedCard {
    pub id: Uuid,
    pub bank_code: String,
    pub custom_bank_name: Option<String>,
    pub card_number: String,
    pub recipient_name: Option<String>,
    pub is_enabled: bool,
    pub sort_order: i32,
}

impl From<&ApiPaymentMethod> for CachedCard {
    fn from(value: &ApiPaymentMethod) -> Self {
        Self {
            id: Uuid::parse_str(&value.id).unwrap_or_else(|_| Uuid::new_v4()),
            bank_code: value.bank_code.clone(),
            custom_bank_name: value.custom_bank_name.clone(),
            card_number: value.card_number.clone(),
            recipient_name: value.recipient_name.clone(),
            is_enabled: value.is_enabled,
            sort_order: value.sort_order,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedProfile {
    pub user: ApiUser,
    pub page: ApiPage,
    pub synced_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredDonation {
    pub id: String,
    pub dedup_key: String,
    pub bank_code: String,
    pub amount_minor: i64,
    pub currency: String,
    pub donor_name: Option<String>,
    pub message: Option<String>,
    pub raw_comment: String,
    pub is_anonymous: bool,
    pub is_test: bool,
    pub moderation_status: String,
    pub alert_status: String,
    pub received_at: String,
    pub created_at: String,
}

fn row_to_donation(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredDonation> {
    Ok(StoredDonation {
        id: row.get(0)?,
        dedup_key: row.get(1)?,
        bank_code: row.get(2)?,
        amount_minor: row.get(3)?,
        currency: row.get(4)?,
        donor_name: row.get(5)?,
        message: row.get(6)?,
        raw_comment: row.get(7)?,
        is_anonymous: row.get::<_, i64>(8)? != 0,
        is_test: row.get::<_, i64>(9)? != 0,
        moderation_status: row.get(10)?,
        alert_status: row.get(11)?,
        received_at: row.get(12)?,
        created_at: row.get(13)?,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModerationRuleRecord {
    pub id: String,
    pub rule_type: String,
    pub pattern: String,
    pub action: String,
    pub is_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertVariationRecord {
    pub id: String,
    pub widget_id: String,
    pub priority: i32,
    pub condition_type: String,
    pub condition_value_json: String,
    pub config_json: String,
    pub is_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DonationGoalRecord {
    pub id: String,
    pub title: String,
    pub target_minor: i64,
    pub current_minor: i64,
    pub manual_offset_minor: i64,
    pub currency: String,
    pub starts_at: Option<String>,
    pub ends_at: Option<String>,
    pub style_json: String,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopDonor {
    pub donor_name: String,
    pub total_minor: i64,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatsSummary {
    pub last_donor: Option<String>,
    pub last_amount_minor: Option<i64>,
    pub last_currency: String,
    pub total_amount_minor: i64,
    pub donations_count: i64,
    pub top_donors: Vec<TopDonor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegrationRecord {
    pub id: String,
    pub provider: String,
    pub is_enabled: bool,
    pub config_json: String,
    pub secret_ref: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForwardDeliveryRecord {
    pub id: String,
    pub donation_id: String,
    pub integration_id: String,
    pub status: String,
    pub attempts: i32,
    pub last_error: Option<String>,
    pub next_retry_at: Option<String>,
    pub delivered_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
struct FingerprintCard {
    bank_code: String,
    custom_bank_name: Option<String>,
    card_number: String,
    recipient_name: Option<String>,
    is_enabled: bool,
    sort_order: i32,
}

/// Stable SHA-256 fingerprint of the card list (no ids, order-insensitive).
pub fn cards_fingerprint(cards: &[CachedCard]) -> Result<String, String> {
    let mut rows: Vec<FingerprintCard> = cards
        .iter()
        .map(|card| FingerprintCard {
            bank_code: card.bank_code.clone(),
            custom_bank_name: card.custom_bank_name.clone(),
            card_number: card.card_number.clone(),
            recipient_name: card.recipient_name.clone(),
            is_enabled: card.is_enabled,
            sort_order: card.sort_order,
        })
        .collect();
    rows.sort();
    let encoded = serde_json::to_vec(&rows).map_err(|err| err.to_string())?;
    let digest = Sha256::digest(&encoded);
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub fn default_db_path() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| "Переменная LOCALAPPDATA не найдена".to_owned())?;
    Ok(base.join("DiDonate").join("data").join("didonate.db"))
}

fn load_or_create_db_key() -> Result<String, String> {
    match secrets::get_secret(secrets::SECRET_DB_KEY)? {
        Some(existing) if is_valid_key(&existing) => return Ok(existing.to_ascii_lowercase()),
        _ => {}
    }
    let mut bytes = [0u8; 32];
    let mut rng = rand::rngs::OsRng;
    rng.fill_bytes(&mut bytes);
    let key: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    secrets::set_secret(secrets::SECRET_DB_KEY, &key)?;
    Ok(key)
}

fn is_valid_key(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub struct LocalDb {
    conn: Mutex<Connection>,
}

impl LocalDb {
    pub fn open_default() -> Result<Self, String> {
        let path = default_db_path()?;
        let key = load_or_create_db_key()?;
        Self::open(&path, &key)
    }

    pub fn open(path: &Path, key_hex: &str) -> Result<Self, String> {
        if !is_valid_key(key_hex) {
            return Err("Некорректный ключ шифрования локальной БД".to_owned());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        let conn = Connection::open(path).map_err(|err| err.to_string())?;
        conn.execute_batch(&format!("PRAGMA key = \"x'{key_hex}'\";"))
            .map_err(|err| format!("Не удалось применить ключ шифрования: {err}"))?;
        let _: i64 = conn
            .query_row("SELECT COUNT(*) FROM sqlite_master", [], |row| row.get(0))
            .map_err(|err| format!("Не удалось открыть зашифрованную локальную БД: {err}"))?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")
            .map_err(|err| err.to_string())?;

        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(|err| err.to_string())?;
        if version < 1 {
            conn.execute_batch(SCHEMA_V1)
                .map_err(|err| err.to_string())?;
            conn.pragma_update(None, "user_version", 1)
                .map_err(|err| err.to_string())?;
        }

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn get_cache<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, String> {
        let raw: Option<String> = self
            .lock()
            .query_row(
                "SELECT value_json FROM app_cache WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| err.to_string())?;
        match raw {
            Some(value) => serde_json::from_str(&value)
                .map(Some)
                .map_err(|err| err.to_string()),
            None => Ok(None),
        }
    }

    pub fn set_cache<T: Serialize>(&self, key: &str, value: &T) -> Result<(), String> {
        let value_json = serde_json::to_string(value).map_err(|err| err.to_string())?;
        let updated_at = chrono::Utc::now().to_rfc3339();
        self.lock()
            .execute(
                "INSERT INTO app_cache (key, value_json, updated_at) VALUES (?1, ?2, ?3) \
                 ON CONFLICT(key) DO UPDATE SET \
                 value_json = excluded.value_json, updated_at = excluded.updated_at",
                params![key, value_json, updated_at],
            )
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn load_cards(&self) -> Result<Vec<CachedCard>, String> {
        Ok(self
            .get_cache::<Vec<CachedCard>>(CACHE_CARDS)?
            .unwrap_or_default())
    }

    pub fn save_cards(&self, cards: &[CachedCard]) -> Result<(), String> {
        self.set_cache(CACHE_CARDS, &cards.to_vec())
    }

    pub fn load_profile(&self) -> Result<Option<CachedProfile>, String> {
        self.get_cache(CACHE_PROFILE)
    }

    pub fn save_profile(&self, profile: &CachedProfile) -> Result<(), String> {
        self.set_cache(CACHE_PROFILE, profile)
    }

    pub fn clear_auth_cache(&self, clear_cards: bool) -> Result<(), String> {
        let conn = self.lock();
        conn.execute(
            "DELETE FROM app_cache WHERE key IN (?1, ?2, ?3)",
            params![CACHE_PROFILE, CACHE_FINGERPRINT, CACHE_STORAGE_MODE],
        )
        .map_err(|err| err.to_string())?;
        if clear_cards {
            conn.execute("DELETE FROM app_cache WHERE key = ?1", params![CACHE_CARDS])
                .map_err(|err| err.to_string())?;
        }
        Ok(())
    }

    pub fn insert_donation(&self, donation: &StoredDonation) -> Result<(), String> {
        let conn = self.lock();
        insert_donation_row(&conn, donation)
    }

    pub fn mark_transaction_seen(
        &self,
        dedup_key: &str,
        bank_code: &str,
        is_baseline: bool,
    ) -> Result<bool, String> {
        let now = chrono::Utc::now().to_rfc3339();
        let inserted = self
            .lock()
            .execute(
                "INSERT OR IGNORE INTO seen_transactions (
                    dedup_key, bank_code, first_seen_at, is_baseline
                ) VALUES (?1, ?2, ?3, ?4)",
                params![dedup_key, bank_code, now, i64::from(is_baseline)],
            )
            .map_err(|err| err.to_string())?;
        Ok(inserted > 0)
    }

    pub fn record_bank_donation_atomic(&self, donation: &StoredDonation) -> Result<bool, String> {
        let mut conn = self.lock();
        let tx = conn.transaction().map_err(|err| err.to_string())?;
        let inserted = tx
            .execute(
                "INSERT OR IGNORE INTO seen_transactions (
                    dedup_key, bank_code, first_seen_at, is_baseline
                ) VALUES (?1, ?2, ?3, 0)",
                params![donation.dedup_key, donation.bank_code, donation.created_at],
            )
            .map_err(|err| err.to_string())?;
        if inserted == 0 {
            return Ok(false);
        }
        insert_donation_row(&tx, donation)?;
        tx.commit().map_err(|err| err.to_string())?;
        Ok(true)
    }

    pub fn count_seen_transactions(&self, bank_code: &str) -> Result<i64, String> {
        self.lock()
            .query_row(
                "SELECT COUNT(*) FROM seen_transactions WHERE bank_code = ?1",
                params![bank_code],
                |row| row.get(0),
            )
            .map_err(|err| err.to_string())
    }

    pub fn list_donations(&self, limit: usize) -> Result<Vec<StoredDonation>, String> {
        let clamped = limit.clamp(1, 200) as i64;
        let conn = self.lock();
        let mut stmt = conn
            .prepare(
                "SELECT id, dedup_key, bank_code, amount_minor, currency, donor_name, message,
                        raw_comment, is_anonymous, is_test, moderation_status, alert_status,
                        received_at, created_at
                 FROM donations
                 ORDER BY created_at DESC, rowid DESC
                 LIMIT ?1",
            )
            .map_err(|err| err.to_string())?;
        let rows = stmt
            .query_map(params![clamped], row_to_donation)
            .map_err(|err| err.to_string())?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|err| err.to_string())?);
        }
        Ok(items)
    }

    pub fn get_donation(&self, id: &str) -> Result<Option<StoredDonation>, String> {
        self.lock()
            .query_row(
                "SELECT id, dedup_key, bank_code, amount_minor, currency, donor_name, message,
                        raw_comment, is_anonymous, is_test, moderation_status, alert_status,
                        received_at, created_at
                 FROM donations
                 WHERE id = ?1",
                params![id],
                row_to_donation,
            )
            .optional()
            .map_err(|err| err.to_string())
    }

    pub fn update_donation_alert_status(&self, id: &str, status: &str) -> Result<(), String> {
        self.lock()
            .execute(
                "UPDATE donations SET alert_status = ?2 WHERE id = ?1",
                params![id, status],
            )
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn list_pending_moderation_donations(&self) -> Result<Vec<StoredDonation>, String> {
        let conn = self.lock();
        let mut stmt = conn
            .prepare(
                "SELECT id, dedup_key, bank_code, amount_minor, currency, donor_name, message,
                        raw_comment, is_anonymous, is_test, moderation_status, alert_status,
                        received_at, created_at
                 FROM donations
                 WHERE moderation_status = 'pending'
                 ORDER BY created_at ASC, rowid ASC
                 LIMIT 100",
            )
            .map_err(|err| err.to_string())?;
        let rows = stmt
            .query_map([], row_to_donation)
            .map_err(|err| err.to_string())?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|err| err.to_string())?);
        }
        Ok(items)
    }

    pub fn update_donation_moderation(
        &self,
        id: &str,
        moderation_status: &str,
        alert_status: &str,
        new_message: Option<Option<&str>>,
    ) -> Result<(), String> {
        let conn = self.lock();
        match new_message {
            Some(msg) => conn
                .execute(
                    "UPDATE donations
                     SET moderation_status = ?2, alert_status = ?3, message = ?4
                     WHERE id = ?1",
                    params![id, moderation_status, alert_status, msg],
                )
                .map_err(|err| err.to_string())?,
            None => conn
                .execute(
                    "UPDATE donations
                     SET moderation_status = ?2, alert_status = ?3
                     WHERE id = ?1",
                    params![id, moderation_status, alert_status],
                )
                .map_err(|err| err.to_string())?,
        };
        Ok(())
    }

    pub fn list_moderation_rules(&self) -> Result<Vec<ModerationRuleRecord>, String> {
        let conn = self.lock();
        let mut stmt = conn
            .prepare(
                "SELECT id, rule_type, pattern, action, is_enabled
                 FROM moderation_rules
                 ORDER BY rule_type ASC, pattern ASC",
            )
            .map_err(|err| err.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(ModerationRuleRecord {
                    id: row.get(0)?,
                    rule_type: row.get(1)?,
                    pattern: row.get(2)?,
                    action: row.get(3)?,
                    is_enabled: row.get::<_, i64>(4)? != 0,
                })
            })
            .map_err(|err| err.to_string())?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|err| err.to_string())?);
        }
        Ok(items)
    }

    pub fn upsert_moderation_rule(&self, rule: &ModerationRuleRecord) -> Result<(), String> {
        self.lock()
            .execute(
                "INSERT INTO moderation_rules (id, rule_type, pattern, action, is_enabled)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET
                   rule_type = excluded.rule_type,
                   pattern = excluded.pattern,
                   action = excluded.action,
                   is_enabled = excluded.is_enabled",
                params![
                    rule.id,
                    rule.rule_type,
                    rule.pattern,
                    rule.action,
                    i64::from(rule.is_enabled),
                ],
            )
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn delete_moderation_rule(&self, id: &str) -> Result<(), String> {
        self.lock()
            .execute("DELETE FROM moderation_rules WHERE id = ?1", params![id])
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn list_alert_variations(&self) -> Result<Vec<AlertVariationRecord>, String> {
        let conn = self.lock();
        let mut stmt = conn
            .prepare(
                "SELECT id, widget_id, priority, condition_type,
                        condition_value_json, config_json, is_enabled
                 FROM alert_variations
                 ORDER BY priority ASC, id ASC",
            )
            .map_err(|err| err.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(AlertVariationRecord {
                    id: row.get(0)?,
                    widget_id: row.get(1)?,
                    priority: row.get(2)?,
                    condition_type: row.get(3)?,
                    condition_value_json: row.get(4)?,
                    config_json: row.get(5)?,
                    is_enabled: row.get::<_, i64>(6)? != 0,
                })
            })
            .map_err(|err| err.to_string())?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|err| err.to_string())?);
        }
        Ok(items)
    }

    pub fn upsert_alert_variation(&self, var: &AlertVariationRecord) -> Result<(), String> {
        let conn = self.lock();
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO widgets
             (id, widget_type, name, config_json, is_enabled, updated_at)
             VALUES (?1, 'alertbox', 'Default AlertBox', '{}', 1, ?2)",
            params![var.widget_id, now],
        )
        .map_err(|err| err.to_string())?;
        conn.execute(
            "INSERT INTO alert_variations (
                id, widget_id, priority, condition_type,
                condition_value_json, config_json, is_enabled
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
               priority = excluded.priority,
               condition_type = excluded.condition_type,
               condition_value_json = excluded.condition_value_json,
               config_json = excluded.config_json,
               is_enabled = excluded.is_enabled",
            params![
                var.id,
                var.widget_id,
                var.priority,
                var.condition_type,
                var.condition_value_json,
                var.config_json,
                i64::from(var.is_enabled),
            ],
        )
        .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn delete_alert_variation(&self, id: &str) -> Result<(), String> {
        self.lock()
            .execute("DELETE FROM alert_variations WHERE id = ?1", params![id])
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn list_donation_goals(&self) -> Result<Vec<DonationGoalRecord>, String> {
        let conn = self.lock();
        let mut stmt = conn
            .prepare(
                "SELECT id, title, target_minor, current_minor, manual_offset_minor,
                        currency, starts_at, ends_at, style_json, is_active
                 FROM donation_goals
                 ORDER BY is_active DESC, rowid DESC",
            )
            .map_err(|err| err.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(DonationGoalRecord {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    target_minor: row.get(2)?,
                    current_minor: row.get(3)?,
                    manual_offset_minor: row.get(4)?,
                    currency: row.get(5)?,
                    starts_at: row.get(6)?,
                    ends_at: row.get(7)?,
                    style_json: row.get(8)?,
                    is_active: row.get::<_, i64>(9)? != 0,
                })
            })
            .map_err(|err| err.to_string())?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|err| err.to_string())?);
        }
        Ok(items)
    }

    pub fn upsert_donation_goal(&self, goal: &DonationGoalRecord) -> Result<(), String> {
        self.lock()
            .execute(
                "INSERT INTO donation_goals (
                    id, title, target_minor, current_minor, manual_offset_minor,
                    currency, starts_at, ends_at, style_json, is_active
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                   title = excluded.title,
                   target_minor = excluded.target_minor,
                   manual_offset_minor = excluded.manual_offset_minor,
                   currency = excluded.currency,
                   starts_at = excluded.starts_at,
                   ends_at = excluded.ends_at,
                   style_json = excluded.style_json,
                   is_active = excluded.is_active",
                params![
                    goal.id,
                    goal.title,
                    goal.target_minor,
                    goal.current_minor,
                    goal.manual_offset_minor,
                    goal.currency,
                    goal.starts_at,
                    goal.ends_at,
                    goal.style_json,
                    i64::from(goal.is_active),
                ],
            )
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn adjust_donation_goal_offset(&self, id: &str, delta_minor: i64) -> Result<(), String> {
        self.lock()
            .execute(
                "UPDATE donation_goals
                 SET manual_offset_minor = manual_offset_minor + ?2
                 WHERE id = ?1",
                params![id, delta_minor],
            )
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn reset_donation_goal(&self, id: &str) -> Result<(), String> {
        self.lock()
            .execute(
                "UPDATE donation_goals
                 SET current_minor = 0, manual_offset_minor = 0
                 WHERE id = ?1",
                params![id],
            )
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn delete_donation_goal(&self, id: &str) -> Result<(), String> {
        self.lock()
            .execute("DELETE FROM donation_goals WHERE id = ?1", params![id])
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn add_donation_to_active_goals(&self, amount_minor: i64) -> Result<(), String> {
        self.lock()
            .execute(
                "UPDATE donation_goals
                 SET current_minor = current_minor + ?1
                 WHERE is_active = 1",
                params![amount_minor.max(0)],
            )
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn stats_summary(&self) -> Result<StatsSummary, String> {
        let conn = self.lock();
        let last: Option<(Option<String>, i64, String)> = conn
            .query_row(
                "SELECT donor_name, amount_minor, currency
                 FROM donations
                 WHERE moderation_status = 'approved'
                 ORDER BY created_at DESC, rowid DESC
                 LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|err| err.to_string())?;

        let (total_amount_minor, donations_count): (i64, i64) = conn
            .query_row(
                "SELECT COALESCE(SUM(amount_minor), 0), COUNT(*)
                 FROM donations
                 WHERE moderation_status = 'approved'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|err| err.to_string())?;

        let mut stmt = conn
            .prepare(
                "SELECT COALESCE(NULLIF(TRIM(donor_name), ''), 'Аноним') AS name,
                        SUM(amount_minor) AS total,
                        COUNT(*) AS cnt
                 FROM donations
                 WHERE moderation_status = 'approved'
                 GROUP BY name
                 ORDER BY total DESC
                 LIMIT 5",
            )
            .map_err(|err| err.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(TopDonor {
                    donor_name: row.get(0)?,
                    total_minor: row.get(1)?,
                    count: row.get(2)?,
                })
            })
            .map_err(|err| err.to_string())?;
        let mut top_donors = Vec::new();
        for row in rows {
            top_donors.push(row.map_err(|err| err.to_string())?);
        }

        Ok(StatsSummary {
            last_donor: last.as_ref().and_then(|(d, _, _)| d.clone()),
            last_amount_minor: last.as_ref().map(|(_, a, _)| *a),
            last_currency: last.map(|(_, _, c)| c).unwrap_or_else(|| "RUB".to_owned()),
            total_amount_minor,
            donations_count,
            top_donors,
        })
    }

    pub fn list_integrations(&self) -> Result<Vec<IntegrationRecord>, String> {
        let conn = self.lock();
        let mut stmt = conn
            .prepare(
                "SELECT id, provider, is_enabled, config_json, secret_ref, updated_at
                 FROM integrations
                 ORDER BY provider ASC",
            )
            .map_err(|err| err.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(IntegrationRecord {
                    id: row.get(0)?,
                    provider: row.get(1)?,
                    is_enabled: row.get::<_, i64>(2)? != 0,
                    config_json: row.get(3)?,
                    secret_ref: row.get(4)?,
                    updated_at: row.get(5)?,
                })
            })
            .map_err(|err| err.to_string())?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|err| err.to_string())?);
        }
        Ok(items)
    }

    pub fn upsert_integration(&self, rec: &IntegrationRecord) -> Result<(), String> {
        self.lock()
            .execute(
                "INSERT INTO integrations (
                    id, provider, is_enabled, config_json, secret_ref, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET
                   provider = excluded.provider,
                   is_enabled = excluded.is_enabled,
                   config_json = excluded.config_json,
                   secret_ref = excluded.secret_ref,
                   updated_at = excluded.updated_at",
                params![
                    rec.id,
                    rec.provider,
                    i64::from(rec.is_enabled),
                    rec.config_json,
                    rec.secret_ref,
                    rec.updated_at,
                ],
            )
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn enqueue_forward_deliveries(&self, donation_id: &str) -> Result<usize, String> {
        let integrations = self.list_integrations()?;
        let conn = self.lock();
        let mut count = 0usize;
        for intg in integrations.into_iter().filter(|i| i.is_enabled) {
            let deliv_id = Uuid::new_v4().to_string();
            conn.execute(
                "INSERT INTO forward_deliveries (
                    id, donation_id, integration_id, status, attempts,
                    last_error, next_retry_at, delivered_at
                 ) VALUES (?1, ?2, ?3, 'pending', 0, NULL, NULL, NULL)",
                params![deliv_id, donation_id, intg.id],
            )
            .map_err(|err| err.to_string())?;
            count += 1;
        }
        Ok(count)
    }

    pub fn list_due_forward_deliveries(
        &self,
        now_iso: &str,
    ) -> Result<Vec<ForwardDeliveryRecord>, String> {
        let conn = self.lock();
        let mut stmt = conn
            .prepare(
                "SELECT id, donation_id, integration_id, status, attempts,
                        last_error, next_retry_at, delivered_at
                 FROM forward_deliveries
                 WHERE status IN ('pending', 'retry')
                   AND (next_retry_at IS NULL OR next_retry_at <= ?1)
                 ORDER BY rowid ASC
                 LIMIT 25",
            )
            .map_err(|err| err.to_string())?;
        let rows = stmt
            .query_map(params![now_iso], |row| {
                Ok(ForwardDeliveryRecord {
                    id: row.get(0)?,
                    donation_id: row.get(1)?,
                    integration_id: row.get(2)?,
                    status: row.get(3)?,
                    attempts: row.get(4)?,
                    last_error: row.get(5)?,
                    next_retry_at: row.get(6)?,
                    delivered_at: row.get(7)?,
                })
            })
            .map_err(|err| err.to_string())?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|err| err.to_string())?);
        }
        Ok(items)
    }

    pub fn mark_delivery_delivered(&self, id: &str, now_iso: &str) -> Result<(), String> {
        self.lock()
            .execute(
                "UPDATE forward_deliveries
                 SET status = 'delivered', attempts = attempts + 1,
                     last_error = NULL, next_retry_at = NULL, delivered_at = ?2
                 WHERE id = ?1",
                params![id, now_iso],
            )
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn mark_delivery_failed(
        &self,
        id: &str,
        attempts: i32,
        error: &str,
        next_retry_at: Option<&str>,
        final_failed: bool,
    ) -> Result<(), String> {
        let status = if final_failed { "failed" } else { "retry" };
        self.lock()
            .execute(
                "UPDATE forward_deliveries
                 SET status = ?2, attempts = ?3, last_error = ?4, next_retry_at = ?5
                 WHERE id = ?1",
                params![id, status, attempts, error, next_retry_at],
            )
            .map_err(|err| err.to_string())?;
        Ok(())
    }

    pub fn list_recent_deliveries(
        &self,
        limit: usize,
    ) -> Result<Vec<ForwardDeliveryRecord>, String> {
        let clamped = limit.clamp(1, 100) as i64;
        let conn = self.lock();
        let mut stmt = conn
            .prepare(
                "SELECT id, donation_id, integration_id, status, attempts,
                        last_error, next_retry_at, delivered_at
                 FROM forward_deliveries
                 ORDER BY rowid DESC
                 LIMIT ?1",
            )
            .map_err(|err| err.to_string())?;
        let rows = stmt
            .query_map(params![clamped], |row| {
                Ok(ForwardDeliveryRecord {
                    id: row.get(0)?,
                    donation_id: row.get(1)?,
                    integration_id: row.get(2)?,
                    status: row.get(3)?,
                    attempts: row.get(4)?,
                    last_error: row.get(5)?,
                    next_retry_at: row.get(6)?,
                    delivered_at: row.get(7)?,
                })
            })
            .map_err(|err| err.to_string())?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|err| err.to_string())?);
        }
        Ok(items)
    }
}

fn insert_donation_row(conn: &Connection, donation: &StoredDonation) -> Result<(), String> {
    conn.execute(
        "INSERT INTO donations (
            id, dedup_key, bank_code, amount_minor, currency, donor_name, message,
            raw_comment, is_anonymous, is_test, moderation_status, alert_status,
            received_at, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            donation.id,
            donation.dedup_key,
            donation.bank_code,
            donation.amount_minor,
            donation.currency,
            donation.donor_name,
            donation.message,
            donation.raw_comment,
            i64::from(donation.is_anonymous),
            i64::from(donation.is_test),
            donation.moderation_status,
            donation.alert_status,
            donation.received_at,
            donation.created_at,
        ],
    )
    .map_err(|err| err.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_card() -> CachedCard {
        CachedCard {
            id: Uuid::new_v4(),
            bank_code: "tbank".to_owned(),
            custom_bank_name: None,
            card_number: "2202201234567895".to_owned(),
            recipient_name: Some("Test User".to_owned()),
            is_enabled: true,
            sort_order: 0,
        }
    }

    #[test]
    fn encrypted_db_roundtrip_and_wrong_key() {
        let path = std::env::temp_dir().join(format!("didonate-test-{}.db", Uuid::new_v4()));
        let key = "11".repeat(32);
        let card = sample_card();
        {
            let db = LocalDb::open(&path, &key).unwrap();
            db.save_cards(std::slice::from_ref(&card)).unwrap();
            let mut publish: Option<bool> = db.get_cache(CACHE_PUBLISH_ENABLED).unwrap();
            assert_eq!(publish, None);
            db.set_cache(CACHE_PUBLISH_ENABLED, &true).unwrap();
            publish = db.get_cache(CACHE_PUBLISH_ENABLED).unwrap();
            assert_eq!(publish, Some(true));
        }
        {
            let db = LocalDb::open(&path, &key).unwrap();
            assert_eq!(db.load_cards().unwrap(), vec![card]);
        }
        assert!(LocalDb::open(&path, &"22".repeat(32)).is_err());
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }

    #[test]
    fn fingerprint_ignores_order_and_ids() {
        let mut first = sample_card();
        let mut second = sample_card();
        second.id = Uuid::new_v4();
        second.card_number = "4111111111111111".to_owned();
        second.sort_order = 1;
        first.sort_order = 0;
        let fp_a = cards_fingerprint(&[first.clone(), second.clone()]).unwrap();
        let fp_b = cards_fingerprint(&[second, first]).unwrap();
        assert_eq!(fp_a, fp_b);
        let mut changed = sample_card();
        changed.is_enabled = false;
        assert_ne!(fp_a, cards_fingerprint(&[changed]).unwrap());
    }

    #[test]
    fn donations_roundtrip() {
        let path = std::env::temp_dir().join(format!("didonate-donations-{}.db", Uuid::new_v4()));
        let key = "33".repeat(32);
        let db = LocalDb::open(&path, &key).unwrap();

        let first = StoredDonation {
            id: "don-1".to_owned(),
            dedup_key: "dedup-1".to_owned(),
            bank_code: "tbank".to_owned(),
            amount_minor: 50_000,
            currency: "RUB".to_owned(),
            donor_name: Some("Alice".to_owned()),
            message: Some("Hello".to_owned()),
            raw_comment: String::new(),
            is_anonymous: false,
            is_test: true,
            moderation_status: "approved".to_owned(),
            alert_status: "queued".to_owned(),
            received_at: "2026-12-17T10:00:00Z".to_owned(),
            created_at: "2026-12-17T10:00:00Z".to_owned(),
        };
        let second = StoredDonation {
            id: "don-2".to_owned(),
            dedup_key: "dedup-2".to_owned(),
            bank_code: "sber".to_owned(),
            amount_minor: 100_000,
            currency: "RUB".to_owned(),
            donor_name: None,
            message: None,
            raw_comment: String::new(),
            is_anonymous: true,
            is_test: false,
            moderation_status: "approved".to_owned(),
            alert_status: "queued".to_owned(),
            received_at: "2026-12-17T10:05:00Z".to_owned(),
            created_at: "2026-12-17T10:05:00Z".to_owned(),
        };

        db.insert_donation(&first).unwrap();
        db.insert_donation(&second).unwrap();

        let list = db.list_donations(10).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, "don-2");
        assert_eq!(list[1].id, "don-1");

        db.update_donation_alert_status("don-1", "shown").unwrap();
        let fetched = db.get_donation("don-1").unwrap().unwrap();
        assert_eq!(fetched.alert_status, "shown");
        assert!(db.get_donation("missing").unwrap().is_none());

        drop(db);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }

    #[test]
    fn atomic_bank_donation_dedup() {
        let path = std::env::temp_dir().join(format!("didonate-dedup-{}.db", Uuid::new_v4()));
        let key = "44".repeat(32);
        let db = LocalDb::open(&path, &key).unwrap();

        assert!(db
            .mark_transaction_seen("baseline-k", "tbank", true)
            .unwrap());
        assert!(!db
            .mark_transaction_seen("baseline-k", "tbank", true)
            .unwrap());

        let don = StoredDonation {
            id: "bank-don-1".to_owned(),
            dedup_key: "tx-k1".to_owned(),
            bank_code: "tbank".to_owned(),
            amount_minor: 75_000,
            currency: "RUB".to_owned(),
            donor_name: Some("Viewer".to_owned()),
            message: Some("GG".to_owned()),
            raw_comment: "Благотворительный донат [Подарок] от Viewer - GG".to_owned(),
            is_anonymous: false,
            is_test: false,
            moderation_status: "approved".to_owned(),
            alert_status: "queued".to_owned(),
            received_at: "2026-12-17T12:00:00Z".to_owned(),
            created_at: "2026-12-17T12:00:00Z".to_owned(),
        };
        assert!(db.record_bank_donation_atomic(&don).unwrap());

        let mut dup = don.clone();
        dup.id = "bank-don-2".to_owned();
        assert!(!db.record_bank_donation_atomic(&dup).unwrap());
        assert_eq!(db.count_seen_transactions("tbank").unwrap(), 2);
        assert_eq!(db.list_donations(10).unwrap().len(), 1);

        drop(db);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }

    #[test]
    fn integrations_and_deliveries_roundtrip() {
        let path = std::env::temp_dir().join(format!("didonate-fwd-{}.db", Uuid::new_v4()));
        let key = "66".repeat(32);
        let db = LocalDb::open(&path, &key).unwrap();

        let don = StoredDonation {
            id: "d-1".to_owned(),
            dedup_key: "dk-1".to_owned(),
            bank_code: "tbank".to_owned(),
            amount_minor: 50_000,
            currency: "RUB".to_owned(),
            donor_name: Some("Tester".to_owned()),
            message: Some("Msg".to_owned()),
            raw_comment: String::new(),
            is_anonymous: false,
            is_test: false,
            moderation_status: "approved".to_owned(),
            alert_status: "queued".to_owned(),
            received_at: "2026-12-17T12:00:00Z".to_owned(),
            created_at: "2026-12-17T12:00:00Z".to_owned(),
        };
        db.insert_donation(&don).unwrap();

        let intg = IntegrationRecord {
            id: "webhook".to_owned(),
            provider: "webhook".to_owned(),
            is_enabled: true,
            config_json: "{}".to_owned(),
            secret_ref: None,
            updated_at: "2026-12-17T12:00:00Z".to_owned(),
        };
        db.upsert_integration(&intg).unwrap();
        assert_eq!(db.enqueue_forward_deliveries("d-1").unwrap(), 1);

        let due = db
            .list_due_forward_deliveries("2026-12-17T12:01:00Z")
            .unwrap();
        assert_eq!(due.len(), 1);
        db.mark_delivery_delivered(&due[0].id, "2026-12-17T12:01:05Z")
            .unwrap();
        assert!(db
            .list_due_forward_deliveries("2026-12-17T12:02:00Z")
            .unwrap()
            .is_empty());
        assert_eq!(
            db.list_recent_deliveries(10).unwrap()[0].status,
            "delivered"
        );

        drop(db);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("db-wal"));
        let _ = std::fs::remove_file(path.with_extension("db-shm"));
    }
}
