use std::collections::VecDeque;
use std::sync::Mutex;

use chrono::Utc;
use serde::Serialize;
use tauri::State;

use crate::AppState;

const MAX_AUDIT_ENTRIES: usize = 200;

#[derive(Debug, Clone, Serialize)]
pub struct DisplayAffinityStatus {
    pub applied: bool,
    pub mode: String,
    pub warning: Option<String>,
}

impl Default for DisplayAffinityStatus {
    fn default() -> Self {
        Self {
            applied: false,
            mode: "not_started".to_owned(),
            warning: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct NetworkAuditEntry {
    pub timestamp: String,
    pub host: String,
    pub category: String,
    pub allowed: bool,
}

#[derive(Default)]
pub struct NetworkAuditLog {
    entries: Mutex<VecDeque<NetworkAuditEntry>>,
}

impl NetworkAuditLog {
    pub fn record(&self, host: &str, category: &str, allowed: bool) {
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() >= MAX_AUDIT_ENTRIES {
            guard.pop_front();
        }
        guard.push_back(NetworkAuditEntry {
            timestamp: Utc::now().to_rfc3339(),
            host: host.to_owned(),
            category: category.to_owned(),
            allowed,
        });
    }

    pub fn list(&self) -> Vec<NetworkAuditEntry> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .rev()
            .cloned()
            .collect()
    }
}

#[cfg(windows)]
pub fn apply_exclude_from_capture(window: &tauri::WebviewWindow) -> DisplayAffinityStatus {
    use windows_sys::Win32::Foundation::{GetLastError, HWND};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
    };

    let hwnd = match window.hwnd() {
        Ok(hwnd) => hwnd,
        Err(err) => {
            return DisplayAffinityStatus {
                applied: false,
                mode: "hwnd_error".to_owned(),
                warning: Some(format!("Не удалось получить HWND окна: {err}")),
            };
        }
    };

    let raw_hwnd: HWND = hwnd.0;
    let ok = unsafe { SetWindowDisplayAffinity(raw_hwnd, WDA_EXCLUDEFROMCAPTURE) };
    if ok != 0 {
        DisplayAffinityStatus {
            applied: true,
            mode: "WDA_EXCLUDEFROMCAPTURE".to_owned(),
            warning: None,
        }
    } else {
        let code = unsafe { GetLastError() };
        DisplayAffinityStatus {
            applied: false,
            mode: "wda_failed".to_owned(),
            warning: Some(format!(
                "Не удалось автоматически скрыть окно от захвата экрана (код {code})."
            )),
        }
    }
}

#[cfg(not(windows))]
pub fn apply_exclude_from_capture(_window: &tauri::WebviewWindow) -> DisplayAffinityStatus {
    DisplayAffinityStatus {
        applied: false,
        mode: "unsupported_os".to_owned(),
        warning: Some(
            "Защита окон банков от захвата экрана доступна начиная с Windows 10 (2004) и Windows 11."
                .to_owned(),
        ),
    }
}

pub fn dev_mode_display_affinity() -> DisplayAffinityStatus {
    DisplayAffinityStatus {
        applied: false,
        mode: "dev_mode".to_owned(),
        warning: None,
    }
}

#[tauri::command]
pub fn security_network_log(state: State<'_, AppState>) -> Vec<NetworkAuditEntry> {
    state.network_audit.list()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_audit_log_caps_entries() {
        let log = NetworkAuditLog::default();
        for idx in 0..250 {
            log.record(&format!("host-{idx}.example"), "bank", idx % 2 == 0);
        }
        let entries = log.list();
        assert_eq!(entries.len(), MAX_AUDIT_ENTRIES);
        assert_eq!(entries[0].host, "host-249.example");
        assert_eq!(entries[MAX_AUDIT_ENTRIES - 1].host, "host-50.example");
    }
}
