# Sprint 2: Frontend Integration - Implementation Checklist

## Goal
Integrate Windows UI Automation with frontend hotkey handling and floating icon system.

## Pre-Implementation Checklist

- [ ] Verify Sprint 1 is complete and tested
- [ ] Console logs show successful text field detection
- [ ] Read current `src/App.tsx` hotkey handler (lines 65-89)
- [ ] Read `src/floating-icon.tsx` click handler (lines 40-50)
- [ ] Verify `get_focused_field_info` command exists in `lib.rs`
- [ ] Verify `show_floating_icon` command exists in `lib.rs`

## Implementation Steps

### Step 1: Modify Hotkey Handler in App.tsx (60 min)

**File:** `src/App.tsx`

**Location:** Around lines 65-89 (inside the `useEffect` hook)

**Current Code:**
```typescript
const unlistenHotkey = listen<{ timestamp: number }>("hotkey-pressed", async (event) => {
  setStatus("Capturing clipboard...");

  try {
    const clipboardText = await invoke<string>("capture_clipboard");

    if (!clipboardText || clipboardText.trim().length === 0) {
      setError("Clipboard is empty. Please copy some text first.");
      return;
    }

    await invoke("show_overlay", { text: clipboardText });
    setStatus("Overlay shown");
  } catch (err) {
    setError(`Error: ${err}`);
  }
});
```

**Replace with:**
```typescript
const unlistenHotkey = listen<{ timestamp: number }>("hotkey-pressed", async (event) => {
  setStatus("Checking focused field...");

  try {
    // First, try to get focused field info via Windows UI Automation
    const focusedField = await invoke<any | null>("get_focused_field_info");

    if (focusedField) {
      console.log("✅ Focused field detected:", focusedField);

      // Calculate icon position (8px offset from bottom-right of field)
      const iconX = focusedField.bounds.right + 8;
      const iconY = focusedField.bounds.top;

      console.log(`📍 Showing floating icon at (${iconX}, ${iconY})`);

      // Show floating icon at calculated position
      await invoke("show_floating_icon", { x: iconX, y: iconY });
      setStatus("Click floating icon to optimize");
      return;
    }

    // Fallback to clipboard workflow if no focused field detected
    console.log("ℹ️  No focused field detected, using clipboard workflow");
    setStatus("Capturing clipboard...");

    const clipboardText = await invoke<string>("capture_clipboard");

    if (!clipboardText || clipboardText.trim().length === 0) {
      setError("Clipboard is empty. Please copy some text first.");
      return;
    }

    await invoke("show_overlay", { text: clipboardText });
    setStatus("Overlay shown");
  } catch (err) {
    console.error("Hotkey handler error:", err);
    setError(`Error: ${err}`);
  }
});
```

**Verification:**
- [ ] Code is inside the `useEffect` hook that sets up event listeners
- [ ] Uses `invoke<any | null>` for focused field (can return null)
- [ ] Calculates icon position with 8px offset
- [ ] Fallback to clipboard workflow if `focusedField` is null
- [ ] Console.log statements added for debugging
- [ ] Error handling preserves original behavior

### Step 2: Implement Floating Icon Click Handler (45 min)

**File:** `src/floating-icon.tsx`

**Location:** Around lines 40-50

**Current Code:**
```typescript
const handleClick = async () => {
  console.log("Floating icon clicked!");
  // TODO: Trigger text optimization workflow
};
```

**Replace with:**
```typescript
const handleClick = async () => {
  console.log("🖱️  Floating icon clicked!");

  try {
    // Get the focused field info (includes text content)
    const focusedField = await invoke<any | null>("get_focused_field_info");

    if (!focusedField) {
      console.error("❌ No focused field found when icon was clicked");
      await invoke("hide_floating_icon");
      return;
    }

    console.log(`✅ Got focused field text: ${focusedField.text.length} chars`);
    console.log(`📋 Element type: ${focusedField.element_type}`);

    // Hide the floating icon
    await invoke("hide_floating_icon");

    // Show overlay with the focused field's text
    await invoke("show_overlay", { text: focusedField.text });

    console.log("✅ Overlay shown with focused field text");
  } catch (err) {
    console.error("❌ Error in floating icon click handler:", err);
    // Hide icon even on error
    await invoke("hide_floating_icon");
  }
};
```

