//! Background Focus Monitoring Module
//!
//! This module implements a background thread that continuously monitors
//! the focused UI element and triggers the floating icon when a text field
//! is detected.
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────┐
//! │                    Focus Monitor Thread                  │
//! │  ┌─────────────────────────────────────────────────────┐│
//! │  │  Loop (every 100ms):                                ││
//! │  │    1. Get focused element via UI Automation          ││
//! │  │    2. Check if it's a text field                    ││
//! │  │    3. Check if different from last focus            ││
//! │  │    4. Debounce rapid changes                        ││
//! │  │    5. Emit event to show/hide floating icon         ││
//! │  └─────────────────────────────────────────────────────┘│
//! └─────────────────────────────────────────────────────────┘
//! ```

use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED, CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::System::Threading::*;
use windows::Win32::Foundation::CloseHandle;

/// Configuration for the focus monitor
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct FocusMonitorConfig {
    /// How often to poll for focus changes (milliseconds)
    pub poll_interval_ms: u64,
    /// Minimum time a field must be focused before showing icon (milliseconds)
    pub debounce_ms: u64,
    /// Whether to monitor focus changes
    pub enabled: bool,
}

impl Default for FocusMonitorConfig {
    fn default() -> Self {
        FocusMonitorConfig {
            poll_interval_ms: 100,      // Poll every 100ms
            debounce_ms: 300,           // Wait 300ms before showing icon
            enabled: false,             // Disabled by default (user must opt-in)
        }
    }
}

/// Represents a rectangle in screen coordinates
#[derive(Clone, Debug, serde::Serialize)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// Cached information about the last focused element
#[derive(Clone, Debug)]
struct FocusedElementInfo {
    /// Unique runtime ID of the element
    runtime_id: Vec<i32>,
    /// When this element became focused
    focused_at: Instant,
    /// Whether icon is currently shown for this element
    icon_shown: bool,
    /// Bounds of the element (for icon positioning)
    bounds: Rect,
    /// Process name of the owning application
    process_name: String,
}

/// Performance metrics for the focus monitor
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct FocusMonitorMetrics {
    /// Total number of poll cycles
    pub poll_count: u64,
    /// Number of text fields detected
    pub text_fields_detected: u64,
    /// Number of times icon was shown
    pub icons_shown: u64,
    /// Average poll time (microseconds)
    pub avg_poll_time_us: f64,
    /// Maximum poll time (microseconds)
    pub max_poll_time_us: u64,
    /// Number of errors encountered
    pub error_count: u64,
    /// Monitor uptime (seconds)
    pub uptime_seconds: u64,
}

/// The focus monitor that runs in a background thread
pub struct FocusMonitor {
    /// Configuration
    config: Arc<Mutex<FocusMonitorConfig>>,
    /// Flag to stop the monitoring thread
    stop_flag: Arc<AtomicBool>,
    /// Thread handle
    thread_handle: Option<thread::JoinHandle<()>>,
    /// Performance metrics
    metrics: Arc<Mutex<FocusMonitorMetrics>>,
    /// Blocked process names
    blocked_processes: Arc<Mutex<Vec<String>>>,
}

impl FocusMonitor {
    /// Create a new focus monitor
    pub fn new() -> Self {
        FocusMonitor {
            config: Arc::new(Mutex::new(FocusMonitorConfig::default())),
            stop_flag: Arc::new(AtomicBool::new(false)),
            thread_handle: None,
            metrics: Arc::new(Mutex::new(FocusMonitorMetrics::default())),
            blocked_processes: Arc::new(Mutex::new(vec![
                "1password.exe".to_string(),
                "lastpass.exe".to_string(),
                "keepass.exe".to_string(),
                "bitwarden.exe".to_string(),
                "dashlane.exe".to_string(),
            ])),
        }
    }

