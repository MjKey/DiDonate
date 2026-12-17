use std::process::Child;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::local_db::LocalDb;
use crate::AppState;

pub const CACHE_TTS_SETTINGS: &str = "tts_settings";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TtsProvider {
    WindowsSapi,
    LocalOnnx,
    ByokHttp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TtsSettings {
    pub enabled: bool,
    pub provider: TtsProvider,
    pub min_amount_minor: i64,
    pub delay_ms: u64,
    pub max_chars: usize,
    pub voice: String,
    pub rate: i32,
    pub volume: u8,
    pub onnx_command: String,
    pub byok_url: String,
}

impl Default for TtsSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            provider: TtsProvider::WindowsSapi,
            min_amount_minor: 10_000,
            delay_ms: 1_200,
            max_chars: 250,
            voice: String::new(),
            rate: 0,
            volume: 85,
            onnx_command: String::new(),
            byok_url: String::new(),
        }
    }
}

pub fn sanitize_tts_text(raw: &str, max_chars: usize) -> String {
    let mut tokens = Vec::new();
    for token in raw.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        if lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("www.")
        {
            tokens.push("ссылка".to_owned());
        } else {
            tokens.push(token.to_owned());
        }
    }
    let joined = tokens.join(" ");

    let mut compressed = String::with_capacity(joined.len());
    let mut last_char: Option<char> = None;
    let mut repeat_count: usize = 0;

    for ch in joined.chars() {
        if ch.is_control() {
            continue;
        }
        if Some(ch) == last_char {
            repeat_count += 1;
            if repeat_count <= 3 {
                compressed.push(ch);
            }
        } else {
            last_char = Some(ch);
            repeat_count = 1;
            compressed.push(ch);
        }
    }

    let limit = max_chars.clamp(20, 1000);
    compressed.trim().chars().take(limit).collect()
}

pub struct TtsRuntime {
    settings: Mutex<TtsSettings>,
    active_child: Arc<Mutex<Option<Child>>>,
}

impl TtsRuntime {
    pub fn new(db: &LocalDb) -> Self {
        let settings = db
            .get_cache::<TtsSettings>(CACHE_TTS_SETTINGS)
            .ok()
            .flatten()
            .unwrap_or_default();
        Self {
            settings: Mutex::new(settings),
            active_child: Arc::new(Mutex::new(None)),
        }
    }

    pub fn settings(&self) -> TtsSettings {
        self.settings.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn save_settings(&self, db: &LocalDb, next: TtsSettings) -> Result<TtsSettings, String> {
        let sanitized = TtsSettings {
            enabled: next.enabled,
            provider: next.provider,
            min_amount_minor: next.min_amount_minor.max(0),
            delay_ms: next.delay_ms.min(10_000),
            max_chars: next.max_chars.clamp(20, 1000),
            voice: next.voice.trim().to_owned(),
            rate: next.rate.clamp(-10, 10),
            volume: next.volume.min(100),
            onnx_command: next.onnx_command.trim().to_owned(),
            byok_url: next.byok_url.trim().to_owned(),
        };
        db.set_cache(CACHE_TTS_SETTINGS, &sanitized)?;
        *self.settings.lock().unwrap_or_else(|e| e.into_inner()) = sanitized.clone();
        Ok(sanitized)
    }

    pub fn speak_if_eligible(
        &self,
        amount_minor: i64,
        donor: Option<&str>,
        message: Option<&str>,
    ) {
        let settings = self.settings();
        if !settings.enabled || amount_minor < settings.min_amount_minor {
            return;
        }
        let Some(raw_msg) = message.map(str::trim).filter(|s| !s.is_empty()) else {
            return;
        };
        let donor_part = donor
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Аноним");
        let combined = format!("{donor_part}: {raw_msg}");
        let text = sanitize_tts_text(&combined, settings.max_chars);
        if text.is_empty() {
            return;
        }
        self.spawn_speech(settings, text);
    }

    pub fn speak_force(&self, raw_text: &str) {
        let settings = self.settings();
        let text = sanitize_tts_text(raw_text, settings.max_chars);
        if text.is_empty() {
            return;
        }
        let mut immediate = settings;
        immediate.delay_ms = 0;
        self.spawn_speech(immediate, text);
    }

    pub fn stop(&self) {
        let mut guard = self.active_child.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn spawn_speech(&self, settings: TtsSettings, text: String) {
        self.stop();
        let child_slot = self.active_child.clone();
        std::thread::spawn(move || {
            if settings.delay_ms > 0 {
                std::thread::sleep(Duration::from_millis(settings.delay_ms));
            }
            if let Some(child) = launch_tts_process(&settings, &text) {
                let mut guard = child_slot.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(mut prev) = guard.take() {
                    let _ = prev.kill();
                    let _ = prev.wait();
                }
                *guard = Some(child);
            }
        });
    }
}

#[cfg(windows)]
fn launch_tts_process(settings: &TtsSettings, text: &str) -> Option<Child> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    if settings.provider == TtsProvider::LocalOnnx && !settings.onnx_command.is_empty() {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", &settings.onnx_command])
            .env("DIDONATE_TTS_TEXT", text)
            .creation_flags(CREATE_NO_WINDOW);
        return cmd.spawn().ok();
    }

    let script = concat!(
        "Add-Type -AssemblyName System.Speech; ",
        "$s = New-Object System.Speech.Synthesis.SpeechSynthesizer; ",
        "$s.Volume = [int]$env:DIDONATE_TTS_VOLUME; ",
        "$s.Rate = [int]$env:DIDONATE_TTS_RATE; ",
        "if ($env:DIDONATE_TTS_VOICE) { ",
        "try { $s.SelectVoice($env:DIDONATE_TTS_VOICE) } catch {} }; ",
        "$s.Speak($env:DIDONATE_TTS_TEXT)"
    );
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-Command",
        script,
    ])
    .env("DIDONATE_TTS_TEXT", text)
    .env("DIDONATE_TTS_VOLUME", settings.volume.to_string())
    .env("DIDONATE_TTS_RATE", settings.rate.to_string())
    .env("DIDONATE_TTS_VOICE", &settings.voice)
    .creation_flags(CREATE_NO_WINDOW);
    cmd.spawn().ok()
}

#[cfg(not(windows))]
fn launch_tts_process(_settings: &TtsSettings, _text: &str) -> Option<Child> {
    None
}

#[tauri::command]
pub fn tts_get_settings(state: State<'_, AppState>) -> TtsSettings {
    state.tts.settings()
}

#[tauri::command]
pub fn tts_save_settings(
    state: State<'_, AppState>,
    settings: TtsSettings,
) -> Result<TtsSettings, String> {
    state.tts.save_settings(&state.db, settings)
}

#[tauri::command]
pub fn tts_stop(state: State<'_, AppState>) {
    state.tts.stop();
}

#[tauri::command]
pub fn tts_test(state: State<'_, AppState>, text: Option<String>) {
    let sample = text
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Проверка локальной озвучки DiDonate.".to_owned());
    state.tts.speak_force(&sample);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tts_antispam_compresses_repeats_and_replaces_urls() {
        let input = "Аааааааааа привет https://example.com/spam и www.test.ru!!!";
        let cleaned = sanitize_tts_text(input, 200);
        assert_eq!(cleaned, "Ааа привет ссылка и ссылка!!!");
    }

    #[test]
    fn tts_respects_max_chars() {
        let input = "Текст ".repeat(30);
        let cleaned = sanitize_tts_text(&input, 40);
        assert_eq!(cleaned.chars().count(), 40);
    }
}
