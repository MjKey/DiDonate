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
}
