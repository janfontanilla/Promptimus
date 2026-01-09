# Sprint 6: Background Focus Monitoring - Implementation Checklist

## Goal
Implement background monitoring that continuously tracks the focused element, enabling proactive floating icon display when users focus on text fields - without requiring hotkey activation.

## Overview

**What this sprint adds:**
- Background thread that polls for focused element changes
- Automatic floating icon display when user focuses a text field
- Debouncing to prevent flickering
- Smart detection to avoid showing icon on every field
- Configuration options for users to enable/disable

**Why this is optional:**
- Core workflow (hotkey → icon → optimize) already works
- This is a UX enhancement, not a required feature
- Adds complexity and CPU usage
- May conflict with user expectations in some apps

## Pre-Implementation Checklist

- [ ] Verify Sprints 1-5 are complete and working
- [ ] All tests passing from Sprint 5
- [ ] Understand threading model in Rust/Tauri
- [ ] Read Windows UI Automation event documentation
- [ ] Identify CPU/performance constraints

## Implementation Steps

### Step 1: Create Focus Monitor Thread (90 min)

**File:** Create `src-tauri/src/focus_monitor.rs`

```rust
//! Background Focus Monitoring Module
//!
//! This module implements a background thread that continuously monitors
//! the focused UI element and triggers the floating icon when a text field
//! is detected.
//!
//! ## Architecture
//!
//! ```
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
use tauri::{AppHandle, Manager};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::UI::Accessibility::*;
use windows::core::*;

/// Configuration for the focus monitor
#[derive(Clone)]
pub struct FocusMonitorConfig {
    /// How often to poll for focus changes (milliseconds)
    pub poll_interval_ms: u64,
    /// Minimum time a field must be focused before showing icon (milliseconds)
    pub debounce_ms: u64,
    /// Whether to monitor focus changes
    pub enabled: bool,
    /// Control types to consider as text fields
    pub text_control_types: Vec<i32>,
}

impl Default for FocusMonitorConfig {
    fn default() -> Self {
        FocusMonitorConfig {
            poll_interval_ms: 100,      // Poll every 100ms
            debounce_ms: 300,           // Wait 300ms before showing icon
            enabled: true,
            text_control_types: vec![
                50004,  // UIA_EditControlTypeId (text inputs)
                50030,  // UIA_DocumentControlTypeId (rich text)
            ],
        }
    }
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
    bounds: Option<Rect>,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// The focus monitor that runs in a background thread
pub struct FocusMonitor {
    /// Handle to the Tauri app for emitting events
    app_handle: AppHandle,
    /// Configuration
    config: Arc<Mutex<FocusMonitorConfig>>,
    /// Flag to stop the monitoring thread
    stop_flag: Arc<AtomicBool>,
    /// Thread handle
    thread_handle: Option<thread::JoinHandle<()>>,
}

impl FocusMonitor {
    /// Create a new focus monitor
    pub fn new(app_handle: AppHandle) -> Self {
        FocusMonitor {
            app_handle,
            config: Arc::new(Mutex::new(FocusMonitorConfig::default())),
            stop_flag: Arc::new(AtomicBool::new(false)),
            thread_handle: None,
        }
    }