**Verification:**
- [ ] Function is async
- [ ] Calls `get_focused_field_info` to get current text
- [ ] Handles null case (no focused field)
- [ ] Hides floating icon before showing overlay
- [ ] Shows overlay with `focusedField.text`
- [ ] Error handling hides icon
- [ ] Console logs for debugging

### Step 3: Add TypeScript Type Definitions (15 min)

**File:** `src/types.ts` (create if doesn't exist)

**Create new file with:**
```typescript
// Windows UI Automation types

export interface Rect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export interface FocusedField {
  text: string;
  bounds: Rect;
  element_type: string; // "Edit" | "Document"
}
```

**Then import in both files:**

**In `src/App.tsx`** (add to imports at top):
```typescript
import type { FocusedField } from './types';
```

**Change the invoke call:**
```typescript
const focusedField = await invoke<FocusedField | null>("get_focused_field_info");
```

**In `src/floating-icon.tsx`** (add to imports at top):
```typescript
import type { FocusedField } from './types';
```

**Change the invoke call:**
```typescript
const focusedField = await invoke<FocusedField | null>("get_focused_field_info");
```

**Verification:**
- [ ] `src/types.ts` file created
- [ ] `Rect` interface matches Rust struct (4 f64 fields)
- [ ] `FocusedField` interface matches Rust struct (3 fields)
- [ ] Both files import the types
- [ ] TypeScript compilation succeeds
- [ ] No type errors in IDE

### Step 4: Update lib.rs to Pass Blocklist (30 min)

**File:** `src-tauri/src/lib.rs`

**Location:** Around lines 266-285 (get_focused_field_info command)

**Current Code:**
```rust
#[tauri::command]
fn get_focused_field_info(
    monitor: tauri::State<'_, Arc<Mutex<accessibility_win::AccessibilityMonitor>>>,
) -> Result<Option<accessibility_win::FocusedField>, String> {
    let mut monitor = monitor.lock().map_err(|e| e.to_string())?;
    monitor.update_focused_field().map_err(|e| e.to_string())
}
```

**Replace with:**
```rust
#[tauri::command]
fn get_focused_field_info(
    monitor: tauri::State<'_, Arc<Mutex<accessibility_win::AccessibilityMonitor>>>,
    blocklist: tauri::State<'_, Arc<Mutex<validator::BlocklistConfig>>>,
) -> Result<Option<accessibility_win::FocusedField>, String> {
    let mut monitor = monitor.lock().map_err(|e| e.to_string())?;
    let blocklist = blocklist.lock().map_err(|e| e.to_string())?;

    // Get focused field info
    let focused_field = monitor.update_focused_field().map_err(|e| e.to_string())?;

    // Check blocklist if we found a focused field
    if let Some(field) = focused_field {
        // Get process name from the focused element
        let process_name = monitor.get_focused_process_name()
            .unwrap_or_else(|_| "unknown".to_string());

        println!("🔍 Checking blocklist for process: {}", process_name);

        if blocklist.is_app_blocked(&process_name) {
            println!("🚫 App blocked by security policy: {}", process_name);
            return Ok(None);
        }

        Ok(Some(field))
    } else {
        Ok(None)
    }
}
```

**Verification:**
- [ ] Added `blocklist` parameter with correct type
- [ ] Blocklist is locked before use
- [ ] Calls `get_focused_process_name()` helper method
- [ ] Checks `is_app_blocked()` before returning field
- [ ] Returns `None` if app is blocked
- [ ] Console logs show blocklist check results

### Step 5: Add get_focused_process_name() Helper (30 min)

**File:** `src-tauri/src/accessibility_win.rs`

**Location:** Add to the `impl AccessibilityMonitor` block, after the existing helper methods

**Add this method:**
```rust
/// Get the process name of the application owning the focused element
///
/// This is used for security blocklist checks to prevent optimizing text
/// in password managers, banking apps, etc.
pub fn get_focused_process_name(&self) -> Result<String, Box<dyn Error>> {
    unsafe {
        // Get the currently focused element
        let focused_element = self.automation.GetFocusedElement()
            .map_err(|e| format!("Failed to get focused element: {:?}", e))?;

        // Get the process ID
        let process_id = focused_element.CurrentProcessId()
            .map_err(|e| format!("Failed to get process ID: {:?}", e))?;

        println!("ℹ️  Focused element process ID: {}", process_id);

        // Get process name from PID using Windows API
        use windows::Win32::System::Threading::*;
        use windows::Win32::Foundation::*;

        let process_handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            process_id,
        ).map_err(|e| format!("Failed to open process: {:?}", e))?;

        let mut exe_path: Vec<u16> = vec![0; 260]; // MAX_PATH
        let mut size = exe_path.len() as u32;

        let success = QueryFullProcessImageNameW(
            process_handle,
            PROCESS_NAME_WIN32,
            &mut exe_path,
            &mut size,
        );

        CloseHandle(process_handle).ok();

        if !success.as_bool() {
            return Err("Failed to get process name".into());
        }

        // Convert wide string to Rust String
        let exe_path_str = String::from_utf16_lossy(&exe_path[..size as usize]);

        // Extract just the filename (e.g., "chrome.exe" from "C:\...\chrome.exe")
        let process_name = std::path::Path::new(&exe_path_str)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_lowercase();

        println!("✅ Focused process name: {}", process_name);

        Ok(process_name)
    }
}
```

**Also add to imports at top of file:**
```rust
use windows::Win32::System::Threading::*;
```

**Verification:**
- [ ] Method signature: `pub fn get_focused_process_name(&self) -> Result<String, Box<dyn Error>>`
- [ ] Uses `CurrentProcessId()` from UI Automation
- [ ] Uses `OpenProcess` with `PROCESS_QUERY_LIMITED_INFORMATION`
- [ ] Uses `QueryFullProcessImageNameW` to get exe path
- [ ] Closes process handle with `CloseHandle`
- [ ] Extracts filename only (not full path)
- [ ] Converts to lowercase for case-insensitive comparison
- [ ] Returns error if any step fails

## Build Verification Checklist

### Frontend Build Check
- [ ] Run `npm run build` from project root
- [ ] No TypeScript compilation errors
- [ ] Check that `src/types.ts` is included in build
- [ ] Verify both `App.tsx` and `floating-icon.tsx` compile

### Backend Build Check
- [ ] Run `cargo check` from `src-tauri/` directory
- [ ] No compilation errors
- [ ] Check that `get_focused_process_name()` compiles
- [ ] Verify Windows Threading API imports work

### Expected Warnings (OK to ignore):
- Unused import warnings
- Unused variable warnings
- Dead code warnings

### Common Compilation Errors & Fixes:

**Error: "Cannot find module './types'"**
- Fix: Verify `src/types.ts` file was created
- Fix: Check import path is correct (relative path)

**Error: "Property 'bounds' does not exist on type 'any'"**
- Fix: Change `any` to `FocusedField | null` in invoke calls

**Error: "cannot find value `PROCESS_QUERY_LIMITED_INFORMATION`"**
- Fix: Add to Cargo.toml under `[target.'cfg(windows)'.dependencies]`:
  ```toml
  windows = { version = "0.58", features = [
      "Win32_System_Threading",
      "Win32_UI_Accessibility",
      "Win32_System_Com",
      "Win32_Foundation"
  ] }
  ```

**Error: "method `get_focused_process_name` not found"**
- Fix: Verify method is inside `impl AccessibilityMonitor` block
- Fix: Check method is marked `pub`

## Testing Checklist

### Test 1: Notepad Detection with Floating Icon
- [ ] Open Notepad
- [ ] Type: "test text"
- [ ] Leave cursor in Notepad
- [ ] Press hotkey (Ctrl+Shift+P)

**Expected Behavior:**
- Console shows: "✅ Focused field detected:"
- Console shows: "📍 Showing floating icon at (X, Y)"
- Main window status: "Click floating icon to optimize"
- **Floating icon window appears** near Notepad window

**Expected Console Output:**
```
✅ Focused element is a text field (type: 50004)
✅ Extracted text via ValuePattern
📝 Extracted text (9 chars)
📐 Element bounds: left=XXX, top=XXX, right=XXX, bottom=XXX
✅ Focused field detected: Object { text: "test text", bounds: {...}, element_type: "Edit" }
📍 Showing floating icon at (XXX, XXX)
```

### Test 2: Floating Icon Click → Overlay
- [ ] With floating icon visible (from Test 1)
- [ ] Click the floating icon

**Expected Behavior:**
- Floating icon disappears
- Overlay window appears
- Overlay shows "test text" in original text panel
- LLM optimization begins

**Expected Console Output:**
```
🖱️  Floating icon clicked!
✅ Got focused field text: 9 chars
📋 Element type: Edit
✅ Overlay shown with focused field text
```

### Test 3: VSCode Detection
- [ ] Open VSCode
- [ ] Open a file or new document
- [ ] Type: "hello world"
- [ ] Press hotkey

**Expected Behavior:**
- Floating icon appears near VSCode editor
- Console shows control type 50030 (Document)

**Expected Console Output:**
```
✅ Focused element is a text field (type: 50030)
✅ Extracted text via TextPattern
📝 Extracted text (11 chars)
✅ Focused field detected: Object { element_type: "Document", ... }
📍 Showing floating icon at (XXX, XXX)
```

### Test 4: Blocklist Security (1Password)
- [ ] Install 1Password (or configure blocklist for another app)
- [ ] Open 1Password
- [ ] Focus on a password field
- [ ] Press hotkey

**Expected Behavior:**
- NO floating icon appears
- Console shows blocklist check
- Console shows blocked message
- App falls back to clipboard workflow

**Expected Console Output:**
```
✅ Focused element is a text field (type: 50004)
✅ Extracted text via ValuePattern
🔍 Checking blocklist for process: 1password.exe
🚫 App blocked by security policy: 1password.exe
ℹ️  No focused field detected, using clipboard workflow
```

### Test 5: Non-Text Field (Desktop)
- [ ] Click Windows desktop
- [ ] Press hotkey

**Expected Behavior:**
- NO floating icon appears
- Falls back to clipboard workflow
- Main window status: "Capturing clipboard..."

**Expected Console Output:**
```
⚠️  Could not get focused element: <error>
ℹ️  No focused field detected, using clipboard workflow
```

### Test 6: Empty Text Field
- [ ] Open Notepad
- [ ] Leave it empty
- [ ] Press hotkey

**Expected Behavior (Choose One):**

**Option A: Show icon anyway**
- Floating icon appears
- Click icon → Overlay shows empty text
- LLM may refuse to optimize empty input

**Option B: Skip icon for empty fields**
- NO floating icon appears
- Falls back to clipboard workflow

**Decision Point:** Which behavior do you prefer?
- [ ] Choose Option A or Option B
- [ ] Implement chosen behavior in `App.tsx` hotkey handler:
  ```typescript
  // Option B: Skip empty fields
  if (focusedField && focusedField.text.trim().length > 0) {
      // Show floating icon
  } else {
      // Fallback to clipboard
  }
  ```

### Test 7: End-to-End Workflow
- [ ] Open VSCode
- [ ] Type: "this is a poorly writen sentence"
- [ ] Press hotkey
- [ ] Wait for floating icon
- [ ] Click floating icon
- [ ] Wait for LLM optimization
- [ ] Verify diff shows changes
- [ ] Click "Accept" (Sprint 3 will implement replacement)

**Expected Outcome:**
- Full workflow works: hotkey → icon → overlay → LLM → diff
- Text is NOT yet replaced automatically (Sprint 3)
- Clipboard workflow still works for final paste

## Success Criteria

### Must Pass (Blocking):
- [ ] Frontend compiles without errors (`npm run build`)
- [ ] Backend compiles without errors (`cargo check`)
- [ ] App starts without crashing
- [ ] Hotkey triggers focused field detection
- [ ] Floating icon appears near text fields
- [ ] Floating icon click shows overlay
- [ ] Blocklist prevents icon in blocked apps
- [ ] Fallback to clipboard works when no field detected

### Should Pass (Important):
- [ ] Notepad detection shows floating icon
- [ ] VSCode detection shows floating icon
- [ ] Chrome detection works
- [ ] Empty fields handle gracefully (no crash)
- [ ] Console logs are clear and helpful
- [ ] TypeScript types prevent errors

### Nice to Have (Optional):
- [ ] Icon positioning is visually correct
- [ ] Icon appears quickly (< 100ms)
- [ ] Process name detection works reliably
- [ ] All console logs use consistent emoji indicators

## Rollback Plan

If Sprint 2 fails:

1. **Restore previous App.tsx:**
   ```bash
   git checkout src/App.tsx
   ```

2. **Restore previous floating-icon.tsx:**
   ```bash
   git checkout src/floating-icon.tsx
   ```

3. **Remove types.ts:**
   ```bash
   rm src/types.ts
   ```

4. **Restore lib.rs:**
   ```bash
   git checkout src-tauri/src/lib.rs
   ```

5. **Remove process name method from accessibility_win.rs:**
   - Comment out `get_focused_process_name()` method
   - Or restore entire file: `git checkout src-tauri/src/accessibility_win.rs`

6. **Verify app still works:**
   - Run `cargo check`
   - Run `npm run build`
   - Run `npm run tauri dev`
   - Test clipboard workflow

## Next Steps After Success

When all tests pass:
1. Mark Sprint 2 as complete in todo list
2. Update CLAUDE.md if needed
3. Commit changes: `git commit -m "Sprint 2: Frontend integration for Windows UI Automation"`
4. Proceed to Sprint 3 (Text Replacement Logic)

## Common Pitfalls to Avoid

❌ **Don't:**
- Forget to check if `focusedField` is null before accessing properties
- Remove the clipboard fallback logic (always needed as backup)
- Block the UI thread with synchronous operations
- Skip error handling in async functions
- Forget to hide floating icon before showing overlay

✅ **Do:**
- Always check for null/undefined before accessing fields
- Preserve clipboard workflow as fallback
- Use async/await for all Tauri invoke calls
- Add console.log for debugging
- Test with multiple applications (Notepad, VSCode, Chrome)
- Verify blocklist security works

## File Reference

**Files being modified:**
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\promptimus\src\App.tsx` (hotkey handler)
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\promptimus\src\floating-icon.tsx` (click handler)
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\promptimus\src\types.ts` (NEW - type definitions)
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\promptimus\src-tauri\src\lib.rs` (blocklist integration)
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\promptimus\src-tauri\src\accessibility_win.rs` (process name helper)

**Files to verify but NOT modify:**
- `src-tauri/src/floating_icon.rs` (already has show/hide commands)
- `src-tauri/src/validator.rs` (already has blocklist)
- `src-tauri/src/overlay.rs` (already has show overlay command)

**Expected line changes:**
- App.tsx: ~30 lines modified (lines 65-89)
- floating-icon.tsx: ~25 lines modified (lines 40-50)
- types.ts: ~15 lines (NEW file)
- lib.rs: ~15 lines modified (lines 266-285)
- accessibility_win.rs: ~60 lines added (new method)
