# Sprint 4: End-to-End Integration & Polish - Implementation Checklist

## Goal
Complete end-to-end integration, add polish features, and ensure the full workflow is production-ready.

## Pre-Implementation Checklist

- [ ] Verify Sprint 1 is complete (text detection works)
- [ ] Verify Sprint 2 is complete (floating icon integration works)
- [ ] Verify Sprint 3 is complete (text replacement works)
- [ ] Test complete workflow: hotkey → icon → optimize → replace
- [ ] Review all console logs for clarity
- [ ] Check for any race conditions or timing issues

## Implementation Steps

### Step 1: Add Icon Auto-Hide on Lost Focus (30 min)

**Problem:** Floating icon stays visible even when user clicks away from text field.

**File:** `src/App.tsx`

**Location:** Add a new event listener in the useEffect hook

**Add after the hotkey listener:**
```typescript
// Hide floating icon when window loses focus or user clicks elsewhere
const unlistenBlur = listen("window-blur", async () => {
  console.log("🔒 Window lost focus - hiding floating icon");
  try {
    await invoke("hide_floating_icon");
  } catch (err) {
    // Icon might already be hidden, that's OK
  }
});

// Add to cleanup
return () => {
  unlistenHotkey();
  unlistenBlur(); // Add this cleanup
  // ... other cleanup ...
};
```

**Also add Rust event emitter:**

**File:** `src-tauri/src/lib.rs`

**Location:** In the `setup` function, add window event listener

**Add this code in setup function:**
```rust
// Listen for window focus changes
let main_window = app.get_webview_window("main").unwrap();
main_window.on_window_event(move |event| {
    match event {
        tauri::WindowEvent::Focused(focused) => {
            if !focused {
                println!("🔒 Main window lost focus");
                // Note: We can't directly access app here, so this is informational only
            }
        }
        _ => {}
    }
});
```

**Verification:**
- [ ] Event listener added to App.tsx
- [ ] Cleanup function calls `unlistenBlur()`
- [ ] Window event listener added to lib.rs
- [ ] Console logs when window loses focus

### Step 2: Add Loading States to Overlay (45 min)

**Problem:** User doesn't see feedback while LLM is processing.

**File:** `src/overlay.tsx`

**Location:** Add loading state and UI indicators

**Add state variable:**
```typescript
const [isReplacing, setIsReplacing] = useState(false);
```

**Update handleReplace function:**
```typescript
const handleReplace = async () => {
  console.log("🔄 Replace button clicked");
  setIsReplacing(true); // Add loading state

  try {
    // Try to replace via UI Automation first
    try {
      await invoke("replace_focused_field_text", { text: optimizedText });
      console.log("✅ Text replaced via UI Automation");

      // Success - hide overlay
      await invoke("hide_overlay");
      setIsReplacing(false);
      return;
    } catch (uiaError) {
      console.warn("⚠️  UI Automation replacement failed:", uiaError);
      console.log("ℹ️  Falling back to clipboard paste");
    }

    // Fallback: clipboard paste
    await invoke("restore_clipboard", { text: optimizedText });
    await invoke("simulate_paste");
    await invoke("hide_overlay");
    setIsReplacing(false);

    console.log("✅ Text replaced via clipboard fallback");
  } catch (err) {
    console.error("❌ Error replacing text:", err);
    setIsReplacing(false); // Reset loading state on error
  }
};
```

**Update button UI:**
```typescript
<button
  onClick={handleReplace}
  disabled={isReplacing || !optimizedText}
  className={isReplacing ? "button-replacing" : "button-primary"}
>
  {isReplacing ? "Replacing..." : "Replace"}
</button>
```

**Add CSS styling (in overlay.css or styled-components):**
```css
.button-replacing {
  background-color: #6b7280;
  cursor: wait;
  opacity: 0.7;
}

.button-replacing::after {
  content: "";
  display: inline-block;
  margin-left: 8px;
  width: 12px;
  height: 12px;
  border: 2px solid #fff;
  border-top-color: transparent;
  border-radius: 50%;
  animation: spinner 0.6s linear infinite;
}

@keyframes spinner {
  to { transform: rotate(360deg); }
}
```

**Verification:**
- [ ] `isReplacing` state added
- [ ] Button disabled during replacement
- [ ] Button text changes to "Replacing..."
- [ ] Loading spinner appears
- [ ] State resets on success and error