    /// Start the background monitoring thread
    pub fn start(&mut self) -> Result<(), String> {
        if self.thread_handle.is_some() {
            return Err("Focus monitor already running".to_string());
        }

        let app_handle = self.app_handle.clone();
        let config = self.config.clone();
        let stop_flag = self.stop_flag.clone();

        // Reset stop flag
        stop_flag.store(false, Ordering::SeqCst);

        let handle = thread::spawn(move || {
            // Initialize COM for this thread
            unsafe {
                if let Err(e) = CoInitializeEx(None, COINIT_MULTITHREADED) {
                    eprintln!("❌ Failed to initialize COM in monitor thread: {:?}", e);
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

            // Main monitoring loop
            while !stop_flag.load(Ordering::SeqCst) {
                let config_guard = config.lock().unwrap();
                let poll_interval = config_guard.poll_interval_ms;
                let debounce_time = config_guard.debounce_ms;
                let enabled = config_guard.enabled;
                let text_types = config_guard.text_control_types.clone();
                drop(config_guard);

                if !enabled {
                    thread::sleep(Duration::from_millis(poll_interval));
                    continue;
                }

                // Get currently focused element
                match Self::get_focused_text_field(&automation, &text_types) {
                    Ok(Some((runtime_id, bounds))) => {
                        let now = Instant::now();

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
                                        Self::emit_show_icon(&app_handle, &bounds);
                                        focus.icon_shown = true;
                                        println!("🔔 Focus stable - showing floating icon");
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
                                bounds: Some(bounds),
                            });
                            println!("🔍 New text field focused, starting debounce timer");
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
                        println!("⚠️  Error getting focused element: {}", e);
                    }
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
        Ok(())
    }

    /// Stop the background monitoring thread
    pub fn stop(&mut self) -> Result<(), String> {
        self.stop_flag.store(true, Ordering::SeqCst);

        if let Some(handle) = self.thread_handle.take() {
            handle.join().map_err(|_| "Failed to join monitor thread".to_string())?;
        }

        println!("✅ Focus monitor stopped");
        Ok(())
    }

    /// Update configuration
    pub fn set_config(&self, new_config: FocusMonitorConfig) {
        let mut config = self.config.lock().unwrap();
        *config = new_config;
        println!("✅ Focus monitor config updated");
    }

    /// Enable or disable monitoring
    pub fn set_enabled(&self, enabled: bool) {
        let mut config = self.config.lock().unwrap();
        config.enabled = enabled;
        println!("ℹ️  Focus monitor enabled: {}", enabled);
    }

    /// Get focused text field runtime ID and bounds
    fn get_focused_text_field(
        automation: &IUIAutomation,
        text_types: &[i32],
    ) -> Result<Option<(Vec<i32>, Rect)>, String> {
        unsafe {
            // Get focused element
            let element = automation.GetFocusedElement()
                .map_err(|e| format!("Failed to get focused element: {:?}", e))?;

            // Get control type
            let control_type = element.CurrentControlType()
                .map_err(|e| format!("Failed to get control type: {:?}", e))?;

            // Check if it's a text field
            if !text_types.contains(&control_type) {
                return Ok(None);
            }

            // Get runtime ID (unique identifier)
            let runtime_id_arr = element.GetRuntimeId()
                .map_err(|e| format!("Failed to get runtime ID: {:?}", e))?;

            let runtime_id: Vec<i32> = runtime_id_arr.as_slice().to_vec();

            // Get bounds
            let rect = element.CurrentBoundingRectangle()
                .map_err(|e| format!("Failed to get bounds: {:?}", e))?;

            let bounds = Rect {
                left: rect.left as f64,
                top: rect.top as f64,
                right: rect.right as f64,
                bottom: rect.bottom as f64,
            };

            Ok(Some((runtime_id, bounds)))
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
```

**Verification:**
- [ ] File created at `src-tauri/src/focus_monitor.rs`
- [ ] `FocusMonitorConfig` struct defined with defaults
- [ ] `FocusMonitor` struct with thread management
- [ ] `start()` method spawns background thread
- [ ] `stop()` method cleanly stops thread
- [ ] COM initialization per-thread
- [ ] Debouncing prevents rapid icon flickering
- [ ] Runtime ID used to detect element changes
- [ ] Events emitted for icon show/hide

### Step 2: Add Tauri Commands for Monitor Control (30 min)

**File:** `src-tauri/src/lib.rs`

**Add module declaration at top:**
```rust
mod focus_monitor;
use focus_monitor::{FocusMonitor, FocusMonitorConfig};
```

**Add commands:**
```rust
#[tauri::command]
fn start_focus_monitor(
    monitor: tauri::State<'_, Arc<Mutex<FocusMonitor>>>,
) -> Result<(), String> {
    let mut monitor = monitor.lock().map_err(|e| e.to_string())?;
    monitor.start()
}

#[tauri::command]
fn stop_focus_monitor(
    monitor: tauri::State<'_, Arc<Mutex<FocusMonitor>>>,
) -> Result<(), String> {
    let mut monitor = monitor.lock().map_err(|e| e.to_string())?;
    monitor.stop()
}

#[tauri::command]
fn set_focus_monitor_enabled(
    monitor: tauri::State<'_, Arc<Mutex<FocusMonitor>>>,
    enabled: bool,
) -> Result<(), String> {
    let monitor = monitor.lock().map_err(|e| e.to_string())?;
    monitor.set_enabled(enabled);
    Ok(())
}

#[tauri::command]
fn configure_focus_monitor(
    monitor: tauri::State<'_, Arc<Mutex<FocusMonitor>>>,
    poll_interval_ms: u64,
    debounce_ms: u64,
) -> Result<(), String> {
    let monitor = monitor.lock().map_err(|e| e.to_string())?;
    monitor.set_config(FocusMonitorConfig {
        poll_interval_ms,
        debounce_ms,
        enabled: true,
        text_control_types: vec![50004, 50030],
    });
    Ok(())
}
```

**Add to setup function (in `lib.rs` setup block):**
```rust
// Create focus monitor
let focus_monitor = Arc::new(Mutex::new(FocusMonitor::new(app.handle().clone())));
app.manage(focus_monitor.clone());

// Optionally start monitor on launch (can be toggled in settings)
// Uncomment to enable by default:
// {
//     let mut monitor = focus_monitor.lock().unwrap();
//     monitor.start().ok();
// }
```

**Add to invoke_handler:**
```rust
.invoke_handler(tauri::generate_handler![
    // ... existing commands ...
    start_focus_monitor,
    stop_focus_monitor,
    set_focus_monitor_enabled,
    configure_focus_monitor,
])
```

**Verification:**
- [ ] Module declared in `lib.rs`
- [ ] All 4 commands added
- [ ] State management setup in `setup` function
- [ ] Commands registered in `invoke_handler`
- [ ] Focus monitor created with app handle

### Step 3: Add Frontend Event Listeners (45 min)

**File:** `src/App.tsx`

**Add event listeners for focus monitor events:**
```typescript
import { listen } from "@tauri-apps/api/event";

// In useEffect hook, add these listeners:
useEffect(() => {
  // ... existing listeners ...

  // Focus monitor events (optional background monitoring)
  const unlistenShowIcon = listen<{ x: number; y: number }>(
    "focus-monitor-show-icon",
    async (event) => {
      console.log("🔔 Focus monitor: show icon at", event.payload);
      try {
        await invoke("show_floating_icon", {
          x: event.payload.x,
          y: event.payload.y,
        });
      } catch (err) {
        console.error("Failed to show floating icon:", err);
      }
    }
  );

  const unlistenHideIcon = listen("focus-monitor-hide-icon", async () => {
    console.log("🔕 Focus monitor: hide icon");
    try {
      await invoke("hide_floating_icon");
    } catch (err) {
      console.error("Failed to hide floating icon:", err);
    }
  });

  return () => {
    // ... existing cleanup ...
    unlistenShowIcon.then((f) => f());
    unlistenHideIcon.then((f) => f());
  };
}, []);
```

**Verification:**
- [ ] Event listener for `focus-monitor-show-icon`
- [ ] Event listener for `focus-monitor-hide-icon`
- [ ] Both listeners call appropriate Tauri commands
- [ ] Cleanup functions in useEffect return
- [ ] Console logging for debugging

### Step 4: Add Settings UI for Focus Monitor (60 min)

**File:** `src/components/Settings.tsx`

**Add settings section for focus monitor:**
```typescript
import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/tauri";

interface FocusMonitorSettings {
  enabled: boolean;
  pollIntervalMs: number;
  debounceMs: number;
}

// Add to Settings component:
const [focusMonitorSettings, setFocusMonitorSettings] = useState<FocusMonitorSettings>({
  enabled: false,
  pollIntervalMs: 100,
  debounceMs: 300,
});

const [monitorRunning, setMonitorRunning] = useState(false);

// Load settings on mount
useEffect(() => {
  // Load from localStorage or database
  const saved = localStorage.getItem("focusMonitorSettings");
  if (saved) {
    setFocusMonitorSettings(JSON.parse(saved));
  }
}, []);

// Handler to toggle monitor
const handleToggleFocusMonitor = async () => {
  try {
    if (!monitorRunning) {
      await invoke("start_focus_monitor");
      setMonitorRunning(true);
      console.log("✅ Focus monitor started");
    } else {
      await invoke("stop_focus_monitor");
      setMonitorRunning(false);
      console.log("✅ Focus monitor stopped");
    }
  } catch (err) {
    console.error("Error toggling focus monitor:", err);
  }
};

// Handler to update settings
const handleUpdateFocusMonitorSettings = async (settings: FocusMonitorSettings) => {
  try {
    await invoke("configure_focus_monitor", {
      pollIntervalMs: settings.pollIntervalMs,
      debounceMs: settings.debounceMs,
    });
    await invoke("set_focus_monitor_enabled", { enabled: settings.enabled });

    // Save to localStorage
    localStorage.setItem("focusMonitorSettings", JSON.stringify(settings));
    setFocusMonitorSettings(settings);

    console.log("✅ Focus monitor settings updated");
  } catch (err) {
    console.error("Error updating settings:", err);
  }
};

// Add to render:
<div className="settings-section">
  <h3>Background Focus Monitoring</h3>
  <p className="settings-description">
    When enabled, Promptimus will automatically detect text fields and show
    the floating icon without requiring a hotkey press.
  </p>

  <div className="setting-row">
    <label className="setting-label">Enable Background Monitoring</label>
    <div className="setting-control">
      <input
        type="checkbox"
        checked={focusMonitorSettings.enabled}
        onChange={(e) => {
          const newSettings = {
            ...focusMonitorSettings,
            enabled: e.target.checked,
          };
          handleUpdateFocusMonitorSettings(newSettings);
        }}
      />
      <span className="setting-status">
        {monitorRunning ? "Running" : "Stopped"}
      </span>
    </div>
  </div>

  <div className="setting-row">
    <label className="setting-label">Poll Interval (ms)</label>
    <div className="setting-control">
      <input
        type="range"
        min="50"
        max="500"
        step="50"
        value={focusMonitorSettings.pollIntervalMs}
        onChange={(e) => {
          const newSettings = {
            ...focusMonitorSettings,
            pollIntervalMs: parseInt(e.target.value),
          };
          setFocusMonitorSettings(newSettings);
        }}
        onMouseUp={() => handleUpdateFocusMonitorSettings(focusMonitorSettings)}
      />
      <span className="setting-value">{focusMonitorSettings.pollIntervalMs}ms</span>
    </div>
    <span className="setting-hint">Lower = more responsive, higher = less CPU</span>
  </div>

  <div className="setting-row">
    <label className="setting-label">Debounce Time (ms)</label>
    <div className="setting-control">
      <input
        type="range"
        min="100"
        max="1000"
        step="100"
        value={focusMonitorSettings.debounceMs}
        onChange={(e) => {
          const newSettings = {
            ...focusMonitorSettings,
            debounceMs: parseInt(e.target.value),
          };
          setFocusMonitorSettings(newSettings);
        }}
        onMouseUp={() => handleUpdateFocusMonitorSettings(focusMonitorSettings)}
      />
      <span className="setting-value">{focusMonitorSettings.debounceMs}ms</span>
    </div>
    <span className="setting-hint">
      Time to wait before showing icon (prevents flickering)
    </span>
  </div>

  <div className="setting-row">
    <button
      className={monitorRunning ? "button-danger" : "button-primary"}
      onClick={handleToggleFocusMonitor}
    >
      {monitorRunning ? "Stop Monitor" : "Start Monitor"}
    </button>
  </div>

  <div className="setting-warning">
    ⚠️ Background monitoring uses ~1-2% CPU. Disable if you notice performance issues.
  </div>
</div>
```

**Add CSS:**
```css
.settings-section {
  margin-bottom: 24px;
  padding: 16px;
  background: #f9fafb;
  border-radius: 8px;
}

.settings-description {
  color: #6b7280;
  font-size: 14px;
  margin-bottom: 16px;
}

.setting-row {
  display: flex;
  flex-direction: column;
  margin-bottom: 16px;
}

.setting-label {
  font-weight: 500;
  margin-bottom: 8px;
}

.setting-control {
  display: flex;
  align-items: center;
  gap: 12px;
}

.setting-value {
  min-width: 60px;
  text-align: right;
  font-family: monospace;
}

.setting-hint {
  font-size: 12px;
  color: #9ca3af;
  margin-top: 4px;
}

.setting-status {
  font-size: 12px;
  padding: 2px 8px;
  border-radius: 4px;
  background: #e5e7eb;
}

.setting-status.running {
  background: #d1fae5;
  color: #059669;
}

.setting-warning {
  background: #fef3c7;
  border: 1px solid #f59e0b;
  border-radius: 4px;
  padding: 8px 12px;
  font-size: 13px;
  color: #92400e;
}

.button-danger {
  background: #ef4444;
  color: white;
}

.button-danger:hover {
  background: #dc2626;
}
```

**Verification:**
- [ ] Settings state management
- [ ] Toggle handler for start/stop
- [ ] Settings update handler
- [ ] localStorage persistence
- [ ] UI with toggle, sliders, and button
- [ ] Warning about CPU usage
- [ ] Status indicator (Running/Stopped)

### Step 5: Add Blocklist Integration to Focus Monitor (30 min)

**File:** `src-tauri/src/focus_monitor.rs`

**Update `get_focused_text_field` to check blocklist:**
```rust
/// Get focused text field, checking against blocklist
fn get_focused_text_field_with_blocklist(
    automation: &IUIAutomation,
    text_types: &[i32],
    blocklist: &crate::validator::BlocklistConfig,
) -> Result<Option<(Vec<i32>, Rect)>, String> {
    unsafe {
        // Get focused element
        let element = automation.GetFocusedElement()
            .map_err(|e| format!("Failed to get focused element: {:?}", e))?;

        // Get control type
        let control_type = element.CurrentControlType()
            .map_err(|e| format!("Failed to get control type: {:?}", e))?;

        // Check if it's a text field
        if !text_types.contains(&control_type) {
            return Ok(None);
        }

        // Get process ID and check blocklist
        let process_id = element.CurrentProcessId()
            .map_err(|e| format!("Failed to get process ID: {:?}", e))?;

        let process_name = Self::get_process_name_from_pid(process_id)?;

        if blocklist.is_app_blocked(&process_name) {
            println!("🚫 Focus monitor: skipping blocked app: {}", process_name);
            return Ok(None);
        }

        // Get runtime ID
        let runtime_id_arr = element.GetRuntimeId()
            .map_err(|e| format!("Failed to get runtime ID: {:?}", e))?;

        let runtime_id: Vec<i32> = runtime_id_arr.as_slice().to_vec();

        // Get bounds
        let rect = element.CurrentBoundingRectangle()
            .map_err(|e| format!("Failed to get bounds: {:?}", e))?;

        let bounds = Rect {
            left: rect.left as f64,
            top: rect.top as f64,
            right: rect.right as f64,
            bottom: rect.bottom as f64,
        };

        Ok(Some((runtime_id, bounds)))
    }
}

/// Get process name from PID
fn get_process_name_from_pid(pid: i32) -> Result<String, String> {
    use windows::Win32::System::Threading::*;
    use windows::Win32::Foundation::*;

    unsafe {
        let process_handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            pid as u32,
        ).map_err(|e| format!("Failed to open process: {:?}", e))?;

        let mut exe_path: Vec<u16> = vec![0; 260];
        let mut size = exe_path.len() as u32;

        let success = QueryFullProcessImageNameW(
            process_handle,
            PROCESS_NAME_WIN32,
            &mut exe_path,
            &mut size,
        );

        CloseHandle(process_handle).ok();

        if !success.as_bool() {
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
```

**Update FocusMonitor to accept blocklist:**

This requires modifying the struct and start() method to accept a reference to the blocklist. This is more complex because the blocklist is managed by Tauri state.

**Alternative: Pass blocklist via closure or channel**

```rust
// In FocusMonitor struct, add:
pub struct FocusMonitor {
    // ... existing fields ...
    /// Blocked process names (loaded from config)
    blocked_processes: Arc<Mutex<Vec<String>>>,
}

// Add method to update blocklist:
pub fn update_blocked_processes(&self, processes: Vec<String>) {
    let mut blocked = self.blocked_processes.lock().unwrap();
    *blocked = processes;
    println!("✅ Focus monitor blocklist updated: {:?}", *blocked);
}
```

**Verification:**
- [ ] Process name extraction working
- [ ] Blocklist check integrated
- [ ] Blocked apps don't trigger icon
- [ ] Console logs show blocked apps
- [ ] No crashes on blocklist check

### Step 6: Add Performance Monitoring (30 min)

**File:** `src-tauri/src/focus_monitor.rs`

**Add performance metrics:**
```rust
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
    /// Start time
    #[serde(skip)]
    start_time: Option<Instant>,
    /// Total poll time for averaging
    #[serde(skip)]
    total_poll_time_us: u64,
}

impl FocusMonitorMetrics {
    pub fn new() -> Self {
        FocusMonitorMetrics {
            start_time: Some(Instant::now()),
            ..Default::default()
        }
    }

    pub fn record_poll(&mut self, duration_us: u64) {
        self.poll_count += 1;
        self.total_poll_time_us += duration_us;
        self.avg_poll_time_us = self.total_poll_time_us as f64 / self.poll_count as f64;

        if duration_us > self.max_poll_time_us {
            self.max_poll_time_us = duration_us;
        }

        if let Some(start) = self.start_time {
            self.uptime_seconds = start.elapsed().as_secs();
        }
    }

    pub fn record_text_field(&mut self) {
        self.text_fields_detected += 1;
    }

    pub fn record_icon_shown(&mut self) {
        self.icons_shown += 1;
    }

    pub fn record_error(&mut self) {
        self.error_count += 1;
    }
}
```

**Add metrics to FocusMonitor:**
```rust
pub struct FocusMonitor {
    // ... existing fields ...
    metrics: Arc<Mutex<FocusMonitorMetrics>>,
}

// In monitoring loop, wrap poll in timing:
let poll_start = Instant::now();
// ... do the poll ...
let poll_duration = poll_start.elapsed().as_micros() as u64;

{
    let mut metrics = metrics.lock().unwrap();
    metrics.record_poll(poll_duration);
}
```

**Add command to get metrics:**
```rust
#[tauri::command]
fn get_focus_monitor_metrics(
    monitor: tauri::State<'_, Arc<Mutex<FocusMonitor>>>,
) -> Result<FocusMonitorMetrics, String> {
    let monitor = monitor.lock().map_err(|e| e.to_string())?;
    Ok(monitor.get_metrics())
}
```

**Verification:**
- [ ] Metrics struct defined
- [ ] Poll timing recorded
- [ ] Text field detection counted
- [ ] Icon show counted
- [ ] Errors counted
- [ ] Uptime tracked
- [ ] Command to retrieve metrics

## Build Verification Checklist

### Backend Build Check
- [ ] Run `cargo check` from `src-tauri/` directory
- [ ] No compilation errors
- [ ] Focus monitor module compiles
- [ ] Thread safety markers present
- [ ] All commands registered

### Frontend Build Check
- [ ] Run `npm run build` from project root
- [ ] No TypeScript compilation errors
- [ ] Settings component compiles
- [ ] Event listeners added

### Expected Warnings (OK to ignore):
- Unused variable warnings in new code
- Dead code warnings for metrics (if not used yet)

### Common Compilation Errors & Fixes:

**Error: "cannot find `GetRuntimeId` method"**
- Fix: Ensure using correct Windows API version
- Fix: Check that `IUIAutomationElement` is the right type

**Error: "closure may outlive the current function"**
- Fix: Use `move` keyword in thread::spawn
- Fix: Clone Arc references before moving into closure

**Error: "borrowed value does not live long enough"**
- Fix: Clone values instead of borrowing across threads

## Testing Checklist

### Test 1: Basic Focus Detection
- [ ] Start focus monitor via Settings
- [ ] Open Notepad
- [ ] Click in text area
- [ ] Wait 300ms (debounce)
- [ ] Verify floating icon appears

**Expected Console Output:**
```
✅ Focus monitor thread started
🔍 New text field focused, starting debounce timer
🔔 Focus stable - showing floating icon
```

### Test 2: Focus Change Detection
- [ ] With icon shown in Notepad
- [ ] Click on desktop (away from Notepad)
- [ ] Verify icon disappears

**Expected Console Output:**
```
🔕 No text field focused - hiding floating icon
```

### Test 3: Rapid Focus Changes (Debounce)
- [ ] Click Notepad text area
- [ ] Immediately click Chrome address bar
- [ ] Immediately click back to Notepad
- [ ] Verify NO icon flickering (debounce working)

**Expected Behavior:**
- Icon should NOT appear until focus is stable for 300ms

### Test 4: Blocked App Detection
- [ ] Open 1Password (or other blocked app)
- [ ] Focus on a text field
- [ ] Verify icon does NOT appear

**Expected Console Output:**
```
🚫 Focus monitor: skipping blocked app: 1password.exe
```

### Test 5: Monitor Start/Stop
- [ ] Click "Start Monitor" in Settings
- [ ] Verify monitor starts (console message)
- [ ] Click "Stop Monitor"
- [ ] Verify monitor stops (console message)
- [ ] Verify no more focus detection after stop

### Test 6: Settings Persistence
- [ ] Configure poll interval to 200ms
- [ ] Configure debounce to 500ms
- [ ] Close and reopen app
- [ ] Verify settings are restored

### Test 7: Performance Under Load
- [ ] Start monitor
- [ ] Rapidly switch between multiple apps
- [ ] Monitor Task Manager for CPU usage
- [ ] Verify CPU < 2-3%

**Expected:** CPU usage stays low even with rapid focus changes

### Test 8: Metrics Accuracy
- [ ] Start monitor
- [ ] Focus 5 text fields
- [ ] Check metrics via Settings or console
- [ ] Verify counts are accurate

## Success Criteria

### Must Pass (Blocking):
- [ ] Focus monitor starts and stops cleanly
- [ ] Text field detection works (Notepad, VSCode)
- [ ] Floating icon appears after debounce
- [ ] Icon hides when focus lost
- [ ] Blocklist prevents icon in sensitive apps
- [ ] No crashes or memory leaks
- [ ] Settings UI functional

### Should Pass (Important):
- [ ] Debouncing prevents flickering
- [ ] CPU usage < 2-3%
- [ ] Metrics tracking accurate
- [ ] Settings persist across restarts
- [ ] Console logs are clear
- [ ] Error handling graceful

### Nice to Have (Optional):
- [ ] Sub-50ms poll time
- [ ] Smooth icon animation
- [ ] Advanced configuration options
- [ ] Per-app enable/disable

## Rollback Plan

If Sprint 6 fails:

1. **Disable focus monitor by default:**
   - Comment out auto-start in lib.rs
   - Keep UI but mark as "experimental"

2. **Remove focus monitor entirely:**
   ```bash
   git checkout src-tauri/src/lib.rs
   rm src-tauri/src/focus_monitor.rs
   git checkout src/components/Settings.tsx
   ```

3. **Hotkey workflow still works:**
   - Core functionality from Sprints 1-5 unaffected
   - Users can still use hotkey → icon → optimize

## Next Steps After Success

When all tests pass:
1. Mark Sprint 6 as complete
2. Document in CLAUDE.md as optional feature
3. Commit: `git commit -m "Sprint 6: Background focus monitoring (optional)"`
4. Proceed to Sprint 7 (Advanced Features)

## Common Pitfalls to Avoid

❌ **Don't:**
- Poll too frequently (< 50ms = high CPU)
- Forget COM initialization per-thread
- Hold locks across await points
- Ignore thread cleanup on drop
- Skip blocklist checking

✅ **Do:**
- Use 100ms+ poll interval by default
- Initialize COM in each thread
- Clone Arc before moving to threads
- Implement Drop for cleanup
- Check blocklist before showing icon
- Add clear CPU usage warnings

## File Reference

**Files being created:**
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\promptimus\src-tauri\src\focus_monitor.rs` (NEW - ~400 lines)

**Files being modified:**
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\promptimus\src-tauri\src\lib.rs` (module + commands)
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\promptimus\src\App.tsx` (event listeners)
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\promptimus\src\components\Settings.tsx` (UI)
- CSS files (settings styling)

**Expected line changes:**
- focus_monitor.rs: ~400 lines (NEW)
- lib.rs: ~50 lines added
- App.tsx: ~30 lines added
- Settings.tsx: ~100 lines added
- CSS: ~50 lines added

**Total new code:** ~630 lines
