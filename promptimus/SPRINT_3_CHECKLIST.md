# Sprint 3: Text Replacement Logic - Implementation Checklist

## Goal
Implement direct text replacement in focused fields using Windows UI Automation, eliminating the need for manual Ctrl+V paste.

## Pre-Implementation Checklist

- [ ] Verify Sprint 1 is complete (text extraction works)
- [ ] Verify Sprint 2 is complete (floating icon integration works)
- [ ] Read current `accessibility_win.rs` replace_text_in_focused_field() stub
- [ ] Read `src/overlay.tsx` handleReplace function
- [ ] Verify `replace_focused_field_text` command exists in `lib.rs`
- [ ] Test that focused_element_cache is being populated correctly

## Implementation Steps

### Step 1: Implement ValuePattern SetValue() (60 min)

**File:** `src-tauri/src/accessibility_win.rs`

**Location:** Replace the stub method (around lines 134-136)

**Current Stub:**
```rust
pub fn replace_text_in_focused_field(&mut self, _text: &str) -> Result<(), Box<dyn Error>> {
    Err("Text replacement not yet implemented (Sprint 3). Use clipboard paste for now.".into())
}
```

**Replace with:**
```rust
/// Replace text in the currently focused field
///
/// Attempts direct replacement via UI Automation patterns:
/// 1. ValuePattern.SetValue() for simple text inputs (fastest)
/// 2. TextPattern.Select() + clipboard paste for rich text controls
/// 3. Fallback to clipboard + simulated paste if patterns unavailable
pub fn replace_text_in_focused_field(&mut self, new_text: &str) -> Result<(), Box<dyn Error>> {
    unsafe {
        // Get the cached focused element
        let element = self.focused_element_cache.as_ref()
            .ok_or("No focused element cached. Call update_focused_field() first.")?;

        println!("🔄 Attempting to replace text with {} chars", new_text.len());

        // Try Method 1: ValuePattern SetValue (simple text fields)
        match element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId.0) {
            Ok(value_pattern) => {
                // Check if the control is read-only
                match value_pattern.CurrentIsReadOnly() {
                    Ok(is_readonly) => {
                        if is_readonly.as_bool() {
                            println!("⚠️  ValuePattern available but element is read-only");
                            return Err("Cannot replace text: element is read-only".into());
                        }
                    }
                    Err(e) => {
                        println!("⚠️  Could not check read-only status: {:?}", e);
                    }
                }

                // Set the new value
                let value_bstr = BSTR::from(new_text);
                match value_pattern.SetValue(&value_bstr) {
                    Ok(_) => {
                        println!("✅ Text replaced via ValuePattern.SetValue()");
                        return Ok(());
                    }
                    Err(e) => {
                        println!("⚠️  ValuePattern.SetValue() failed: {:?}", e);
                        // Continue to next method
                    }
                }
            }
            Err(_) => {
                println!("ℹ️  ValuePattern not available, trying TextPattern");
                // Continue to next method
            }
        }

        // Try Method 2: TextPattern Select + clipboard paste (rich text controls)
        match self.replace_via_textpattern(element, new_text) {
            Ok(_) => return Ok(()),
            Err(e) => {
                println!("⚠️  TextPattern method failed: {:?}", e);
                // Continue to fallback
            }
        }

        // Method 3: Fallback to clipboard + simulated paste
        println!("ℹ️  Falling back to clipboard + paste simulation");
        self.replace_via_clipboard_paste(element, new_text)
    }
}
```

**Verification:**
- [ ] Method signature: `pub fn replace_text_in_focused_field(&mut self, new_text: &str) -> Result<(), Box<dyn Error>>`
- [ ] Checks if element is in cache first
- [ ] Tries three methods in order: ValuePattern → TextPattern → Clipboard
- [ ] Checks `CurrentIsReadOnly()` before attempting SetValue
- [ ] Converts string to BSTR for SetValue
- [ ] Returns early on first successful method
- [ ] Console logs show which method succeeded

