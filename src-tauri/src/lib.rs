use tauri::{Emitter, Manager};
use std::sync::{Arc, Mutex};
use std::path::PathBuf;

mod hotkey;
mod clipboard;
mod llm;
mod overlay;
mod input_sim;
mod prompts;
mod database;
mod keychain;
mod rate_limiter;
mod validator;
mod floating_icon; // Floating icon window management

#[cfg(target_os = "windows")]
mod accessibility_win; // Windows UI Automation

#[cfg(target_os = "windows")]
mod focus_monitor; // Background focus monitoring

#[cfg(target_os = "macos")]
mod accessibility_mac; // macOS NSAccessibility (TODO)

// Extended app state with security and accessibility features
pub struct AppState {
    pub openai_api_key: Mutex<Option<String>>, // Deprecated - use keychain instead
    pub prompt_manager: Arc<Mutex<prompts::PromptManager>>,
    pub selected_mode: Mutex<String>,
    pub hotkey: Mutex<Option<String>>,
    pub database: database::Database,
    pub rate_limiter: rate_limiter::RateLimiter,
    pub blocklist: validator::BlocklistConfig,
    #[cfg(target_os = "windows")]
    pub accessibility: Arc<Mutex<Option<accessibility_win::AccessibilityMonitor>>>, // Windows accessibility (lazily initialized)
    #[cfg(target_os = "windows")]
    pub focus_monitor: Arc<Mutex<focus_monitor::FocusMonitor>>, // Background focus monitoring
}

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

// NEW: Domain/Mode information for frontend
#[derive(serde::Serialize)]
struct DomainInfo {
    id: String,
    name: String,
    description: String,
}

// NEW: Get available optimization modes/domains
#[tauri::command]
fn get_available_modes(state: tauri::State<'_, AppState>) -> Result<Vec<DomainInfo>, String> {
    let manager = state.prompt_manager.lock().unwrap();
    let config = manager.get_config();

    let mut modes: Vec<DomainInfo> = config.domains.iter()
        .map(|d| DomainInfo {
            id: d.id.clone(),
            name: d.name.clone(),
            description: d.description.clone(),
        })
        .collect();

    // Add "auto" mode at the beginning
    modes.insert(0, DomainInfo {
        id: "auto".to_string(),
        name: "Auto-detect".to_string(),
        description: "Automatically detect the best mode based on content".to_string(),
    });

    Ok(modes)
}

// NEW: Set selected optimization mode
#[tauri::command]
fn set_optimization_mode(
    mode: String,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let mut selected = state.selected_mode.lock().unwrap();
    *selected = mode.clone();
    println!("✅ Optimization mode changed to: {}", mode);
    Ok(())
}

// NEW: Get current optimization mode
#[tauri::command]
fn get_optimization_mode(state: tauri::State<'_, AppState>) -> Result<String, String> {
    let selected = state.selected_mode.lock().unwrap();
    Ok(selected.clone())
}

// NEW: Reload prompts configuration from disk (hot-reload)
#[tauri::command]
fn reload_prompts_config(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let mut manager = state.prompt_manager.lock().unwrap();
    manager.reload()?;
    println!("✅ Prompts configuration reloaded");
    Ok(())
}

// Get the configured hotkey (returns None if not configured yet)
#[tauri::command]
fn get_hotkey(state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    let hotkey = state.hotkey.lock().unwrap();
    Ok(hotkey.clone())
}

// Set the hotkey and register it
#[tauri::command]
fn set_hotkey(
    hotkey_str: String,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    // Unregister previous hotkey if any
    if let Some(old_hotkey) = state.hotkey.lock().unwrap().as_ref() {
        hotkey::unregister_hotkey(&app, old_hotkey)?;
    }

    // Register new hotkey
    hotkey::register_hotkey(&app, &hotkey_str)?;

    // Store in state
    let mut hotkey = state.hotkey.lock().unwrap();
    *hotkey = Some(hotkey_str.clone());

    println!("✅ Hotkey set to: {}", hotkey_str);
    Ok(())
}

// Check if this is the first run (no hotkey configured)
#[tauri::command]
fn is_first_run(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    let hotkey = state.hotkey.lock().unwrap();
    Ok(hotkey.is_none())
}

// Database commands