### Step 3: Add Error Recovery UI (30 min)

**Problem:** When replacement fails, user has no way to retry or copy manually.

**File:** `src/overlay.tsx`

**Add error state:**
```typescript
const [replacementError, setReplacementError] = useState<string | null>(null);
```

**Update handleReplace to set error:**
```typescript
const handleReplace = async () => {
  setIsReplacing(true);
  setReplacementError(null); // Clear previous errors

  try {
    // ... existing replacement logic ...
  } catch (err) {
    console.error("❌ Error replacing text:", err);
    setIsReplacing(false);
    setReplacementError(err instanceof Error ? err.message : String(err));
    // Don't hide overlay - show error UI instead
  }
};
```

**Add manual copy button:**
```typescript
const handleManualCopy = async () => {
  try {
    await invoke("restore_clipboard", { text: optimizedText });
    console.log("✅ Copied to clipboard - user can paste manually");
    await invoke("hide_overlay");
  } catch (err) {
    console.error("❌ Failed to copy to clipboard:", err);
  }
};
```

**Add error UI to render:**
```typescript
{replacementError && (
  <div className="error-banner">
    <span className="error-icon">⚠️</span>
    <span className="error-message">Replacement failed: {replacementError}</span>
    <div className="error-actions">
      <button onClick={handleManualCopy} className="button-secondary">
        Copy to Clipboard
      </button>
      <button onClick={handleReplace} className="button-primary">
        Retry
      </button>
    </div>
  </div>
)}
```

**Add CSS:**
```css
.error-banner {
  background-color: #fef2f2;
  border: 1px solid #fca5a5;
  border-radius: 8px;
  padding: 12px;
  margin-top: 12px;
}

.error-icon {
  font-size: 20px;
  margin-right: 8px;
}

.error-message {
  color: #991b1b;
  font-size: 14px;
}

.error-actions {
  margin-top: 8px;
  display: flex;
  gap: 8px;
}
```

**Verification:**
- [ ] Error state added
- [ ] Error message displayed in UI
- [ ] "Copy to Clipboard" button works
- [ ] "Retry" button re-attempts replacement
- [ ] Overlay stays visible on error

### Step 4: Add Keyboard Shortcuts to Overlay (30 min)

**Problem:** Users expect Escape to close overlay and Enter to replace.

**File:** `src/overlay.tsx`

**Add keyboard event listener:**
```typescript
useEffect(() => {
  const handleKeyDown = (e: KeyboardEvent) => {
    // ESC closes overlay
    if (e.key === "Escape") {
      console.log("⌨️  Escape pressed - closing overlay");
      invoke("hide_overlay");
      return;
    }

    // Enter replaces text (if optimized text is ready)
    if (e.key === "Enter" && optimizedText && !isReplacing) {
      console.log("⌨️  Enter pressed - replacing text");
      handleReplace();
      return;
    }

    // Ctrl+C copies optimized text to clipboard
    if (e.ctrlKey && e.key === "c" && optimizedText) {
      console.log("⌨️  Ctrl+C pressed - copying to clipboard");
      handleManualCopy();
      return;
    }
  };

  window.addEventListener("keydown", handleKeyDown);

  return () => {
    window.removeEventListener("keydown", handleKeyDown);
  };
}, [optimizedText, isReplacing]); // Re-run when these change
```

**Add keyboard hints to UI:**
```typescript
<div className="keyboard-hints">
  <span className="hint">
    <kbd>Enter</kbd> Replace
  </span>
  <span className="hint">
    <kbd>Esc</kbd> Cancel
  </span>
  <span className="hint">
    <kbd>Ctrl+C</kbd> Copy
  </span>
</div>
```

**Add CSS:**
```css
.keyboard-hints {
  display: flex;
  gap: 16px;
  margin-top: 12px;
  font-size: 12px;
  color: #6b7280;
}

.hint {
  display: flex;
  align-items: center;
  gap: 4px;
}

kbd {
  background-color: #f3f4f6;
  border: 1px solid #d1d5db;
  border-radius: 4px;
  padding: 2px 6px;
  font-family: monospace;
  font-size: 11px;
}
```

