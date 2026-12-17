use serde::Serialize;

use crate::alert_engine::AlertQueueAction;
use crate::AppState;

#[derive(Debug, Clone, Serialize)]
pub struct HotkeyBinding {
    pub action: String,
    pub shortcut: String,
    pub description: String,
}

pub fn default_bindings() -> Vec<HotkeyBinding> {
    vec![
        HotkeyBinding {
            action: "skip_alert".to_owned(),
            shortcut: "Ctrl + Alt + S".to_owned(),
            description: "Пропустить текущий алерт".to_owned(),
        },
        HotkeyBinding {
            action: "stop_tts".to_owned(),
            shortcut: "Ctrl + Alt + T".to_owned(),
            description: "Остановить озвучку TTS".to_owned(),
        },
        HotkeyBinding {
            action: "pause_queue".to_owned(),
            shortcut: "Ctrl + Alt + P".to_owned(),
            description: "Пауза / возобновление очереди алертов".to_owned(),
        },
    ]
}

#[tauri::command]
pub fn hotkeys_get_bindings() -> Vec<HotkeyBinding> {
    default_bindings()
}

#[cfg(windows)]
pub fn start_global_hotkeys(state: AppState) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

    std::thread::spawn(move || unsafe {
        const ID_SKIP: i32 = 1;
        const ID_STOP_TTS: i32 = 2;
        const ID_PAUSE: i32 = 3;

        let mods = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
        let _ = RegisterHotKey(std::ptr::null_mut(), ID_SKIP, mods, b'S' as u32);
        let _ = RegisterHotKey(std::ptr::null_mut(), ID_STOP_TTS, mods, b'T' as u32);
        let _ = RegisterHotKey(std::ptr::null_mut(), ID_PAUSE, mods, b'P' as u32);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_HOTKEY {
                match msg.wParam as i32 {
                    ID_SKIP => {
                        let _ = state.alert_queue.action(AlertQueueAction::Skip);
                    }
                    ID_STOP_TTS => {
                        state.tts.stop();
                    }
                    ID_PAUSE => {
                        let _ = state.alert_queue.toggle_pause();
                    }
                    _ => {}
                }
            }
        }
    });
}

#[cfg(not(windows))]
pub fn start_global_hotkeys(_state: AppState) {}