// Get recent prompt history
#[tauri::command]
fn get_recent_history(
    limit: usize,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<database::PromptHistory>, String> {
    state.database.get_recent(limit)
        .map_err(|e| e.to_string())
}

// Search prompt history with full-text search
#[tauri::command]
fn search_history(
    query: String,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<database::PromptHistory>, String> {
    state.database.search(&query)
        .map_err(|e| e.to_string())
}

// Get history filtered by domain
#[tauri::command]
fn get_history_by_domain(
    domain: String,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<database::PromptHistory>, String> {
    state.database.get_by_domain(&domain)
        .map_err(|e| e.to_string())
}

// Get history filtered by application
#[tauri::command]
fn get_history_by_application(
    application: String,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<database::PromptHistory>, String> {
    state.database.get_by_application(&application)
        .map_err(|e| e.to_string())
}

// Get total count of history entries
#[tauri::command]
fn get_history_count(state: tauri::State<'_, AppState>) -> Result<usize, String> {
    state.database.get_total_count()
        .map_err(|e| e.to_string())
}

// Delete a history entry by ID
#[tauri::command]
fn delete_history_entry(
    id: String,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    state.database.delete_by_id(&id)
        .map_err(|e| e.to_string())
}

// Export all history as JSON
#[tauri::command]
fn export_history(state: tauri::State<'_, AppState>) -> Result<String, String> {
    state.database.export_all()
        .map_err(|e| e.to_string())
}

// Clear all history
#[tauri::command]
fn clear_all_history(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.database.clear_all()
        .map_err(|e| e.to_string())
}

// Keychain commands

// Store API key in OS keychain
#[tauri::command]
fn store_api_key_secure(api_key: String) -> Result<(), String> {
    keychain::store_api_key(&api_key)
        .map_err(|e| e.to_string())
}

// Retrieve API key from OS keychain
#[tauri::command]
fn retrieve_api_key_secure() -> Result<String, String> {
    keychain::retrieve_api_key()
        .map_err(|e| e.to_string())
}

// Check if API key exists in keychain
#[tauri::command]
fn has_api_key_secure() -> bool {
    keychain::has_api_key()
}

// Delete API key from keychain
#[tauri::command]
fn delete_api_key_secure() -> Result<(), String> {
    keychain::delete_api_key()
        .map_err(|e| e.to_string())
}

// Validation commands

// Validate prompt text
#[tauri::command]
fn validate_prompt_text(text: String) -> Result<(), String> {
    validator::validate_prompt(&text)
        .map_err(|e| e.to_string())
}

// Check if text contains sensitive data
#[tauri::command]
fn check_sensitive_data(text: String) -> Option<String> {
    validator::contains_sensitive_data(&text)
}

// Check if app is blocked
#[tauri::command]
fn is_app_blocked(app_name: String, state: tauri::State<'_, AppState>) -> bool {
    state.blocklist.is_app_blocked(&app_name)
}

// Accessibility commands (Windows only for now)

#[cfg(target_os = "windows")]
#[tauri::command]
fn get_focused_field_info(state: tauri::State<'_, AppState>) -> Result<Option<serde_json::Value>, String> {
    let mut monitor_opt = state.accessibility.lock().unwrap();

    // Ensure monitor is initialized
    if monitor_opt.is_none() {
        return Err("Accessibility monitor not initialized".to_string());
    }

    let monitor = monitor_opt.as_mut().unwrap();

    // Get focused field info
    let focused_field = match monitor.update_focused_field() {
        Ok(Some(field)) => field,
        Ok(None) => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };

    // Check blocklist if we found a focused field
    // Get process name from the focused element
    let process_name = monitor.get_focused_process_name()
        .unwrap_or_else(|_| "unknown".to_string());

    println!("🔍 Checking blocklist for process: {}", process_name);

    if state.blocklist.is_app_blocked(&process_name) {
        println!("🚫 App blocked by security policy: {}", process_name);
        return Ok(None);
    }

    let info = serde_json::json!({
        "text": focused_field.text,
        "bounds": {
            "left": focused_field.bounds.left,
            "top": focused_field.bounds.top,
            "right": focused_field.bounds.right,
            "bottom": focused_field.bounds.bottom,
        },
        "element_type": focused_field.element_type,
    });
    Ok(Some(info))
}

#[cfg(target_os = "windows")]
#[tauri::command]
fn replace_focused_field_text(text: String, state: tauri::State<'_, AppState>) -> Result<(), String> {
    let mut monitor_opt = state.accessibility.lock().unwrap();

    // Ensure monitor is initialized
    if monitor_opt.is_none() {
        return Err("Accessibility monitor not initialized".to_string());
    }

    let monitor = monitor_opt.as_mut().unwrap();
    monitor.replace_text_in_focused_field(&text)
        .map_err(|e| e.to_string())
}

// Focus Monitor commands (Windows only)

#[cfg(target_os = "windows")]
#[tauri::command]
fn start_focus_monitor(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let mut monitor = state.focus_monitor.lock().map_err(|e| e.to_string())?;
    monitor.start(app)
}

#[cfg(target_os = "windows")]
#[tauri::command]
fn stop_focus_monitor(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let mut monitor = state.focus_monitor.lock().map_err(|e| e.to_string())?;
    monitor.stop()
}

#[cfg(target_os = "windows")]
#[tauri::command]
fn is_focus_monitor_running(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    let monitor = state.focus_monitor.lock().map_err(|e| e.to_string())?;
    Ok(monitor.is_running())
}

#[cfg(target_os = "windows")]
#[tauri::command]
fn get_focus_monitor_config(state: tauri::State<'_, AppState>) -> Result<focus_monitor::FocusMonitorConfig, String> {
    let monitor = state.focus_monitor.lock().map_err(|e| e.to_string())?;
    Ok(monitor.get_config())
}

#[cfg(target_os = "windows")]
#[tauri::command]
fn set_focus_monitor_config(
    poll_interval_ms: u64,
    debounce_ms: u64,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let monitor = state.focus_monitor.lock().map_err(|e| e.to_string())?;
    monitor.set_config(poll_interval_ms, debounce_ms);
    Ok(())
}

#[cfg(target_os = "windows")]
#[tauri::command]
fn get_focus_monitor_metrics(state: tauri::State<'_, AppState>) -> Result<focus_monitor::FocusMonitorMetrics, String> {
    let monitor = state.focus_monitor.lock().map_err(|e| e.to_string())?;
    Ok(monitor.get_metrics())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Load .env file
    if let Err(e) = dotenvy::dotenv() {
        eprintln!("Warning: Could not load .env file: {}", e);
        eprintln!("Make sure .env file exists with GROQ_API_KEY set");
    }

    // Migrate API key from .env to keychain (one-time migration)
    if let Err(e) = keychain::migrate_from_env() {
        eprintln!("⚠️  Keychain migration warning: {}", e);
    }

    // Try to load API key from keychain first, fallback to .env
    let api_key = keychain::retrieve_api_key()
        .ok()
        .or_else(|| std::env::var("GROQ_API_KEY").ok());

    if api_key.is_some() {
        if keychain::has_api_key() {
            println!("✅ Groq API key loaded from OS keychain (secure)");
        } else {
            println!("⚠️  Groq API key loaded from .env file (consider migrating to keychain)");
        }
    } else {
        eprintln!("⚠️  No Groq API key found");
        eprintln!("Please set your API key in Settings or via .env file");
        eprintln!("Get your free Groq API key at: https://console.groq.com/keys");
    }

    // Load prompts configuration
    let prompts_path = PathBuf::from("prompts.json");
    let prompt_manager = match prompts::PromptManager::new(prompts_path.clone()) {
        Ok(manager) => {
            println!("✅ Prompts configuration loaded from {:?}", prompts_path);
            Arc::new(Mutex::new(manager))
        }
        Err(e) => {
            eprintln!("❌ Failed to load prompts configuration: {}", e);
            eprintln!("   Make sure prompts.json exists in the app directory");
            panic!("Prompts configuration required to run application");
        }
    };

    // Initialize database
    let db_path = PathBuf::from("promptimus.db");
    let database = match database::Database::init(db_path.clone()) {
        Ok(db) => {
            println!("✅ Database initialized at {:?}", db_path);
            db
        }
        Err(e) => {
            eprintln!("❌ Failed to initialize database: {}", e);
            panic!("Database initialization required to run application");
        }
    };

    // Initialize rate limiter (3-second cooldown)
    let rate_limiter = rate_limiter::RateLimiter::new(3);
    println!("✅ Rate limiter initialized (3-second cooldown)");

    // Load blocklist configuration
    let blocklist_path = PathBuf::from("blocklist.json");
    let blocklist = match validator::BlocklistConfig::load(blocklist_path) {
        Ok(config) => {
            println!("✅ Blocklist loaded ({} apps, {} keywords blocked)",
                config.blocked_apps.len(), config.blocked_keywords.len());
            config
        }
        Err(e) => {
            eprintln!("⚠️  Blocklist loading error: {}, using defaults", e);
            validator::BlocklistConfig::default()
        }
    };

    // Placeholder for accessibility monitor - will be initialized after Tauri setup
    #[cfg(target_os = "windows")]
    let accessibility = Arc::new(Mutex::new(None::<accessibility_win::AccessibilityMonitor>));

    // Create focus monitor (background monitoring - disabled by default)
    #[cfg(target_os = "windows")]
    let focus_monitor_instance = Arc::new(Mutex::new(focus_monitor::FocusMonitor::new()));

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(AppState {
            openai_api_key: Mutex::new(api_key),
            prompt_manager,
            selected_mode: Mutex::new("auto".to_string()),
            hotkey: Mutex::new(None), // Will be set by user on first run
            database,
            rate_limiter,
            blocklist,
            #[cfg(target_os = "windows")]
            accessibility,
            #[cfg(target_os = "windows")]
            focus_monitor: focus_monitor_instance,
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            clipboard::capture_clipboard,
            clipboard::restore_clipboard,
            llm::optimize_text,
            overlay::show_overlay,
            overlay::hide_overlay,
            input_sim::simulate_paste,
            get_available_modes,
            set_optimization_mode,
            get_optimization_mode,
            reload_prompts_config,
            get_hotkey,
            set_hotkey,
            is_first_run,
            // Database commands
            get_recent_history,
            search_history,
            get_history_by_domain,
            get_history_by_application,
            get_history_count,
            delete_history_entry,
            export_history,
            clear_all_history,
            // Security commands
            store_api_key_secure,
            retrieve_api_key_secure,
            has_api_key_secure,
            delete_api_key_secure,
            validate_prompt_text,
            check_sensitive_data,
            is_app_blocked,
            // Floating icon commands
            floating_icon::show_floating_icon,
            floating_icon::hide_floating_icon,
            floating_icon::update_floating_icon_position,
            floating_icon::is_floating_icon_visible,
            // Accessibility commands (Windows only)
            #[cfg(target_os = "windows")]
            get_focused_field_info,
            #[cfg(target_os = "windows")]
            replace_focused_field_text,
            // Focus monitor commands (Windows only)
            #[cfg(target_os = "windows")]
            start_focus_monitor,
            #[cfg(target_os = "windows")]
            stop_focus_monitor,
            #[cfg(target_os = "windows")]
            is_focus_monitor_running,
            #[cfg(target_os = "windows")]
            get_focus_monitor_config,
            #[cfg(target_os = "windows")]
            set_focus_monitor_config,
            #[cfg(target_os = "windows")]
            get_focus_monitor_metrics,
        ])
        .setup(|app| {
            let main_window = app.get_webview_window("main").unwrap();
            main_window.emit("app-ready", ()).unwrap();

            // Don't initialize hotkey here - user will configure it on first run
            // Hotkey will be registered when user selects it via set_hotkey command

            // Create overlay window
            if let Err(e) = overlay::create_overlay_window(&app.handle()) {
                eprintln!("Failed to create overlay window: {}", e);
            }

            // Create floating icon window
            if let Err(e) = floating_icon::create_floating_icon_window(&app.handle()) {
                eprintln!("Failed to create floating icon window: {}", e);
            }

            // Initialize Windows UI Automation AFTER all windows are created
            #[cfg(target_os = "windows")]
            {
                use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

                // Initialize COM for this thread (required for Windows UI Automation)
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }

                let state = app.state::<AppState>();
                let mut accessibility = state.accessibility.lock().unwrap();

                match accessibility_win::AccessibilityMonitor::new() {
                    Ok(monitor) => {
                        println!("✅ Windows UI Automation initialized");
                        *accessibility = Some(monitor);
                    }
                    Err(e) => {
                        eprintln!("⚠️  Failed to initialize accessibility monitor: {}", e);
                        eprintln!("   Falling back to clipboard-based workflow");
                    }
                }
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