### Step 2: Implement TextPattern Select + Paste (45 min)

**File:** `src-tauri/src/accessibility_win.rs`

**Location:** Add as new helper method in `impl AccessibilityMonitor` block

**Add this method:**
```rust
/// Replace text using TextPattern (for rich text controls)
///
/// Steps:
/// 1. Get DocumentRange (entire text content)
/// 2. Call Select() to select all text
/// 3. Copy new text to clipboard
/// 4. Simulate Ctrl+V paste
fn replace_via_textpattern(&self, element: &IUIAutomationElement, new_text: &str) -> Result<(), Box<dyn Error>> {
    unsafe {
        // Get TextPattern
        let text_pattern = element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId.0)
            .map_err(|e| format!("TextPattern not available: {:?}", e))?;

        println!("✅ TextPattern available");

        // Get the document range (entire text)
        let document_range = text_pattern.DocumentRange()
            .map_err(|e| format!("Failed to get DocumentRange: {:?}", e))?;

        println!("✅ Got DocumentRange");

        // Select all text in the control
        document_range.Select()
            .map_err(|e| format!("Failed to select text: {:?}", e))?;

        println!("✅ Text selected via TextPattern");

        // Small delay to ensure selection completes
        std::thread::sleep(std::time::Duration::from_millis(50));

        // Copy new text to clipboard
        crate::clipboard::set_clipboard(new_text)
            .map_err(|e| format!("Failed to set clipboard: {:?}", e))?;

        println!("✅ New text copied to clipboard");

        // Small delay to ensure clipboard is set
        std::thread::sleep(std::time::Duration::from_millis(50));

        // Simulate Ctrl+V paste
        crate::input_sim::simulate_paste()
            .map_err(|e| format!("Failed to simulate paste: {:?}", e))?;

        println!("✅ Text replaced via TextPattern.Select() + paste");

        Ok(())
    }
}
```

**Verification:**
- [ ] Method signature: `fn replace_via_textpattern(&self, element: &IUIAutomationElement, new_text: &str) -> Result<(), Box<dyn Error>>`
- [ ] Uses `UIA_TextPatternId.0` (note the `.0`)
- [ ] Calls `DocumentRange()` to get full text range
- [ ] Calls `Select()` to select all text
- [ ] Uses 50ms delays for timing (important!)
- [ ] Calls `crate::clipboard::set_clipboard()`
- [ ] Calls `crate::input_sim::simulate_paste()`
- [ ] Returns error if any step fails

### Step 3: Implement Clipboard Paste Fallback (30 min)

**File:** `src-tauri/src/accessibility_win.rs`

**Location:** Add as new helper method in `impl AccessibilityMonitor` block

**Add this method:**
```rust
/// Fallback method: Replace text using clipboard + paste simulation
///
/// This method:
/// 1. Tries to focus the element (important!)
/// 2. Selects all text with Ctrl+A
/// 3. Copies new text to clipboard
/// 4. Simulates Ctrl+V paste
///
/// This is the most compatible method but least elegant.
fn replace_via_clipboard_paste(&self, element: &IUIAutomationElement, new_text: &str) -> Result<(), Box<dyn Error>> {
    unsafe {
        println!("ℹ️  Using clipboard paste fallback method");

        // Try to set focus on the element first
        match element.SetFocus() {
            Ok(_) => println!("✅ Element focused successfully"),
            Err(e) => {
                println!("⚠️  Could not set focus: {:?}", e);
                println!("ℹ️  Continuing anyway (element may already be focused)");
            }
        }

        // Small delay to ensure focus is set
        std::thread::sleep(std::time::Duration::from_millis(100));

        // Simulate Ctrl+A to select all text
        use windows::Win32::UI::Input::KeyboardAndMouse::*;

        // Press Ctrl+A (select all)
        println!("⌨️  Simulating Ctrl+A (select all)");
        crate::input_sim::send_key_combination(&[VK_CONTROL.0 as u8, 0x41]) // 0x41 = 'A'
            .map_err(|e| format!("Failed to send Ctrl+A: {:?}", e))?;

        // Small delay to ensure selection completes
        std::thread::sleep(std::time::Duration::from_millis(50));

        // Copy new text to clipboard
        crate::clipboard::set_clipboard(new_text)
            .map_err(|e| format!("Failed to set clipboard: {:?}", e))?;

        println!("✅ New text copied to clipboard");

        // Small delay to ensure clipboard is set
        std::thread::sleep(std::time::Duration::from_millis(50));

        // Simulate Ctrl+V paste
        crate::input_sim::simulate_paste()
            .map_err(|e| format!("Failed to simulate paste: {:?}", e))?;

        println!("✅ Text replaced via clipboard paste fallback");

        Ok(())
    }
}
```

