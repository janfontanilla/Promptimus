import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./FirstRunDialog.css";

interface FirstRunDialogProps {
  onComplete: () => void;
}

const HOTKEY_PRESETS = [
  { label: "Ctrl + Shift + P (Default)", value: "CommandOrControl+Shift+P", description: "Classic command palette shortcut" },
  { label: "Ctrl + Shift + O", value: "CommandOrControl+Shift+O", description: "Alternative shortcut" },
  { label: "Ctrl + Shift + L", value: "CommandOrControl+Shift+L", description: "Alternative shortcut" },
  { label: "Ctrl + Alt + P", value: "CommandOrControl+Alt+P", description: "Alternative shortcut" },
  { label: "Ctrl + Alt + Space", value: "CommandOrControl+Alt+Space", description: "Alternative shortcut" },
];

export function FirstRunDialog({ onComplete }: FirstRunDialogProps) {
  const [selectedHotkey, setSelectedHotkey] = useState(HOTKEY_PRESETS[0].value);
  const [isCustom, setIsCustom] = useState(false);
  const [customHotkey, setCustomHotkey] = useState("");
  const [error, setError] = useState("");
  const [isRecording, setIsRecording] = useState(false);

  const handleSetHotkey = async () => {
    const hotkey = isCustom ? customHotkey : selectedHotkey;

    if (!hotkey.trim()) {
      setError("Please select or enter a hotkey");
      return;
    }

    try {
      await invoke("set_hotkey", { hotkeyStr: hotkey });
      onComplete();
    } catch (err) {
      setError(String(err));
    }
  };

  const handleRecordHotkey = () => {
    setIsRecording(true);
    setError("");

    const handleKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();

      const modifiers = [];
      if (e.ctrlKey || e.metaKey) modifiers.push("CommandOrControl");
      if (e.shiftKey) modifiers.push("Shift");
      if (e.altKey) modifiers.push("Alt");

      // Only allow modifier + key combinations
      if (modifiers.length > 0 && e.key && !["Control", "Shift", "Alt", "Meta"].includes(e.key)) {
        const key = e.key.toUpperCase();
        const hotkeyString = [...modifiers, key].join("+");
        setCustomHotkey(hotkeyString);
        setIsRecording(false);
        document.removeEventListener("keydown", handleKeyDown);
      }
    };

    document.addEventListener("keydown", handleKeyDown);

    // Auto-cancel after 5 seconds
    setTimeout(() => {
      setIsRecording(false);
      document.removeEventListener("keydown", handleKeyDown);
    }, 5000);
  };

  return (
    <div className="first-run-overlay">
      <div className="first-run-dialog">
        <div className="first-run-header">
          <h1>Welcome to Promptimus!</h1>
          <p>Let's set up your Promptimizer hotkey</p>
        </div>

        <div className="first-run-content">
          <div className="hotkey-section">
            <label className="section-title">Choose Your Hotkey</label>
            <p className="section-description">
              This hotkey will activate Promptimus anywhere to optimize text from your clipboard.
            </p>

            <div className="hotkey-options">
              {!isCustom && HOTKEY_PRESETS.map((preset) => (
                <label
                  key={preset.value}
                  className={`hotkey-preset ${selectedHotkey === preset.value ? "selected" : ""}`}
                >
                  <input
                    type="radio"
                    name="hotkey"
                    value={preset.value}
                    checked={selectedHotkey === preset.value}
                    onChange={(e) => setSelectedHotkey(e.target.value)}
                  />
                  <div className="preset-info">
                    <span className="preset-label">{preset.label}</span>
                    <span className="preset-description">{preset.description}</span>
                  </div>
                </label>
              ))}
            </div>

            <button
              className="btn-custom-toggle"
              onClick={() => {
                setIsCustom(!isCustom);
                setError("");
              }}
            >
              {isCustom ? "← Back to presets" : "Use custom hotkey"}
            </button>

            {isCustom && (
              <div className="custom-hotkey-section">
                <input
                  type="text"
                  className="custom-hotkey-input"
                  value={customHotkey}
                  onChange={(e) => setCustomHotkey(e.target.value)}
                  placeholder="e.g., CommandOrControl+Shift+K"
                  readOnly={isRecording}
                />
                <button
                  className={`btn-record ${isRecording ? "recording" : ""}`}
                  onClick={handleRecordHotkey}
                  disabled={isRecording}
                >
                  {isRecording ? "Press your hotkey..." : "Record Hotkey"}
                </button>
                <p className="custom-help">
                  Format: CommandOrControl+Shift+Key or click "Record Hotkey" to press your combination
                </p>
              </div>
            )}
          </div>

          {error && (
            <div className="error-message">
              {error}
            </div>
          )}
        </div>

        <div className="first-run-footer">
          <button className="btn-primary" onClick={handleSetHotkey}>
            Set Hotkey & Get Started
          </button>
        </div>
      </div>
    </div>
  );
}
