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

#[cfg(not(windows))]
#[tauri::command]
pub fn simulate_paste() -> Result<(), String> {
    Err("simulate_paste is only available on Windows".to_string())
}