**Verification:**
- [ ] Method signature: `fn replace_via_clipboard_paste(...) -> Result<(), Box<dyn Error>>`
- [ ] Calls `SetFocus()` on element (may fail, that's OK)
- [ ] Uses 100ms delay after focus (longer than other delays)
- [ ] Calls `send_key_combination` for Ctrl+A (requires Step 4)
- [ ] Uses 50ms delays for clipboard operations
- [ ] Calls `crate::clipboard::set_clipboard()`
- [ ] Calls `crate::input_sim::simulate_paste()`
- [ ] Console logs show progress

### Step 4: Add send_key_combination() Helper (45 min)

**File:** `src-tauri/src/input_sim.rs`

**Location:** Add after the existing `simulate_paste()` function

**Current file has:**
```rust
pub fn simulate_paste() -> Result<(), String> {
    // ... existing implementation ...
}
```

**Add this new function:**
```rust
/// Send a keyboard key combination (e.g., Ctrl+A, Ctrl+C)
///
/// # Arguments
/// * `keys` - Array of virtual key codes. First key(s) are modifiers (Ctrl, Alt, Shift), last is the main key.
///
/// # Example
/// ```rust
/// // Ctrl+A
/// send_key_combination(&[VK_CONTROL.0 as u8, 0x41])?;
///
/// // Ctrl+Shift+V
/// send_key_combination(&[VK_CONTROL.0 as u8, VK_SHIFT.0 as u8, 0x56])?;
/// ```
#[cfg(windows)]
pub fn send_key_combination(keys: &[u8]) -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;

    if keys.is_empty() {
        return Err("No keys provided".to_string());
    }

    unsafe {
        let mut inputs: Vec<INPUT> = Vec::new();

        // Press all keys in order (modifiers first, then main key)
        for &key_code in keys {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(key_code as u16),
                        wScan: 0,
                        dwFlags: KEYEVENTF_NONE,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }

        // Release all keys in reverse order
        for &key_code in keys.iter().rev() {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(key_code as u16),
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }

        // Send all inputs at once
        let sent = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);

        if sent as usize != inputs.len() {
            return Err(format!("Failed to send all inputs. Sent: {}/{}", sent, inputs.len()));
        }

        println!("⌨️  Sent key combination: {} keys", keys.len());
        Ok(())
    }
}

// Stub for non-Windows platforms
#[cfg(not(windows))]
pub fn send_key_combination(_keys: &[u8]) -> Result<(), String> {
    Err("Key combination simulation only supported on Windows".to_string())
}
```

**Verification:**
- [ ] Function signature: `pub fn send_key_combination(keys: &[u8]) -> Result<(), String>`
- [ ] Marked with `#[cfg(windows)]` for Windows-only
- [ ] Has stub implementation for non-Windows platforms
- [ ] Presses all keys in order
- [ ] Releases all keys in **reverse** order (important!)
- [ ] Uses `SendInput` API
- [ ] Checks that all inputs were sent successfully
- [ ] Returns error if sending fails

