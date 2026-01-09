use anyhow::{Result, anyhow};
use tauri::{Manager, Emitter};
use serde::{Serialize, Deserialize};

#[cfg(target_os = "windows")]
use crate::accessibility_win::Rect;

/// Position for the floating icon
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

/// Floating icon state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloatingIconState {
    pub visible: bool,
    pub position: Point2D,
}

/// Calculate optimal icon position relative to text field
/// Position: bottom-right of field + 8px offset, avoiding screen edges
pub fn calculate_icon_position(field_bounds: &Rect, _icon_size: f64) -> Point2D {
    const OFFSET: f64 = 8.0;

    // Start with bottom-right position
    let x = field_bounds.right + OFFSET;
    let y = field_bounds.bottom + OFFSET;

    // TODO: Get screen bounds and adjust if icon would go off-screen
    // For now, use simple positioning

    Point2D { x, y }
}

/// Create the floating icon window (initially hidden)
pub fn create_floating_icon_window(app: &tauri::AppHandle) -> Result<()> {
    let _window = tauri::WebviewWindowBuilder::new(
        app,
        "floating-icon",
        tauri::WebviewUrl::App("floating-icon.html".into()),
    )
    .title("Promptimus Icon")
    .inner_size(32.0, 32.0)
    .min_inner_size(32.0, 32.0)
    .max_inner_size(32.0, 32.0)
    .decorations(false)
    .resizable(false)
    .transparent(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .visible(false) // Start hidden
    .drag_and_drop(false)  // Disable drag-and-drop to avoid COM conflicts
    .build()
    .map_err(|e| anyhow!("Failed to create floating icon window: {}", e))?;

    println!("✅ Floating icon window created");
    Ok(())
}

/// Show the floating icon at the specified position
#[tauri::command]
pub fn show_floating_icon(
    app: tauri::AppHandle,
    x: f64,
    y: f64,
) -> Result<(), String> {
    let window = app.get_webview_window("floating-icon")
        .ok_or_else(|| "Floating icon window not found".to_string())?;

    // Set position
    window.set_position(tauri::Position::Physical(tauri::PhysicalPosition {
        x: x as i32,
        y: y as i32,
    })).map_err(|e| e.to_string())?;

    // Show window
    window.show().map_err(|e| e.to_string())?;

    // Emit event with position for animation
    let _ = window.emit("icon-show", FloatingIconState {
        visible: true,
        position: Point2D { x, y },
    });

    Ok(())
}

/// Hide the floating icon
#[tauri::command]
pub fn hide_floating_icon(app: tauri::AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("floating-icon")
        .ok_or_else(|| "Floating icon window not found".to_string())?;

    window.hide().map_err(|e| e.to_string())?;

    let _ = window.emit("icon-hide", ());

    Ok(())
}

/// Update floating icon position (for following text field)
#[tauri::command]
pub fn update_floating_icon_position(
    app: tauri::AppHandle,
    x: f64,
    y: f64,
) -> Result<(), String> {
    let window = app.get_webview_window("floating-icon")
        .ok_or_else(|| "Floating icon window not found".to_string())?;

    window.set_position(tauri::Position::Physical(tauri::PhysicalPosition {
        x: x as i32,
        y: y as i32,
    })).map_err(|e| e.to_string())?;

    Ok(())
}

/// Check if floating icon is visible
#[tauri::command]
pub fn is_floating_icon_visible(app: tauri::AppHandle) -> Result<bool, String> {
    let window = app.get_webview_window("floating-icon")
        .ok_or_else(|| "Floating icon window not found".to_string())?;

    window.is_visible().map_err(|e| e.to_string())
}
