//! Windows UI Automation accessibility module
//!
//! This module provides Windows UI Automation integration for detecting focused text fields,
//! extracting text content, and replacing text directly in UI elements.
//!
//! Architecture:
//! - Uses Windows COM IUIAutomation interface
//! - Supports both ValuePattern (simple inputs) and TextPattern (rich text)
//! - Thread-safe via proper COM initialization (COINIT_MULTITHREADED)
//! - Graceful fallback to clipboard workflow if accessibility fails

use std::error::Error;
use windows::{
    Win32::System::Com::*,
    Win32::UI::Accessibility::*,
    Win32::Foundation::*,
    Win32::System::Threading::*,
};

// Use std::result::Result to avoid conflict with windows::core::Result
type StdResult<T, E> = std::result::Result<T, E>;

/// Represents a rectangle (text field bounds) in screen coordinates
#[derive(Debug, Clone, serde::Serialize)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// Represents a focused text field with content and position
#[derive(Debug, Clone, serde::Serialize)]
pub struct FocusedField {
    pub text: String,
    pub bounds: Rect,
    pub element_type: String,
}

/// Monitors focused UI elements using Windows UI Automation
///
/// This struct wraps the IUIAutomation COM interface and provides safe Rust APIs
/// for detecting text fields, extracting content, and replacing text.
pub struct AccessibilityMonitor {
    automation: IUIAutomation,
    focused_element_cache: Option<IUIAutomationElement>,
}

impl AccessibilityMonitor {
    /// Create a new accessibility monitor
    ///
    /// Initializes the Windows UI Automation COM interface.
    /// Requires COM to be initialized with COINIT_MULTITHREADED (done in lib.rs).
    pub fn new() -> StdResult<Self, Box<dyn Error>> {
        unsafe {
            // Create IUIAutomation instance
            let automation: IUIAutomation = CoCreateInstance(
                &CUIAutomation,
                None,
                CLSCTX_INPROC_SERVER,
            ).map_err(|e| Box::new(e) as Box<dyn Error>)?;

            println!("✅ Windows UI Automation initialized successfully");
            println!("ℹ️  Accessibility features enabled - can detect focused text fields");

            Ok(AccessibilityMonitor {
                automation,
                focused_element_cache: None,
            })
        }
    }

    /// Update information about the currently focused field
    ///
    /// Returns FocusedField if a text-editable control is focused, None otherwise.
    /// Supports Edit controls (simple text boxes) and Document controls (rich text).
    pub fn update_focused_field(&mut self) -> StdResult<Option<FocusedField>, Box<dyn Error>> {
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

    /// Replace text in the currently focused field
    ///
    /// Uses a three-tier fallback strategy:
    /// 1. ValuePattern - Direct SetValue() API (fastest, simple inputs)
    /// 2. TextPattern - Select + clipboard paste (rich text editors)
    /// 3. Clipboard paste - Ctrl+A + clipboard + Ctrl+V (universal fallback)
    pub fn replace_text_in_focused_field(&mut self, new_text: &str) -> StdResult<(), Box<dyn Error>> {
        unsafe {
            // Get cached element (must call update_focused_field() first)
            let element = self.focused_element_cache.as_ref()
                .ok_or("No focused element cached. Call update_focused_field() first.")?;

            println!("🔄 Attempting text replacement with {} chars", new_text.len());

            // Tier 1: Try ValuePattern (fastest, simple inputs like Notepad, Chrome)
            match element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
                Ok(value_pattern) => {
                    let bstr_value = windows::core::BSTR::from(new_text);
                    match value_pattern.SetValue(&bstr_value) {
                        Ok(_) => {
                            println!("✅ Replaced text via ValuePattern (Tier 1)");
                            return Ok(());
                        }
                        Err(e) => {
                            println!("⚠️  ValuePattern.SetValue failed: {:?}", e);
                            println!("ℹ️  Falling through to TextPattern (Tier 2)");
                            // Fall through to next method
                        }
                    }
                }
                Err(_) => {
                    println!("ℹ️  ValuePattern not supported, trying TextPattern (Tier 2)");
                }
            }

            // Tier 2: Try TextPattern (rich text controls like VSCode, Word)
            match self.replace_via_textpattern(element, new_text) {
                Ok(_) => return Ok(()),
                Err(e) => {
                    println!("⚠️  TextPattern replacement failed: {:?}", e);
                    println!("ℹ️  Falling through to clipboard paste (Tier 3)");
                    // Fall through to final fallback
                }
            }

            // Tier 3: Clipboard paste fallback (universal, works with any control)
            println!("ℹ️  Using clipboard paste fallback (Tier 3)");
            self.replace_via_clipboard_paste(element, new_text)
        }
    }

    /// Get the control type ID of a UI element
    fn get_control_type(&self, element: &IUIAutomationElement) -> StdResult<i32, Box<dyn Error>> {
        unsafe {
            let control_type_id = element.CurrentControlType()
                .map_err(|e| Box::new(e) as Box<dyn Error>)?;
            Ok(control_type_id.0)
        }
    }

