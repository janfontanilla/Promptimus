use tauri::{AppHandle, Emitter};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};

// Register a hotkey dynamically
pub fn register_hotkey(app: &AppHandle, shortcut: &str) -> Result<(), String> {
    // Parse the shortcut string
    let hotkey: Shortcut = shortcut.parse()
        .map_err(|e| format!("Invalid hotkey format: {}", e))?;

    // Register the global shortcut with event handler
    app.global_shortcut()
        .on_shortcut(hotkey, move |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                // Get current timestamp in milliseconds
                let timestamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_millis() as u64;

                // Emit the hotkey-pressed event with timestamp
                if let Err(e) = app.emit("hotkey-pressed", json!({ "timestamp": timestamp })) {
                    eprintln!("Failed to emit hotkey-pressed event: {}", e);
                }
            }
        })
        .map_err(|e| format!("Failed to register hotkey: {}", e))?;

    println!("✅ Global hotkey registered: {}", shortcut);
    Ok(())
}

// Unregister a hotkey
pub fn unregister_hotkey(app: &AppHandle, shortcut: &str) -> Result<(), String> {
    let hotkey: Shortcut = shortcut.parse()
        .map_err(|e| format!("Invalid hotkey format: {}", e))?;

    app.global_shortcut()
        .unregister(hotkey)
        .map_err(|e| format!("Failed to unregister hotkey: {}", e))?;

    println!("✅ Global hotkey unregistered: {}", shortcut);
    Ok(())
}
