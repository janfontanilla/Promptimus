# Sprint 1: Foundation - Implementation Checklist

## Goal
Get Windows UI Automation COM interface working with console logging verification.

## Pre-Implementation Checklist

- [ ] Read current `src-tauri/src/accessibility_win.rs` file
- [ ] Verify `src-tauri/Cargo.toml` has Windows dependencies configured
- [ ] Check `src-tauri/src/lib.rs` for COM initialization (line ~373-382)
- [ ] Confirm `get_focused_field_info` command exists in lib.rs

## Implementation Steps

### Step 1: Update accessibility_win.rs Structure (30 min)

**File:** `src-tauri/src/accessibility_win.rs`

**Actions:**
1. [ ] Add imports at top of file:
```rust
use std::error::Error;
use windows::{
    core::*,
    Win32::System::Com::*,
    Win32::UI::Accessibility::*,
    Win32::Foundation::*,
};
```

2. [ ] Keep existing `Rect` struct (lines 15-22) - DO NOT MODIFY
3. [ ] Keep existing `FocusedField` struct (lines 24-30) - DO NOT MODIFY

4. [ ] Replace `AccessibilityMonitor` struct:
```rust
pub struct AccessibilityMonitor {
    automation: IUIAutomation,
    focused_element_cache: Option<IUIAutomationElement>,
}
```

5. [ ] Add thread safety markers at end of file:
```rust
unsafe impl Send for AccessibilityMonitor {}
unsafe impl Sync for AccessibilityMonitor {}
```

### Step 2: Implement new() Method (30 min)

**Replace the existing `new()` method with:**

```rust
pub fn new() -> Result<Self, Box<dyn Error>> {
    unsafe {
        // Create IUIAutomation instance
        let automation: IUIAutomation = CoCreateInstance(
            &CUIAutomation,
            None,
            CLSCTX_INPROC_SERVER,
        ).map_err(|e| format!("Failed to create IUIAutomation: {:?}", e))?;

        println!("✅ Windows UI Automation initialized successfully");
        println!("ℹ️  Accessibility features enabled - can detect focused text fields");

        Ok(AccessibilityMonitor {
            automation,
            focused_element_cache: None,
        })
    }
}
```

**Verification:**
- [ ] Method signature matches: `pub fn new() -> Result<Self, Box<dyn Error>>`
- [ ] Uses `CoCreateInstance` with `&CUIAutomation`
- [ ] Returns `AccessibilityMonitor` struct with two fields
- [ ] Prints success messages (not warning messages)

### Step 3: Implement update_focused_field() Method (45 min)

**Replace the existing method with:**

```rust
pub fn update_focused_field(&mut self) -> Result<Option<FocusedField>, Box<dyn Error>> {
    unsafe {
        // Get the currently focused element
        let focused_element = match self.automation.GetFocusedElement() {
            Ok(elem) => elem,
            Err(e) => {
                println!("⚠️  Could not get focused element: {:?}", e);
                return Ok(None);
            }
        };

        // Get control type to check if it's a text field
        let control_type = match self.get_control_type(&focused_element) {
            Ok(ct) => ct,
            Err(e) => {
                println!("⚠️  Could not get control type: {:?}", e);
                return Ok(None);
            }
        };

        // Check if it's a text-editable control
        // UIA_EditControlTypeId = 50004 (text boxes, input fields)
        // UIA_DocumentControlTypeId = 50030 (rich text editors like VSCode, Word)
        if !matches!(control_type, 50004 | 50030) {
            // Not a text field, return None
            return Ok(None);
        }

        println!("✅ Focused element is a text field (type: {})", control_type);

        // Extract text content
        let text = self.get_element_text(&focused_element)?;
        println!("📝 Extracted text ({} chars)", text.len());

        // Get bounding rectangle for icon positioning
        let bounds = self.get_element_bounds(&focused_element)?;
        println!("📐 Element bounds: left={}, top={}, right={}, bottom={}",
            bounds.left, bounds.top, bounds.right, bounds.bottom);

        // Determine element type name
        let element_type = match control_type {
            50004 => "Edit",
            50030 => "Document",
            _ => "Unknown",
        };

        // Cache the element for later use (text replacement)
        self.focused_element_cache = Some(focused_element);

        Ok(Some(FocusedField {
            text,
            bounds,
            element_type: element_type.to_string(),
        }))
    }
}
```

**Verification:**
- [ ] Method signature: `pub fn update_focused_field(&mut self) -> Result<Option<FocusedField>, Box<dyn Error>>`
- [ ] Note: Changed from `&self` to `&mut self` (important!)
- [ ] Uses `GetFocusedElement()` not `GetFocus()` or similar
- [ ] Checks control type against 50004 and 50030 specifically
- [ ] Calls helper methods: `get_control_type()`, `get_element_text()`, `get_element_bounds()`
- [ ] Prints console messages for debugging

### Step 4: Implement Helper Methods (60 min)

**Add these helper methods to the impl block:**