    /// Start the background monitoring thread
    pub fn start(&mut self, app_handle: AppHandle) -> Result<(), String> {
        if self.thread_handle.is_some() {
            return Err("Focus monitor already running".to_string());
        }

        let config = self.config.clone();
        let stop_flag = self.stop_flag.clone();
        let metrics = self.metrics.clone();
        let blocked_processes = self.blocked_processes.clone();

        // Reset stop flag and metrics
        stop_flag.store(false, Ordering::SeqCst);
        {
            let mut m = metrics.lock().unwrap();
            *m = FocusMonitorMetrics::default();
        }

        let handle = thread::spawn(move || {
            // Initialize COM for this thread
            unsafe {
                let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
                if hr.is_err() {
                    eprintln!("❌ Failed to initialize COM in monitor thread: {:?}", hr);
                    return;
                }
            }

            println!("✅ Focus monitor thread started");

            // Create UI Automation instance for this thread
            let automation: IUIAutomation = unsafe {
                match CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) {
                    Ok(a) => a,
                    Err(e) => {
                        eprintln!("❌ Failed to create IUIAutomation in monitor thread: {:?}", e);
                        return;
                    }
                }
            };

            let mut last_focus: Option<FocusedElementInfo> = None;
            let start_time = Instant::now();

            // Main monitoring loop
            while !stop_flag.load(Ordering::SeqCst) {
                let poll_start = Instant::now();

                // Read config
                let (poll_interval, debounce_time, enabled) = {
                    let cfg = config.lock().unwrap();
                    (cfg.poll_interval_ms, cfg.debounce_ms, cfg.enabled)
                };

                if !enabled {
                    thread::sleep(Duration::from_millis(poll_interval));
                    continue;
                }

                // Get blocked processes
                let blocked = blocked_processes.lock().unwrap().clone();

                // Get currently focused element
                match Self::get_focused_text_field(&automation, &blocked) {
                    Ok(Some((runtime_id, bounds, process_name))) => {
                        let now = Instant::now();

                        // Record metrics
                        {
                            let mut m = metrics.lock().unwrap();
                            m.text_fields_detected += 1;
                        }

                        // Check if this is a different element than before
                        let is_same_element = last_focus.as_ref()
                            .map(|f| f.runtime_id == runtime_id)
                            .unwrap_or(false);

                        if is_same_element {
                            // Same element - check if we should show icon
                            if let Some(ref mut focus) = last_focus {
                                if !focus.icon_shown {
                                    let elapsed = now.duration_since(focus.focused_at);
                                    if elapsed.as_millis() >= debounce_time as u128 {
                                        // Debounce period passed - show icon
                                        Self::emit_show_icon(&app_handle, &focus.bounds);
                                        focus.icon_shown = true;

                                        // Record metrics
                                        {
                                            let mut m = metrics.lock().unwrap();
                                            m.icons_shown += 1;
                                        }

                                        println!("🔔 Focus stable ({:?}ms) - showing floating icon for {}",
                                            elapsed.as_millis(), process_name);
                                    }
                                }
                            }
                        } else {
                            // Different element - reset tracking
                            if let Some(ref focus) = last_focus {
                                if focus.icon_shown {
                                    // Hide icon for previous element
                                    Self::emit_hide_icon(&app_handle);
                                    println!("🔕 Focus changed - hiding floating icon");
                                }
                            }

                            // Start tracking new element
                            last_focus = Some(FocusedElementInfo {
                                runtime_id,
                                focused_at: now,
                                icon_shown: false,
                                bounds,
                                process_name: process_name.clone(),
                            });
                            println!("🔍 New text field focused in {}, starting debounce timer", process_name);
                        }
                    }
                    Ok(None) => {
                        // Not a text field - hide icon if shown
                        if let Some(ref focus) = last_focus {
                            if focus.icon_shown {
                                Self::emit_hide_icon(&app_handle);
                                println!("🔕 No text field focused - hiding floating icon");
                            }
                        }
                        last_focus = None;
                    }
                    Err(e) => {
                        // Error getting focus - log but continue
                        {
                            let mut m = metrics.lock().unwrap();
                            m.error_count += 1;
                        }
                        // Only log occasionally to avoid spam
                        if metrics.lock().unwrap().error_count % 100 == 1 {
                            println!("⚠️  Error getting focused element: {}", e);
                        }
                    }
                }

                // Record poll time
                let poll_duration = poll_start.elapsed().as_micros() as u64;
                {
                    let mut m = metrics.lock().unwrap();
                    m.poll_count += 1;

                    // Update average
                    let total = m.avg_poll_time_us * (m.poll_count - 1) as f64 + poll_duration as f64;
                    m.avg_poll_time_us = total / m.poll_count as f64;

                    // Update max
                    if poll_duration > m.max_poll_time_us {
                        m.max_poll_time_us = poll_duration;
                    }

                    // Update uptime
                    m.uptime_seconds = start_time.elapsed().as_secs();
                }

                thread::sleep(Duration::from_millis(poll_interval));
            }

            println!("🛑 Focus monitor thread stopping");

            // Cleanup COM
            unsafe {
                CoUninitialize();
            }
        });

        self.thread_handle = Some(handle);