**Verification:**
- [ ] Escape key closes overlay
- [ ] Enter key replaces text (when ready)
- [ ] Ctrl+C copies to clipboard
- [ ] Keyboard hints visible in UI
- [ ] Event listener cleanup on unmount

### Step 5: Add Success Toast Notification (30 min)

**Problem:** User doesn't get clear feedback that replacement succeeded.

**File:** `src/overlay.tsx`

**Add toast state:**
```typescript
const [showSuccessToast, setShowSuccessToast] = useState(false);
```

**Update handleReplace to show toast:**
```typescript
// After successful replacement (both UI Automation and clipboard fallback):
setShowSuccessToast(true);
setTimeout(() => {
  invoke("hide_overlay");
}, 800); // Give user time to see success message
```

**Add toast UI:**
```typescript
{showSuccessToast && (
  <div className="success-toast">
    <span className="toast-icon">✅</span>
    <span className="toast-message">Text replaced successfully!</span>
  </div>
)}
```

**Add CSS with animation:**
```css
.success-toast {
  position: fixed;
  top: 20px;
  left: 50%;
  transform: translateX(-50%);
  background-color: #10b981;
  color: white;
  padding: 12px 24px;
  border-radius: 8px;
  box-shadow: 0 4px 6px rgba(0, 0, 0, 0.1);
  display: flex;
  align-items: center;
  gap: 8px;
  font-weight: 500;
  animation: toast-slide-in 0.3s ease-out;
  z-index: 10000;
}

@keyframes toast-slide-in {
  from {
    opacity: 0;
    transform: translateX(-50%) translateY(-20px);
  }
  to {
    opacity: 1;
    transform: translateX(-50%) translateY(0);
  }
}

.toast-icon {
  font-size: 20px;
}
```

**Verification:**
- [ ] Toast appears on successful replacement
- [ ] Toast shows for 800ms before overlay closes
- [ ] Animation is smooth
- [ ] Toast is visible above all content

### Step 6: Improve Console Logging (30 min)

**Problem:** Console logs are inconsistent and hard to filter.

**File:** `src-tauri/src/accessibility_win.rs` (and other Rust files)

**Standardize log prefixes:**
```
✅ = Success
⚠️  = Warning
❌ = Error
ℹ️  = Info
🔍 = Debug/Investigation
📝 = Data extraction
📐 = Measurements
🔄 = Processing
🚫 = Blocked/Denied
⌨️  = Keyboard input
🖱️  = Mouse input
🔒 = Security/Privacy
```

**Add log grouping function:**

**File:** Create `src-tauri/src/logger.rs`

```rust
/// Logging utilities for consistent console output

pub fn log_success(message: &str) {
    println!("✅ {}", message);
}

pub fn log_warning(message: &str) {
    println!("⚠️  {}", message);
}

pub fn log_error(message: &str) {
    eprintln!("❌ {}", message);
}

pub fn log_info(message: &str) {
    println!("ℹ️  {}", message);
}

pub fn log_debug(message: &str) {
    println!("🔍 {}", message);
}

pub fn log_data(message: &str) {
    println!("📝 {}", message);
}

pub fn log_security(message: &str) {
    println!("🔒 {}", message);
}
```

**Update lib.rs to declare module:**
```rust
mod logger;
```

**Update key files to use logger:**

Example in `accessibility_win.rs`:
```rust
use crate::logger::*;

// Instead of:
println!("✅ Windows UI Automation initialized");

// Use:
log_success("Windows UI Automation initialized");
```

**Verification:**
- [ ] `logger.rs` module created
- [ ] Module declared in `lib.rs`
- [ ] Key files updated to use logger functions
- [ ] Console logs are consistent and clear

### Step 7: Add Telemetry/Analytics (Optional - 45 min)

**Goal:** Track success rates and performance metrics (locally, no external services).

**File:** Create `src-tauri/src/metrics.rs`

