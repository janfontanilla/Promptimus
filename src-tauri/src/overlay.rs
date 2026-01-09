use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use serde_json::json;

pub fn create_overlay_window(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    WebviewWindowBuilder::new(
        app,
        "overlay",
        WebviewUrl::App("overlay.html".into())
    )
    .title("Overlay")
    .inner_size(800.0, 600.0)
    .center()
    .decorations(false)
    .always_on_top(true)
    .visible(false)
    .transparent(true)
    .drag_and_drop(false)  // Disable drag-and-drop to avoid COM conflicts
    .build()?;

    println!("Overlay window created");
    Ok(())
}

#[tauri::command]
pub fn show_overlay(app: AppHandle, text: String) -> Result<(), String> {
    let overlay_window = app.get_webview_window("overlay")
        .ok_or("Overlay window not found")?;

    // CRITICAL: Show window FIRST, then emit event
    // This ensures React component has mounted and listener is ready
    println!("🪟 Showing overlay window...");
    overlay_window.show()
        .map_err(|e| format!("Failed to show overlay window: {}", e))?;
    println!("✅ Overlay window shown");

    println!("🎯 Setting focus to overlay...");
    overlay_window.set_focus()
        .map_err(|e| format!("Failed to focus overlay window: {}", e))?;
    println!("✅ Overlay focused");

    // Small delay to ensure React has fully mounted
    std::thread::sleep(std::time::Duration::from_millis(50));

    // NOW emit event with text to the overlay window
    println!("📤 Emitting overlay-text event with text: {:?}", &text[..text.len().min(50)]);
    overlay_window.emit("overlay-text", json!({ "text": text }))
        .map_err(|e| format!("Failed to emit overlay-text event: {}", e))?;
    println!("✅ Event emitted successfully");

    Ok(())
}

#[tauri::command]
pub fn hide_overlay(app: AppHandle) -> Result<(), String> {
    let overlay_window = app.get_webview_window("overlay")
        .ok_or("Overlay window not found")?;

    overlay_window.hide()
        .map_err(|e| format!("Failed to hide overlay window: {}", e))?;

    Ok(())
}