**4A. get_control_type() - 15 min**
```rust
fn get_control_type(&self, element: &IUIAutomationElement) -> Result<i32, Box<dyn Error>> {
    unsafe {
        let control_type_id = element.CurrentControlType()
            .map_err(|e| format!("Failed to get control type: {:?}", e))?;
        Ok(control_type_id.0)
    }
}
```

- [ ] Returns `i32` not `ControlType` enum
- [ ] Uses `.0` to unwrap the type ID from struct

**4B. get_element_text() - 30 min**
```rust
fn get_element_text(&self, element: &IUIAutomationElement) -> Result<String, Box<dyn Error>> {
    unsafe {
        // Try ValuePattern first (simple text fields)
        match element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId.0) {
            Ok(value_pattern) => {
                match value_pattern.CurrentValue() {
                    Ok(value) => {
                        let text = value.to_string();
                        if !text.is_empty() {
                            println!("✅ Extracted text via ValuePattern");
                            return Ok(text);
                        }
                    }
                    Err(e) => println!("⚠️  ValuePattern.CurrentValue failed: {:?}", e),
                }
            }
            Err(_) => {
                // ValuePattern not supported, try next method
            }
        }

        // Try TextPattern (rich text controls)
        match element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId.0) {
            Ok(text_pattern) => {
                match text_pattern.DocumentRange() {
                    Ok(text_range) => {
                        match text_range.GetText(-1) {
                            Ok(bstr) => {
                                let text = bstr.to_string();
                                println!("✅ Extracted text via TextPattern");
                                return Ok(text);
                            }
                            Err(e) => println!("⚠️  TextRange.GetText failed: {:?}", e),
                        }
                    }
                    Err(e) => println!("⚠️  TextPattern.DocumentRange failed: {:?}", e),
                }
            }
            Err(_) => {
                // TextPattern not supported, try next method
            }
        }

        // Last resort: try Name property (works for some controls)
        match element.CurrentName() {
            Ok(name) => {
                let text = name.to_string();
                if !text.is_empty() {
                    println!("✅ Extracted text via Name property (fallback)");
                    return Ok(text);
                }
            }
            Err(e) => println!("⚠️  CurrentName failed: {:?}", e),
        }

        // No text found - return empty string
        println!("ℹ️  No text content found in element (empty field)");
        Ok(String::new())
    }
}
```

- [ ] Uses `UIA_ValuePatternId.0` not just `UIA_ValuePatternId`
- [ ] Uses `UIA_TextPatternId.0` not just `UIA_TextPatternId`
- [ ] Tries three methods in order: ValuePattern → TextPattern → Name
- [ ] Returns empty string (not error) if no text found
- [ ] Uses `GetText(-1)` for TextPattern (means "get all text")

**4C. get_element_bounds() - 15 min**
```rust
fn get_element_bounds(&self, element: &IUIAutomationElement) -> Result<Rect, Box<dyn Error>> {
    unsafe {
        let mut rect = RECT::default();
        element.get_CurrentBoundingRectangle(&mut rect)
            .map_err(|e| format!("Failed to get bounding rectangle: {:?}", e))?;

        Ok(Rect {
            left: rect.left as f64,
            top: rect.top as f64,
            right: rect.right as f64,
            bottom: rect.bottom as f64,
        })
    }
}
```

- [ ] Uses `get_CurrentBoundingRectangle()` not `GetBoundingRectangle()`
- [ ] Converts `i32` to `f64` for all coordinates
- [ ] Returns existing `Rect` struct (defined at top of file)

### Step 5: Keep Stub for replace_text_in_focused_field() (5 min)

**Keep this method as-is (Sprint 3 will implement it):**

```rust
pub fn replace_text_in_focused_field(&mut self, _text: &str) -> Result<(), Box<dyn Error>> {
    Err("Text replacement not yet implemented (Sprint 3). Use clipboard paste for now.".into())
}
```

- [ ] Method signature: `&mut self` not `&self`
- [ ] Returns error (not `Ok(())`)
- [ ] Error message mentions "Sprint 3"

## Build Verification Checklist

### Compile Check
- [ ] Run `cargo check` from `src-tauri/` directory
- [ ] No compilation errors
- [ ] Warnings are OK (unused variables, etc.)

### Expected Warnings (OK to ignore):
- Unused import warnings
- Unused variable warnings
- Dead code warnings

### Common Compilation Errors & Fixes:

**Error: "cannot find value `CUIAutomation`"**
- Fix: Add to Cargo.toml under `[target.'cfg(windows)'.dependencies]`:
  ```toml
  windows = { version = "0.58", features = ["Win32_UI_Accessibility", "Win32_System_Com", "Win32_Foundation"] }
  ```

**Error: "method `GetFocusedElement` not found"**
- Fix: Check that `automation` field type is `IUIAutomation` (not a different type)

**Error: "`AccessibilityMonitor` cannot be sent between threads safely"**
- Fix: Add `unsafe impl Send` and `unsafe impl Sync` at end of file

**Error: "expected `&self`, found `&mut self`"**
- Fix: Change method signature to use `&mut self` (this is correct)