```rust
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Metrics {
    pub total_optimizations: u64,
    pub successful_replacements: u64,
    pub failed_replacements: u64,
    pub clipboard_fallbacks: u64,
    pub avg_replacement_time_ms: f64,
    pub total_replacement_time_ms: f64,
}

impl Metrics {
    pub fn new() -> Self {
        Metrics {
            total_optimizations: 0,
            successful_replacements: 0,
            failed_replacements: 0,
            clipboard_fallbacks: 0,
            avg_replacement_time_ms: 0.0,
            total_replacement_time_ms: 0.0,
        }
    }

    pub fn record_optimization(&mut self) {
        self.total_optimizations += 1;
    }

    pub fn record_replacement_success(&mut self, duration: Duration) {
        self.successful_replacements += 1;
        let duration_ms = duration.as_secs_f64() * 1000.0;
        self.total_replacement_time_ms += duration_ms;
        self.avg_replacement_time_ms =
            self.total_replacement_time_ms / self.successful_replacements as f64;
    }

    pub fn record_replacement_failure(&mut self) {
        self.failed_replacements += 1;
    }

    pub fn record_clipboard_fallback(&mut self) {
        self.clipboard_fallbacks += 1;
    }

    pub fn print_summary(&self) {
        println!("\n📊 Session Metrics:");
        println!("  Total optimizations: {}", self.total_optimizations);
        println!("  Successful replacements: {}", self.successful_replacements);
        println!("  Failed replacements: {}", self.failed_replacements);
        println!("  Clipboard fallbacks: {}", self.clipboard_fallbacks);
        println!("  Avg replacement time: {:.2}ms", self.avg_replacement_time_ms);
        println!("");
    }
}

pub type MetricsState = Arc<Mutex<Metrics>>;

pub fn create_metrics_state() -> MetricsState {
    Arc::new(Mutex::new(Metrics::new()))
}
```

**Add to lib.rs AppState:**
```rust
mod metrics;
use metrics::{create_metrics_state, MetricsState};

// In setup function:
let metrics = create_metrics_state();
app.manage(metrics);
```

**Add metrics recording to commands:**

Example in `replace_focused_field_text`:
```rust
#[tauri::command]
fn replace_focused_field_text(
    monitor: tauri::State<'_, Arc<Mutex<accessibility_win::AccessibilityMonitor>>>,
    metrics: tauri::State<'_, MetricsState>,
    text: String,
) -> Result<(), String> {
    let start = std::time::Instant::now();

    let result = {
        let mut monitor = monitor.lock().unwrap();
        monitor.replace_text_in_focused_field(&text)
    };

    let mut metrics_lock = metrics.lock().unwrap();

    match result {
        Ok(_) => {
            metrics_lock.record_replacement_success(start.elapsed());
            Ok(())
        }
        Err(e) => {
            metrics_lock.record_replacement_failure();
            Err(e.to_string())
        }
    }
}
```

**Add command to get metrics:**
```rust
#[tauri::command]
fn get_metrics(metrics: tauri::State<'_, MetricsState>) -> Metrics {
    metrics.lock().unwrap().clone()
}
```

**Add to invoke_handler:**
```rust
.invoke_handler(tauri::generate_handler![
    // ... existing commands ...
    get_metrics,
])
```

**Display in Settings UI (optional):**

**File:** `src/components/Settings.tsx`

```typescript
const [metrics, setMetrics] = useState<any>(null);

useEffect(() => {
  const loadMetrics = async () => {
    const data = await invoke("get_metrics");
    setMetrics(data);
  };
  loadMetrics();
}, []);

// In render:
{metrics && (
  <div className="metrics-section">
    <h3>Session Statistics</h3>
    <div className="metrics-grid">
      <div className="metric">
        <span className="metric-value">{metrics.total_optimizations}</span>
        <span className="metric-label">Total Optimizations</span>
      </div>
      <div className="metric">
        <span className="metric-value">{metrics.successful_replacements}</span>
        <span className="metric-label">Successful Replacements</span>
      </div>
      <div className="metric">
        <span className="metric-value">{metrics.avg_replacement_time_ms.toFixed(0)}ms</span>
        <span className="metric-label">Avg Replacement Time</span>
      </div>
    </div>
  </div>
)}
```

**Verification:**
- [ ] Metrics module created
- [ ] Metrics state added to AppState
- [ ] Recording added to key commands
- [ ] `get_metrics` command works
- [ ] Optional: Metrics displayed in Settings UI

## Build Verification Checklist

### Frontend Build Check
- [ ] Run `npm run build` from project root
- [ ] No TypeScript compilation errors
- [ ] All new components compile
- [ ] CSS changes applied correctly