        // Mark as enabled in config
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.enabled = true;
        }

        Ok(())
    }

    /// Stop the background monitoring thread
    pub fn stop(&mut self) -> Result<(), String> {
        self.stop_flag.store(true, Ordering::SeqCst);

        // Mark as disabled in config
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.enabled = false;
        }

        if let Some(handle) = self.thread_handle.take() {
            handle.join().map_err(|_| "Failed to join monitor thread".to_string())?;
        }

        println!("✅ Focus monitor stopped");
        Ok(())
    }

    /// Check if the monitor is running
    pub fn is_running(&self) -> bool {
        self.thread_handle.is_some() && !self.stop_flag.load(Ordering::SeqCst)
    }

    /// Update configuration
    pub fn set_config(&self, poll_interval_ms: u64, debounce_ms: u64) {
        let mut config = self.config.lock().unwrap();
        config.poll_interval_ms = poll_interval_ms;
        config.debounce_ms = debounce_ms;
        println!("✅ Focus monitor config updated: poll={}ms, debounce={}ms",
            poll_interval_ms, debounce_ms);
    }

    /// Get current configuration
    pub fn get_config(&self) -> FocusMonitorConfig {
        self.config.lock().unwrap().clone()
    }

    /// Get performance metrics
    pub fn get_metrics(&self) -> FocusMonitorMetrics {
        self.metrics.lock().unwrap().clone()
    }

    /// Update blocked processes list
    pub fn set_blocked_processes(&self, processes: Vec<String>) {
        let mut blocked = self.blocked_processes.lock().unwrap();
        *blocked = processes;
        println!("✅ Focus monitor blocklist updated");
    }

    /// Get focused text field runtime ID, bounds, and process name
    fn get_focused_text_field(
        automation: &IUIAutomation,
        blocked_processes: &[String],
    ) -> Result<Option<(Vec<i32>, Rect, String)>, String> {
        unsafe {
            // Get focused element
            let element = automation.GetFocusedElement()
                .map_err(|e| format!("Failed to get focused element: {:?}", e))?;

            // Get control type
            let control_type = element.CurrentControlType()
                .map_err(|e| format!("Failed to get control type: {:?}", e))?;

            // Check if it's a text field (Edit=50004, Document=50030)
            if !matches!(control_type.0, 50004 | 50030) {
                return Ok(None);
            }

            // Get process ID and check blocklist
            let process_id = element.CurrentProcessId()
                .map_err(|e| format!("Failed to get process ID: {:?}", e))?;

            let process_name = Self::get_process_name_from_pid(process_id as u32)?;

            // Check blocklist
            if blocked_processes.iter().any(|p| process_name.contains(p)) {
                return Ok(None);
            }

            // Get bounds
            let rect = element.CurrentBoundingRectangle()
                .map_err(|e| format!("Failed to get bounds: {:?}", e))?;

            // Create a unique identifier using process ID + control type + bounds
            // This is simpler than dealing with SAFEARRAY runtime IDs
            let runtime_id: Vec<i32> = vec![
                process_id,
                control_type.0,
                rect.left,
                rect.top,
                rect.right,
                rect.bottom,
            ];

            let bounds = Rect {
                left: rect.left as f64,
                top: rect.top as f64,
                right: rect.right as f64,
                bottom: rect.bottom as f64,
            };

            Ok(Some((runtime_id, bounds, process_name)))
        }
    }

    /// Get process name from PID
    fn get_process_name_from_pid(pid: u32) -> Result<String, String> {
        unsafe {
            let process_handle = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION,
                false,
                pid,
            ).map_err(|e| format!("Failed to open process: {:?}", e))?;

            let mut exe_path: Vec<u16> = vec![0; 260];
            let mut size = exe_path.len() as u32;

            let result = QueryFullProcessImageNameW(
                process_handle,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(exe_path.as_mut_ptr()),
                &mut size,
            );

            let _ = CloseHandle(process_handle);

            if result.is_err() {
                return Err("Failed to get process name".to_string());
            }

            let exe_path_str = String::from_utf16_lossy(&exe_path[..size as usize]);

            let process_name = std::path::Path::new(&exe_path_str)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("unknown")
                .to_lowercase();

            Ok(process_name)
        }
    }

    /// Emit event to show floating icon
    fn emit_show_icon(app_handle: &AppHandle, bounds: &Rect) {
        // Calculate icon position (right side of element, 8px offset)
        let x = bounds.right + 8.0;
        let y = bounds.top;

        #[derive(Clone, serde::Serialize)]
        struct ShowIconPayload {
            x: f64,
            y: f64,
        }

        if let Err(e) = app_handle.emit("focus-monitor-show-icon", ShowIconPayload { x, y }) {
            eprintln!("⚠️  Failed to emit show-icon event: {:?}", e);
        }
    }

    /// Emit event to hide floating icon
    fn emit_hide_icon(app_handle: &AppHandle) {
        if let Err(e) = app_handle.emit("focus-monitor-hide-icon", ()) {
            eprintln!("⚠️  Failed to emit hide-icon event: {:?}", e);
        }
    }
}

impl Drop for FocusMonitor {
    fn drop(&mut self) {
        // Ensure thread is stopped when monitor is dropped
        let _ = self.stop();
    }
}

// Thread safety markers
unsafe impl Send for FocusMonitor {}
unsafe impl Sync for FocusMonitor {}
