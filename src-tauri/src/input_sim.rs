#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    VK_CONTROL, VK_V,
};

#[cfg(windows)]
#[tauri::command]
pub fn simulate_paste() -> Result<(), String> {
    unsafe {
        let inputs: [INPUT; 4] = [
            // Ctrl key down
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_CONTROL,
                        wScan: 0,
                        dwFlags: KEYBD_EVENT_FLAGS(0),
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            // V key down
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_V,
                        wScan: 0,
                        dwFlags: KEYBD_EVENT_FLAGS(0),
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            // V key up
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_V,
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
            // Ctrl key up
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_CONTROL,
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            },
        ];

        // Send Ctrl down
        let sent = SendInput(&inputs[0..1], std::mem::size_of::<INPUT>() as i32);
        if sent != 1 {
            return Err("Failed to send Ctrl key down".to_string());
        }
        std::thread::sleep(std::time::Duration::from_millis(10));

        // Send V down
        let sent = SendInput(&inputs[1..2], std::mem::size_of::<INPUT>() as i32);
        if sent != 1 {
            return Err("Failed to send V key down".to_string());
        }
        std::thread::sleep(std::time::Duration::from_millis(10));

        // Send V up
        let sent = SendInput(&inputs[2..3], std::mem::size_of::<INPUT>() as i32);
        if sent != 1 {
            return Err("Failed to send V key up".to_string());
        }
        std::thread::sleep(std::time::Duration::from_millis(10));

        // Send Ctrl up
        let sent = SendInput(&inputs[3..4], std::mem::size_of::<INPUT>() as i32);
        if sent != 1 {
            return Err("Failed to send Ctrl key up".to_string());
        }

        Ok(())
    }
}

/// Send a keyboard key combination (e.g., Ctrl+A for select all)
/// Keys are pressed in order, released in REVERSE order to prevent stuck modifiers
///
/// Example: send_key_combination(&[VK_CONTROL.0 as u8, 0x41]) for Ctrl+A
#[cfg(windows)]
pub fn send_key_combination(keys: &[u8]) -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use std::mem::size_of;

    unsafe {
        if keys.is_empty() {
            return Err("No keys provided".to_string());
        }

        let mut inputs = Vec::new();

        // Press keys in order
        for &key in keys {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(key as u16),
                        wScan: 0,
                        dwFlags: KEYBD_EVENT_FLAGS(0), // Key down
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }

        // Release keys in REVERSE order (CRITICAL to prevent stuck modifiers)
        for &key in keys.iter().rev() {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(key as u16),
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYUP, // Key up
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }

        // Send all inputs at once
        let sent = SendInput(&inputs, size_of::<INPUT>() as i32);
        if sent as usize != inputs.len() {
            return Err(format!("Failed to send key combination: {}/{} sent", sent, inputs.len()));
        }

        Ok(())
    }
}

#[cfg(not(windows))]
pub fn send_key_combination(_keys: &[u8]) -> Result<(), String> {
    Err("send_key_combination is only available on Windows".to_string())
}

#[cfg(not(windows))]
#[tauri::command]
pub fn simulate_paste() -> Result<(), String> {
    Err("simulate_paste is only available on Windows".to_string())
}
