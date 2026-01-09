use clipboard_win::{formats, get_clipboard, set_clipboard};

#[tauri::command]
pub fn capture_clipboard() -> Result<String, String> {
    match get_clipboard::<String, _>(formats::Unicode) {
        Ok(text) => Ok(text),
        Err(e) => {
            if e.raw_code() == 0 {
                Ok(String::new())
            } else {
                Err(format!("Failed to capture clipboard: {}", e))
            }
        }
    }
}

#[tauri::command]
pub fn restore_clipboard(text: String) -> Result<(), String> {
    set_clipboard(formats::Unicode, &text)
        .map_err(|e| format!("Failed to restore clipboard: {}", e))
}

/// Internal helper to set clipboard (not a Tauri command)
/// Used by accessibility module for text replacement workflows
pub fn set_clipboard_internal(text: &str) -> Result<(), String> {
    set_clipboard(formats::Unicode, text)
        .map_err(|e| format!("Failed to set clipboard: {}", e))
}