### Step 5: Add set_clipboard() Helper to clipboard.rs (15 min)

**File:** `src-tauri/src/clipboard.rs`

**Location:** Add after the existing `capture_clipboard()` function

**Current file has:**
```rust
#[tauri::command]
pub fn capture_clipboard() -> Result<String, String> {
    // ... existing implementation ...
}
```

**Add this new function:**
```rust
/// Set the clipboard content to the specified text
///
/// This is a helper function (not a Tauri command) used internally
/// for text replacement operations.
#[cfg(windows)]
pub fn set_clipboard(text: &str) -> Result<(), String> {
    clipboard_win::set_clipboard_string(text)
        .map_err(|e| format!("Failed to set clipboard: {:?}", e))
}

// Stub for non-Windows platforms
#[cfg(not(windows))]
pub fn set_clipboard(_text: &str) -> Result<(), String> {
    Err("Clipboard operations only supported on Windows".to_string())
}
```

**Verification:**
- [ ] Function signature: `pub fn set_clipboard(text: &str) -> Result<(), String>`
- [ ] NOT marked with `#[tauri::command]` (helper function, not a command)
- [ ] Marked with `#[cfg(windows)]` for Windows-only
- [ ] Has stub implementation for non-Windows platforms
- [ ] Uses `clipboard_win::set_clipboard_string()`
- [ ] Returns formatted error message

### Step 6: Update Overlay.tsx Replace Button (30 min)

**File:** `src/overlay.tsx`

**Location:** Find the handleReplace function (or similar)

**Current code (approximate):**
```typescript
const handleReplace = async () => {
  try {
    await invoke("restore_clipboard", { text: optimizedText });
    await invoke("simulate_paste");
    await invoke("hide_overlay");
  } catch (err) {
    console.error("Error replacing text:", err);
  }
};
```

**Replace with:**
```typescript
const handleReplace = async () => {
  console.log("🔄 Replace button clicked");

  try {
    // Try to replace via UI Automation first
    try {
      await invoke("replace_focused_field_text", { text: optimizedText });
      console.log("✅ Text replaced via UI Automation");

      // Success - hide overlay
      await invoke("hide_overlay");
      return;
    } catch (uiaError) {
      // UI Automation failed, fall back to clipboard
      console.warn("⚠️  UI Automation replacement failed:", uiaError);
      console.log("ℹ️  Falling back to clipboard paste");
    }

    // Fallback: clipboard paste (original behavior)
    await invoke("restore_clipboard", { text: optimizedText });
    await invoke("simulate_paste");
    await invoke("hide_overlay");

    console.log("✅ Text replaced via clipboard fallback");
  } catch (err) {
    console.error("❌ Error replacing text:", err);
    // Don't hide overlay on error - let user try again
  }
};
```

**Verification:**
- [ ] Function is async
- [ ] Tries `replace_focused_field_text` first
- [ ] Catches UI Automation errors (may fail if element lost focus)
- [ ] Falls back to clipboard paste if UI Automation fails
- [ ] Hides overlay on success
- [ ] Does NOT hide overlay on error (user can retry)
- [ ] Console logs show which method succeeded

## Build Verification Checklist

### Backend Build Check
- [ ] Run `cargo check` from `src-tauri/` directory
- [ ] No compilation errors
- [ ] Check that `set_clipboard()` compiles
- [ ] Check that `send_key_combination()` compiles
- [ ] Verify all three replacement methods compile

### Frontend Build Check
- [ ] Run `npm run build` from project root
- [ ] No TypeScript compilation errors
- [ ] Verify `overlay.tsx` compiles

### Expected Warnings (OK to ignore):
- Unused import warnings
- Unused variable warnings
- Sleep time warnings

### Common Compilation Errors & Fixes:

**Error: "cannot find function `set_clipboard` in module `clipboard`"**
- Fix: Verify `pub fn set_clipboard()` was added to `clipboard.rs`
- Fix: Check it's marked `pub` (not private)

