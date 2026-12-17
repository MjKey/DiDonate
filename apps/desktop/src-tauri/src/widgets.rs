use std::path::PathBuf;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use donate_core::escape_html;
use serde::{Deserialize, Serialize};
use tauri::State;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::local_db::{AlertVariationRecord, DonationGoalRecord, LocalDb, StatsSummary};
use crate::AppState;

const ALLOWED_MEDIA_EXTS: &[&str] = &["png", "gif", "webp", "webm", "mp4", "mp3", "wav", "ogg"];
const DEFAULT_WIDGET_ID: &str = "default-alertbox";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertVariationConfig {
    pub name: String,
    pub layout: String,
    pub bg_color: String,
    pub accent_color: String,
    pub text_color: String,
    pub font_family: String,
    pub animation: String,
    pub duration_ms: u64,
    pub volume: u8,
    pub image_file: Option<String>,
    pub sound_file: Option<String>,
    pub custom_html: Option<String>,
}

impl Default for AlertVariationConfig {
    fn default() -> Self {
        Self {
            name: "По умолчанию".to_owned(),
            layout: "above".to_owned(),
            bg_color: "rgba(15, 23, 42, 0.94)".to_owned(),
            accent_color: "#22d3ee".to_owned(),
            text_color: "#ffffff".to_owned(),
            font_family: "Segoe UI, sans-serif".to_owned(),
            animation: "fade".to_owned(),
            duration_ms: 8000,
            volume: 80,
            image_file: None,
            sound_file: None,
            custom_html: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertVariationCondition {
    pub exact_amount_minor: Option<i64>,
    pub min_amount_minor: Option<i64>,
    pub max_amount_minor: Option<i64>,
    pub bank_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertVariationDto {
    pub id: String,
    pub priority: i32,
    pub condition_type: String,
    pub condition: AlertVariationCondition,
    pub config: AlertVariationConfig,
    pub is_enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MediaFileInfo {
    pub file_id: String,
    pub size_bytes: u64,
    pub mime_type: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WidgetsDashboardState {
    pub variations: Vec<AlertVariationDto>,
    pub goals: Vec<DonationGoalRecord>,
    pub stats: StatsSummary,
    pub media: Vec<MediaFileInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveVariationInput {
    pub id: Option<String>,
    pub priority: i32,
    pub condition_type: String,
    pub condition: AlertVariationCondition,
    pub config: AlertVariationConfig,
    pub is_enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveGoalInput {
    pub id: Option<String>,
    pub title: String,
    pub target_minor: i64,
    pub manual_offset_minor: Option<i64>,
    pub currency: Option<String>,
    pub style_json: Option<String>,
    pub is_active: Option<bool>,
}

pub fn select_variation(
    records: &[AlertVariationRecord],
    amount_minor: i64,
    bank_code: &str,
    is_first_of_stream: bool,
) -> AlertVariationConfig {
    let mut matches: Vec<(u8, i32, AlertVariationConfig)> = Vec::new();
    for rec in records.iter().filter(|r| r.is_enabled) {
        let cond: AlertVariationCondition =
            serde_json::from_str(&rec.condition_value_json).unwrap_or_default();
        let cfg: AlertVariationConfig = serde_json::from_str(&rec.config_json).unwrap_or_default();

        let (matched, rank) = match rec.condition_type.as_str() {
            "exact_amount" => (cond.exact_amount_minor == Some(amount_minor), 0),
            "amount_range" => {
                let min_ok = cond.min_amount_minor.is_none_or(|min| amount_minor >= min);
                let max_ok = cond.max_amount_minor.is_none_or(|max| amount_minor <= max);
                (min_ok && max_ok, 1)
            }
            "first_of_stream" => (is_first_of_stream, 2),
            "bank" => (
                cond.bank_code
                    .as_deref()
                    .is_some_and(|code| code.eq_ignore_ascii_case(bank_code)),
                3,
            ),
            "default" => (true, 4),
            _ => (false, 5),
        };
        if matched {
            matches.push((rank, rec.priority, cfg));
        }
    }

    matches.sort_by_key(|(rank, priority, _)| (*rank, *priority));
    matches
        .into_iter()
        .next()
        .map(|(_, _, cfg)| cfg)
        .unwrap_or_default()
}

pub fn render_custom_template(
    template: &str,
    donor: &str,
    amount: &str,
    currency: &str,
    message: &str,
    bank: &str,
) -> String {
    template
        .replace("{{donor}}", &escape_html(donor))
        .replace("{{amount}}", &escape_html(amount))
        .replace("{{currency}}", &escape_html(currency))
        .replace("{{message}}", &escape_html(message))
        .replace("{{bank}}", &escape_html(bank))
}

pub fn validate_media_filename(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 120
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
    {
        return Err("Некорректное имя медиафайла".to_owned());
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    {
        return Err("Имя файла может содержать только латиницу, цифры, '.', '-' и '_'".to_owned());
    }
    let ext = trimmed
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !ALLOWED_MEDIA_EXTS.contains(&ext.as_str()) {
        return Err("Неподдерживаемый формат медиафайла".to_owned());
    }
    Ok(trimmed.to_owned())
}

pub fn media_mime_type(filename: &str) -> &'static str {
    match filename
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("webm") => "video/webm",
        Some("mp4") => "video/mp4",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("ogg") => "audio/ogg",
        _ => "application/octet-stream",
    }
}

pub fn media_dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("DiDonate").join("media");
    std::fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
    Ok(dir)
}

pub fn exports_dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("DiDonate").join("exports");
    std::fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
    Ok(dir)
}

pub fn format_minor(minor: i64, currency: &str) -> String {
    let major = minor / 100;
    let frac = (minor % 100).abs();
    if frac == 0 {
        format!("{major} {currency}")
    } else {
        format!("{major}.{frac:02} {currency}")
    }
}

pub fn export_stream_labels(db: &LocalDb) -> Result<Vec<String>, String> {
    let dir = exports_dir()?;
    let stats = db.stats_summary()?;
    let recent = db.list_donations(5)?;

    let last_donor = stats.last_donor.as_deref().unwrap_or("-");
    let last_amount = stats
        .last_amount_minor
        .map(|a| format_minor(a, &stats.last_currency))
        .unwrap_or_else(|| "0 RUB".to_owned());
    let top_donor = stats
        .top_donors
        .first()
        .map(|t| format!("{} - {}", t.donor_name, format_minor(t.total_minor, "RUB")))
        .unwrap_or_else(|| "-".to_owned());
    let session_total = format_minor(stats.total_amount_minor, "RUB");
    let recent_line = recent
        .iter()
        .map(|d| {
            format!(
                "{} ({})",
                d.donor_name.as_deref().unwrap_or("Аноним"),
                format_minor(d.amount_minor, &d.currency)
            )
        })
        .collect::<Vec<_>>()
        .join("  •  ");

    let files = [
        ("last_donor.txt", last_donor.to_owned()),
        ("last_amount.txt", last_amount),
        ("top_donor_all.txt", top_donor),
        ("session_total.txt", session_total),
        ("recent_donations.txt", recent_line),
    ];

    let mut written = Vec::with_capacity(files.len());
    for (name, content) in files {
        let path = dir.join(name);
        std::fs::write(&path, content).map_err(|err| err.to_string())?;
        written.push(path.to_string_lossy().into_owned());
    }
    Ok(written)
}

pub fn broadcast_goal_and_stats(db: &LocalDb, obs_sender: &broadcast::Sender<String>) {
    if let Ok(goals) = db.list_donation_goals() {
        let payload = serde_json::json!({
            "type": "goal_update",
            "payload": { "goals": goals }
        });
        let _ = obs_sender.send(payload.to_string());
    }
    if let Ok(stats) = db.stats_summary() {
        let recent = db.list_donations(10).unwrap_or_default();
        let payload = serde_json::json!({
            "type": "stats_update",
            "payload": { "stats": stats, "recent": recent }
        });
        let _ = obs_sender.send(payload.to_string());
    }
}

pub fn build_obs_snapshot_json(db: &LocalDb) -> serde_json::Value {
    let goals = db.list_donation_goals().unwrap_or_default();
    let stats = db.stats_summary().unwrap_or(StatsSummary {
        last_donor: None,
        last_amount_minor: None,
        last_currency: "RUB".to_owned(),
        total_amount_minor: 0,
        donations_count: 0,
        top_donors: Vec::new(),
    });
    let recent = db.list_donations(10).unwrap_or_default();
    serde_json::json!({
        "goals": goals,
        "stats": stats,
        "recent": recent,
    })
}

fn list_media_files() -> Result<Vec<MediaFileInfo>, String> {
    let dir = media_dir()?;
    let mut items = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(|err| err.to_string())? {
        let entry = entry.map_err(|err| err.to_string())?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if validate_media_filename(name).is_err() {
            continue;
        }
        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        items.push(MediaFileInfo {
            file_id: name.to_owned(),
            size_bytes,
            mime_type: media_mime_type(name).to_owned(),
        });
    }
    items.sort_by(|a, b| a.file_id.cmp(&b.file_id));
    Ok(items)
}

fn map_variation(rec: AlertVariationRecord) -> AlertVariationDto {
    AlertVariationDto {
        id: rec.id,
        priority: rec.priority,
        condition_type: rec.condition_type,
        condition: serde_json::from_str(&rec.condition_value_json).unwrap_or_default(),
        config: serde_json::from_str(&rec.config_json).unwrap_or_default(),
        is_enabled: rec.is_enabled,
    }
}

#[tauri::command]
pub fn widgets_get_state(state: State<'_, AppState>) -> Result<WidgetsDashboardState, String> {
    let variations = state
        .db
        .list_alert_variations()?
        .into_iter()
        .map(map_variation)
        .collect();
    Ok(WidgetsDashboardState {
        variations,
        goals: state.db.list_donation_goals()?,
        stats: state.db.stats_summary()?,
        media: list_media_files()?,
    })
}

#[tauri::command]
pub fn variation_save(
    state: State<'_, AppState>,
    input: SaveVariationInput,
) -> Result<Vec<AlertVariationDto>, String> {
    let id = input
        .id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let record = AlertVariationRecord {
        id,
        widget_id: DEFAULT_WIDGET_ID.to_owned(),
        priority: input.priority,
        condition_type: input.condition_type,
        condition_value_json: serde_json::to_string(&input.condition).map_err(|e| e.to_string())?,
        config_json: serde_json::to_string(&input.config).map_err(|e| e.to_string())?,
        is_enabled: input.is_enabled,
    };
    state.db.upsert_alert_variation(&record)?;
    Ok(state
        .db
        .list_alert_variations()?
        .into_iter()
        .map(map_variation)
        .collect())
}

#[tauri::command]
pub fn variation_delete(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<AlertVariationDto>, String> {
    state.db.delete_alert_variation(&id)?;
    Ok(state
        .db
        .list_alert_variations()?
        .into_iter()
        .map(map_variation)
        .collect())
}

#[tauri::command]
pub fn media_list() -> Result<Vec<MediaFileInfo>, String> {
    list_media_files()
}

#[tauri::command]
pub fn media_import_base64(
    filename: String,
    data_base64: String,
) -> Result<Vec<MediaFileInfo>, String> {
    let clean_name = validate_media_filename(&filename)?;
    let payload = data_base64
        .split_once(',')
        .map(|(_, b64)| b64)
        .unwrap_or(&data_base64);
    let bytes = BASE64_STANDARD
        .decode(payload.trim())
        .map_err(|err| format!("Ошибка декодирования файла: {err}"))?;
    if bytes.len() > 20 * 1024 * 1024 {
        return Err("Максимальный размер медиафайла - 20 МБ".to_owned());
    }
    let path = media_dir()?.join(&clean_name);
    std::fs::write(&path, bytes).map_err(|err| err.to_string())?;
    list_media_files()
}

#[tauri::command]
pub fn media_delete(file_id: String) -> Result<Vec<MediaFileInfo>, String> {
    let clean_name = validate_media_filename(&file_id)?;
    let path = media_dir()?.join(clean_name);
    if path.exists() {
        std::fs::remove_file(path).map_err(|err| err.to_string())?;
    }
    list_media_files()
}

#[tauri::command]
pub fn goals_list(state: State<'_, AppState>) -> Result<Vec<DonationGoalRecord>, String> {
    state.db.list_donation_goals()
}

#[tauri::command]
pub fn goal_save(
    state: State<'_, AppState>,
    input: SaveGoalInput,
) -> Result<Vec<DonationGoalRecord>, String> {
    let title = input.title.trim().to_owned();
    if title.is_empty() {
        return Err("Укажите название цели сбора".to_owned());
    }
    let id = input
        .id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let existing = state
        .db
        .list_donation_goals()?
        .into_iter()
        .find(|g| g.id == id);
    let goal = DonationGoalRecord {
        id,
        title,
        target_minor: input.target_minor.max(100),
        current_minor: existing.as_ref().map(|g| g.current_minor).unwrap_or(0),
        manual_offset_minor: input
            .manual_offset_minor
            .or_else(|| existing.as_ref().map(|g| g.manual_offset_minor))
            .unwrap_or(0),
        currency: input.currency.unwrap_or_else(|| "RUB".to_owned()),
        starts_at: existing.and_then(|g| g.starts_at),
        ends_at: None,
        style_json: input.style_json.unwrap_or_else(|| "{}".to_owned()),
        is_active: input.is_active.unwrap_or(true),
    };
    state.db.upsert_donation_goal(&goal)?;
    let goals = state.db.list_donation_goals()?;
    broadcast_goal_and_stats(&state.db, &state.obs.sender());
    Ok(goals)
}

#[tauri::command]
pub fn goal_adjust_offset(
    state: State<'_, AppState>,
    id: String,
    delta_minor: i64,
) -> Result<Vec<DonationGoalRecord>, String> {
    state.db.adjust_donation_goal_offset(&id, delta_minor)?;
    let goals = state.db.list_donation_goals()?;
    broadcast_goal_and_stats(&state.db, &state.obs.sender());
    Ok(goals)
}

#[tauri::command]
pub fn goal_reset(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<DonationGoalRecord>, String> {
    state.db.reset_donation_goal(&id)?;
    let goals = state.db.list_donation_goals()?;
    broadcast_goal_and_stats(&state.db, &state.obs.sender());
    Ok(goals)
}

#[tauri::command]
pub fn goal_delete(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<DonationGoalRecord>, String> {
    state.db.delete_donation_goal(&id)?;
    let goals = state.db.list_donation_goals()?;
    broadcast_goal_and_stats(&state.db, &state.obs.sender());
    Ok(goals)
}

#[tauri::command]
pub fn stream_labels_export_now(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    export_stream_labels(&state.db)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn var(
        id: &str,
        priority: i32,
        cond_type: &str,
        cond: AlertVariationCondition,
        name: &str,
    ) -> AlertVariationRecord {
        let cfg = AlertVariationConfig {
            name: name.to_owned(),
            ..Default::default()
        };
        AlertVariationRecord {
            id: id.to_owned(),
            widget_id: DEFAULT_WIDGET_ID.to_owned(),
            priority,
            condition_type: cond_type.to_owned(),
            condition_value_json: serde_json::to_string(&cond).unwrap(),
            config_json: serde_json::to_string(&cfg).unwrap(),
            is_enabled: true,
        }
    }

    #[test]
    fn variation_priority_matching() {
        let list = vec![
            var(
                "def",
                10,
                "default",
                AlertVariationCondition::default(),
                "Default",
            ),
            var(
                "range",
                1,
                "amount_range",
                AlertVariationCondition {
                    min_amount_minor: Some(50_000),
                    max_amount_minor: Some(100_000),
                    ..Default::default()
                },
                "500-1000",
            ),
            var(
                "exact",
                5,
                "exact_amount",
                AlertVariationCondition {
                    exact_amount_minor: Some(66_600),
                    ..Default::default()
                },
                "666 Meme",
            ),
        ];

        assert_eq!(
            select_variation(&list, 66_600, "tbank", false).name,
            "666 Meme"
        );
        assert_eq!(
            select_variation(&list, 70_000, "tbank", false).name,
            "500-1000"
        );
        assert_eq!(
            select_variation(&list, 10_000, "tbank", false).name,
            "Default"
        );
    }

    #[test]
    fn custom_template_escapes_xss() {
        let rendered = render_custom_template(
            "<div>{{donor}}: {{message}} ({{amount}} {{currency}} / {{bank}})</div>",
            "<script>alert(1)</script>",
            "500",
            "RUB",
            "<img src=x onerror=alert(2)>",
            "tbank",
        );
        assert!(!rendered.contains("<script>"));
        assert!(!rendered.contains("<img"));
        assert!(rendered.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }

    #[test]
    fn media_filename_rejects_traversal() {
        assert!(validate_media_filename("../secret.png").is_err());
        assert!(validate_media_filename("sub/file.mp3").is_err());
        assert!(validate_media_filename("script.exe").is_err());
        assert_eq!(
            validate_media_filename("alert_01.gif").unwrap(),
            "alert_01.gif"
        );
    }
}