    /// Extract text content from a UI element
    ///
    /// Tries multiple patterns in order:
    /// 1. ValuePattern - for simple text inputs (HTML input, WinForms TextBox)
    /// 2. TextPattern - for rich text controls (VSCode, Word, contentEditable)
    /// 3. Name property - fallback for some controls
    fn get_element_text(&self, element: &IUIAutomationElement) -> StdResult<String, Box<dyn Error>> {
        unsafe {
            // Try ValuePattern first (simple text fields)
            match element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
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
            match element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) {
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

    /// Get the bounding rectangle of a UI element in screen coordinates
    fn get_element_bounds(&self, element: &IUIAutomationElement) -> StdResult<Rect, Box<dyn Error>> {
        unsafe {
            let rect = element.CurrentBoundingRectangle()
                .map_err(|e| Box::new(e) as Box<dyn Error>)?;

            Ok(Rect {
                left: rect.left as f64,
                top: rect.top as f64,
                right: rect.right as f64,
                bottom: rect.bottom as f64,
            })
        }
    }

    /// Get the process name of the application owning the focused element
    ///
    /// This is used for security blocklist checks to prevent optimizing text
    /// in password managers, banking apps, etc.
    pub fn get_focused_process_name(&self) -> StdResult<String, Box<dyn Error>> {
        unsafe {
            // Get the currently focused element
            let focused_element = self.automation.GetFocusedElement()
                .map_err(|e| Box::new(e) as Box<dyn Error>)?;

            // Get the process ID
            let process_id = focused_element.CurrentProcessId()
                .map_err(|e| Box::new(e) as Box<dyn Error>)?;

            println!("ℹ️  Focused element process ID: {}", process_id);

            // Get process name from PID using Windows API
            let process_handle = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION,
                false,
                process_id as u32,
            ).map_err(|e| Box::new(e) as Box<dyn Error>)?;

            let mut exe_path: Vec<u16> = vec![0; 260]; // MAX_PATH
            let mut size = exe_path.len() as u32;

            QueryFullProcessImageNameW(
                process_handle,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(exe_path.as_mut_ptr()),
                &mut size,
            ).map_err(|e| Box::new(e) as Box<dyn Error>)?;

            let _ = CloseHandle(process_handle);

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

    /// Replace text using TextPattern (for rich text controls like VSCode, Word)
    ///
    /// This method selects all text in the document, then uses clipboard+paste to replace it.
    /// Works with Document controls (type 50030) that support TextPattern.
    fn replace_via_textpattern(&self, element: &IUIAutomationElement, new_text: &str) -> StdResult<(), Box<dyn Error>> {
        unsafe {
            // Get TextPattern
            let text_pattern = element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                .map_err(|e| Box::new(e) as Box<dyn Error>)?;

            // Get document range (entire text content)
            let doc_range = text_pattern.DocumentRange()
                .map_err(|e| Box::new(e) as Box<dyn Error>)?;

            // Select all text in the document
            doc_range.Select()
                .map_err(|e| Box::new(e) as Box<dyn Error>)?;

            // Wait for selection to complete (timing-sensitive)
            std::thread::sleep(std::time::Duration::from_millis(50));

            // Set clipboard with new text
            crate::clipboard::set_clipboard_internal(new_text)
                .map_err(|e| Box::new(std::io::Error::new(std::io::ErrorKind::Other, e)) as Box<dyn Error>)?;

            // Wait for clipboard operation to complete
            std::thread::sleep(std::time::Duration::from_millis(50));

            // Simulate Ctrl+V to paste
            crate::input_sim::simulate_paste()
                .map_err(|e| Box::new(std::io::Error::new(std::io::ErrorKind::Other, e)) as Box<dyn Error>)?;

            println!("✅ Replaced text via TextPattern");
            Ok(())
        }
    }

    /// Replace text via clipboard paste fallback (universal method)
    ///
    /// This method works with any focusable control by:
    /// 1. Setting focus to the element
    /// 2. Selecting all with Ctrl+A
    /// 3. Copying new text to clipboard
    /// 4. Pasting with Ctrl+V
    fn replace_via_clipboard_paste(&self, element: &IUIAutomationElement, new_text: &str) -> StdResult<(), Box<dyn Error>> {
        unsafe {
            // Try to set focus (may fail if element not focusable, continue anyway)
            if let Err(e) = element.SetFocus() {
                println!("⚠️  SetFocus failed (continuing): {:?}", e);
            }

            // Wait for focus to settle (longer delay than other operations)
            std::thread::sleep(std::time::Duration::from_millis(100));

            // Select all text with Ctrl+A
            use windows::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL;
            crate::input_sim::send_key_combination(&[VK_CONTROL.0 as u8, 0x41])
                .map_err(|e| Box::new(std::io::Error::new(std::io::ErrorKind::Other, e)) as Box<dyn Error>)?;

            // Wait for selection
            std::thread::sleep(std::time::Duration::from_millis(50));

            // Set clipboard with new text
            crate::clipboard::set_clipboard_internal(new_text)
                .map_err(|e| Box::new(std::io::Error::new(std::io::ErrorKind::Other, e)) as Box<dyn Error>)?;

            // Wait for clipboard operation
            std::thread::sleep(std::time::Duration::from_millis(50));

            // Paste with Ctrl+V
            crate::input_sim::simulate_paste()
                .map_err(|e| Box::new(std::io::Error::new(std::io::ErrorKind::Other, e)) as Box<dyn Error>)?;

            println!("✅ Replaced text via clipboard paste fallback");
            Ok(())
        }
    }
}

// Ensure AccessibilityMonitor is Send + Sync for use in Arc<Mutex<>>
// SAFETY: IUIAutomation is thread-safe when initialized with COINIT_MULTITHREADED
unsafe impl Send for AccessibilityMonitor {}
unsafe impl Sync for AccessibilityMonitor {}