**Error: "cannot find function `send_key_combination` in module `input_sim`"**
- Fix: Verify `pub fn send_key_combination()` was added to `input_sim.rs`
- Fix: Check it's marked `pub`

**Error: "`BSTR` not found in this scope"**
- Fix: Verify imports at top of `accessibility_win.rs`:
  ```rust
  use windows::core::*;
  ```

**Error: "no method named `CurrentIsReadOnly` found"**
- Fix: Check that `value_pattern` type is `IUIAutomationValuePattern`
- Fix: Verify Windows version supports this method (Windows 7+)

## Testing Checklist

### Test 1: Notepad Direct Replacement (ValuePattern)
- [ ] Open Notepad
- [ ] Type: "this is a test"
- [ ] Press hotkey
- [ ] Click floating icon
- [ ] Wait for LLM optimization
- [ ] Click "Replace" button

**Expected Behavior:**
- Text in Notepad changes automatically to optimized version
- NO manual Ctrl+V needed
- Overlay disappears

**Expected Console Output:**
```
✅ Focused field detected
🔄 Attempting to replace text with XX chars
✅ Text replaced via ValuePattern.SetValue()
✅ Text replaced via UI Automation
```

### Test 2: VSCode TextPattern Replacement
- [ ] Open VSCode
- [ ] Type: "hello world"
- [ ] Press hotkey
- [ ] Click floating icon
- [ ] Wait for LLM optimization
- [ ] Click "Replace"

**Expected Behavior:**
- Text in VSCode changes automatically
- Uses TextPattern.Select() + paste method

**Expected Console Output:**
```
🔄 Attempting to replace text with XX chars
ℹ️  ValuePattern not available, trying TextPattern
✅ TextPattern available
✅ Got DocumentRange
✅ Text selected via TextPattern
✅ New text copied to clipboard
✅ Text replaced via TextPattern.Select() + paste
✅ Text replaced via UI Automation
```

### Test 3: Read-Only Field Handling
- [ ] Open Notepad
- [ ] Type text
- [ ] Open File → Properties to make file read-only (or use a read-only control)
- [ ] Try to replace text

**Expected Behavior:**
- Error message shown
- Text is NOT replaced
- Console shows read-only warning

**Expected Console Output:**
```
✅ ValuePattern available
⚠️  ValuePattern available but element is read-only
❌ Error replacing text: Cannot replace text: element is read-only
```

### Test 4: Chrome Address Bar
- [ ] Open Chrome
- [ ] Click address bar
- [ ] Type: "test query"
- [ ] Press hotkey → click icon
- [ ] Wait for optimization
- [ ] Click "Replace"

**Expected Behavior:**
- Address bar text updates via ValuePattern.SetValue()
- Fast replacement (< 100ms)

### Test 5: Fallback to Clipboard (Element Lost Focus)
- [ ] Open Notepad
- [ ] Type text
- [ ] Press hotkey → click icon
- [ ] While overlay is showing, **click somewhere else** (desktop, another app)
- [ ] Click "Replace" in overlay

**Expected Behavior:**
- UI Automation fails (element lost focus)
- Automatically falls back to clipboard paste
- Text is still copied to clipboard
- User can manually paste

**Expected Console Output:**
```
🔄 Replace button clicked
🔄 Attempting to replace text with XX chars
⚠️  No focused element cached
⚠️  UI Automation replacement failed: No focused element cached
ℹ️  Falling back to clipboard paste
✅ Text replaced via clipboard fallback
```

### Test 6: Multi-Line Text
- [ ] Open VSCode
- [ ] Type 5 lines:
  ```
  line one
  line two
  line three
  line four
  line five
  ```
- [ ] Press hotkey → click icon
- [ ] Wait for optimization
- [ ] Click "Replace"

**Expected Behavior:**
- All lines are replaced correctly
- Formatting preserved
- No text corruption