## Testing Checklist

### Test 1: App Starts Without Crash
- [ ] Run `npm run tauri dev`
- [ ] App window opens
- [ ] No immediate crash
- [ ] Check console for startup messages

**Expected Console Output:**
```
✅ Windows UI Automation initialized successfully
ℹ️  Accessibility features enabled - can detect focused text fields
```

**NOT:**
```
⚠️  Accessibility monitor created (stub - not functional)
```

### Test 2: Notepad Detection (Simplest Test)
- [ ] Open Notepad
- [ ] Type: "test123"
- [ ] Leave cursor in Notepad
- [ ] Press hotkey (Ctrl+Shift+P or your configured hotkey)

**Expected Console Output:**
```
✅ Focused element is a text field (type: 50004)
✅ Extracted text via ValuePattern
📝 Extracted text (7 chars)
📐 Element bounds: left=XXX, top=XXX, right=XXX, bottom=XXX
```

### Test 3: VSCode Detection (Rich Text)
- [ ] Open VSCode
- [ ] Open a file or new document
- [ ] Type: "hello world"
- [ ] Press hotkey

**Expected Console Output:**
```
✅ Focused element is a text field (type: 50030)
✅ Extracted text via TextPattern
📝 Extracted text (11 chars)
📐 Element bounds: left=XXX, top=XXX, right=XXX, bottom=XXX
```

### Test 4: Chrome Address Bar
- [ ] Open Chrome
- [ ] Click address bar
- [ ] Type: "test"
- [ ] Press hotkey

**Expected Console Output:**
```
✅ Focused element is a text field (type: 50004)
✅ Extracted text via ValuePattern
📝 Extracted text (4 chars)
📐 Element bounds: left=XXX, top=XXX, right=XXX, bottom=XXX
```

### Test 5: Non-Text Field (Desktop)
- [ ] Click Windows desktop
- [ ] Press hotkey

**Expected Behavior:**
- No "Focused element is a text field" message
- App continues to work (no crash)
- May see "Could not get focused element" message (OK)
- Clipboard workflow should still work

### Test 6: Empty Text Field
- [ ] Open Notepad
- [ ] Leave it empty
- [ ] Press hotkey

**Expected Console Output:**
```
✅ Focused element is a text field (type: 50004)
✅ Extracted text via ValuePattern (or Name property)
📝 Extracted text (0 chars)
📐 Element bounds: left=XXX, top=XXX, right=XXX, bottom=XXX
```

## Success Criteria

### Must Pass (Blocking):
- [ ] Code compiles without errors
- [ ] App starts without crashing
- [ ] Console shows new success messages (not stub warnings)
- [ ] Notepad detection works (type 50004, text extracted)
- [ ] Text character count is correct
- [ ] Bounding box shows real coordinates (not 0,0,0,0)

### Should Pass (Important):
- [ ] VSCode detection works (type 50030)
- [ ] Chrome detection works (type 50004)
- [ ] Empty fields don't crash (return 0 chars)
- [ ] Non-text fields don't crash (return None)

### Nice to Have (Optional):
- [ ] TextPattern used for VSCode
- [ ] ValuePattern used for Notepad/Chrome
- [ ] Console messages are clear and helpful

## Rollback Plan

If Sprint 1 fails:

1. **Restore stub implementation:**
   ```bash
   git checkout src-tauri/src/accessibility_win.rs
   ```

2. **Or manually restore stub:**
   - Copy the stub version from CLAUDE.md "Known Limitations" section
   - Paste into accessibility_win.rs

3. **Verify app still works:**
   - Run `cargo check`
   - Run `npm run tauri dev`
   - Test clipboard workflow

## Next Steps After Success

When all tests pass:
1. Mark Sprint 1 as complete
2. Update todo list
3. Commit changes: `git commit -m "Sprint 1: Implement Windows UI Automation foundation"`
4. Proceed to Sprint 2 (Frontend Integration)

## Common Pitfalls to Avoid

❌ **Don't:**
- Change method signature of `update_focused_field()` back to `&self` (needs `&mut self`)
- Remove the `.0` from `UIA_ValuePatternId.0` and `UIA_TextPatternId.0`
- Use `GetBoundingRectangle()` instead of `get_CurrentBoundingRectangle()`
- Return error instead of empty string in `get_element_text()`
- Forget the `unsafe impl Send/Sync` at the end

✅ **Do:**
- Keep all println!() statements for debugging
- Use exact control type IDs: 50004 and 50030
- Handle all errors gracefully (return None or empty string)
- Test with multiple applications (Notepad, VSCode, Chrome)
- Check console output carefully

## File Reference

**Primary file being modified:**
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\src-tauri\src\accessibility_win.rs`

**Files to verify but NOT modify:**
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\src-tauri\src\lib.rs` (check COM init exists)
- `C:\Users\janfo\OneDrive\Desktop\Promptimus\src-tauri\Cargo.toml` (check dependencies)

**Expected final line count:**
- accessibility_win.rs: ~235 lines (was 66 lines)