### Backend Build Check
- [ ] Run `cargo check` from `src-tauri/` directory
- [ ] No compilation errors
- [ ] Logger module compiles
- [ ] Metrics module compiles (if implemented)

### Integration Test
- [ ] Run `npm run tauri dev`
- [ ] App starts without errors
- [ ] All windows open correctly
- [ ] Console logs are clean and consistent

## Testing Checklist

### Test 1: Complete Workflow (Notepad)
- [ ] Open Notepad, type text
- [ ] Press hotkey
- [ ] Verify floating icon appears
- [ ] Click floating icon
- [ ] Verify overlay appears with loading state
- [ ] Wait for LLM optimization
- [ ] Press Enter key (keyboard shortcut)
- [ ] Verify success toast appears
- [ ] Verify text replaced in Notepad
- [ ] Verify overlay closes after 800ms

**Expected:** Smooth workflow, no errors, clear feedback

### Test 2: Error Recovery (Read-Only Field)
- [ ] Create read-only file in Notepad
- [ ] Try to replace text
- [ ] Verify error banner appears
- [ ] Click "Copy to Clipboard" button
- [ ] Verify text copied successfully
- [ ] Manually paste (Ctrl+V)

**Expected:** Error handled gracefully, manual copy works

### Test 3: Keyboard Shortcuts
- [ ] Open overlay
- [ ] Press Escape
- [ ] Verify overlay closes
- [ ] Open overlay again
- [ ] Wait for optimization
- [ ] Press Enter
- [ ] Verify replacement happens

**Expected:** All keyboard shortcuts work

### Test 4: Icon Auto-Hide
- [ ] Open Notepad, press hotkey
- [ ] Verify icon appears
- [ ] Click on desktop (away from Notepad)
- [ ] Verify icon disappears

**Expected:** Icon hides when focus lost

### Test 5: Metrics Tracking (if implemented)
- [ ] Perform 3 successful optimizations
- [ ] Perform 1 failed optimization
- [ ] Open Settings
- [ ] Verify metrics show: 4 total, 3 successful, 1 failed

**Expected:** Metrics accurate

## Success Criteria

### Must Pass (Blocking):
- [ ] Complete workflow works end-to-end
- [ ] Loading states provide user feedback
- [ ] Error recovery UI works
- [ ] Keyboard shortcuts functional
- [ ] Success toast appears
- [ ] Console logs are clean and consistent

### Should Pass (Important):
- [ ] Icon auto-hides on focus loss
- [ ] Error messages are clear and actionable
- [ ] Retry button works
- [ ] Manual copy fallback works
- [ ] Performance is good (< 200ms replacement)

### Nice to Have (Optional):
- [ ] Metrics tracking implemented
- [ ] Metrics displayed in Settings
- [ ] All animations smooth
- [ ] UI feels polished and professional

## Rollback Plan

If Sprint 4 fails:
1. Restore all modified files via git
2. Keep Sprint 1-3 functionality
3. Test that core replacement still works

## Next Steps After Success

When all tests pass:
1. Mark Sprint 4 as complete
2. Commit changes: `git commit -m "Sprint 4: End-to-end integration and polish"`
3. Proceed to Sprint 5 (Comprehensive Testing & Documentation)

## Common Pitfalls to Avoid

❌ **Don't:**
- Break existing functionality with new features
- Remove error handling
- Make UI changes without considering UX
- Add features without testing

✅ **Do:**
- Test each feature independently
- Maintain backward compatibility
- Provide clear user feedback for all actions
- Use consistent patterns across codebase

## File Reference

**Files being modified:**
- `src/App.tsx` (blur listener)
- `src/overlay.tsx` (loading states, error UI, keyboard shortcuts, toast)
- `src-tauri/src/logger.rs` (NEW - logging utilities)
- `src-tauri/src/metrics.rs` (NEW - optional metrics)
- `src-tauri/src/lib.rs` (metrics integration, window events)
- CSS files (styling for new UI elements)

**Expected line changes:**
- App.tsx: ~20 lines
- overlay.tsx: ~100 lines (significant UI additions)
- logger.rs: ~40 lines (NEW)
- metrics.rs: ~80 lines (NEW, optional)
- lib.rs: ~30 lines
- CSS: ~80 lines

**Total new code:** ~350 lines (includes optional metrics)