### Test 7: Special Characters
- [ ] Open Notepad
- [ ] Type: `"quotes" & <symbols> and 'apostrophes'`
- [ ] Press hotkey → complete workflow
- [ ] Click "Replace"

**Expected Behavior:**
- Special characters are handled correctly
- No escaping issues
- BSTR conversion works properly

## Success Criteria

### Must Pass (Blocking):
- [ ] Code compiles without errors (frontend + backend)
- [ ] App starts without crashing
- [ ] Notepad replacement works via ValuePattern
- [ ] VSCode replacement works via TextPattern
- [ ] Read-only fields are rejected (not replaced)
- [ ] Fallback to clipboard works when UI Automation fails
- [ ] No data corruption with multi-line text
- [ ] Special characters handled correctly

### Should Pass (Important):
- [ ] Chrome replacement works
- [ ] Fast replacement (< 200ms for simple fields)
- [ ] Console logs show which method succeeded
- [ ] Errors are caught and logged gracefully
- [ ] Overlay stays visible on error (user can retry)

### Nice to Have (Optional):
- [ ] Replacement feels instant (< 100ms)
- [ ] No visible selection flash during TextPattern replacement
- [ ] Graceful degradation across all applications

## Rollback Plan

If Sprint 3 fails:

1. **Restore accessibility_win.rs:**
   ```bash
   git checkout src-tauri/src/accessibility_win.rs
   ```

2. **Restore input_sim.rs:**
   ```bash
   git checkout src-tauri/src/input_sim.rs
   ```

3. **Restore clipboard.rs:**
   ```bash
   git checkout src-tauri/src/clipboard.rs
   ```

4. **Restore overlay.tsx:**
   ```bash
   git checkout src/overlay.tsx
   ```

5. **Verify clipboard workflow still works:**
   - Run `cargo check`
   - Run `npm run build`
   - Run `npm run tauri dev`
   - Test clipboard paste manually

## Next Steps After Success

When all tests pass:
1. Mark Sprint 3 as complete
2. Update todo list
3. Commit changes: `git commit -m "Sprint 3: Direct text replacement via UI Automation"`
4. Proceed to Sprint 4 (End-to-End Integration & Polish)

## Common Pitfalls to Avoid

❌ **Don't:**
- Remove clipboard fallback (always needed as backup)
- Skip the `CurrentIsReadOnly()` check (causes errors)
- Use too-short delays (clipboard/focus operations need time)
- Release keys in same order as press (must be reverse!)
- Forget `.0` suffix on pattern IDs
- Remove error logging (critical for debugging)

✅ **Do:**
- Keep all three replacement methods (ValuePattern, TextPattern, clipboard)
- Check read-only status before attempting replacement
- Use appropriate delays: 50ms for clipboard, 100ms for focus
- Release keys in reverse order in `send_key_combination()`
- Use comprehensive error logging
- Test with multiple applications
- Preserve formatting in multi-line text

## File Reference

**Files being modified:**
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\promptimus\src-tauri\src\accessibility_win.rs` (3 new methods: replace_text_in_focused_field, replace_via_textpattern, replace_via_clipboard_paste)
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\promptimus\src-tauri\src\input_sim.rs` (new send_key_combination function)
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\promptimus\src-tauri\src\clipboard.rs` (new set_clipboard helper)
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\promptimus\src\overlay.tsx` (modified handleReplace function)

**Files to verify but NOT modify:**
- `src-tauri/src/lib.rs` (replace_focused_field_text command already exists)
- `src/App.tsx` (hotkey handler already complete from Sprint 2)
- `src/floating-icon.tsx` (click handler already complete from Sprint 2)

**Expected line changes:**
- accessibility_win.rs: ~150 lines added (3 new methods)
- input_sim.rs: ~70 lines added (send_key_combination)
- clipboard.rs: ~10 lines added (set_clipboard)
- overlay.tsx: ~20 lines modified (handleReplace)

**Total new code:** ~250 lines
