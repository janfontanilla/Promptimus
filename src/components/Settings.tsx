import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";

interface SettingsProps {
  onClose: () => void;
}

interface DomainInfo {
  id: string;
  name: string;
  description: string;
}

export function Settings({ onClose }: SettingsProps) {
  const [apiKey, setApiKey] = useState("");
  const [saved, setSaved] = useState(false);
  const [modes, setModes] = useState<DomainInfo[]>([]);
  const [selectedMode, setSelectedMode] = useState("auto");
  const [hotkey, setHotkey] = useState<string>("");
  const [error, setError] = useState("");

  useEffect(() => {
    const storedKey = localStorage.getItem("openai_api_key");
    if (storedKey) {
      setApiKey(storedKey);
    }

    // Load available modes and current selection
    invoke<DomainInfo[]>("get_available_modes")
      .then(setModes)
      .catch(err => console.error("Failed to load modes:", err));

    invoke<string>("get_optimization_mode")
      .then(setSelectedMode)
      .catch(err => console.error("Failed to load current mode:", err));

    // Load current hotkey
    invoke<string | null>("get_hotkey")
      .then(key => {
        if (key) setHotkey(key);
      })
      .catch(err => console.error("Failed to load hotkey:", err));
  }, []);

  const handleSave = async () => {
    setError("");

    if (apiKey.trim()) {
      localStorage.setItem("openai_api_key", apiKey.trim());
    }

    try {
      // Save optimization mode
      await invoke("set_optimization_mode", { mode: selectedMode });

      // Save hotkey if changed
      if (hotkey.trim()) {
        await invoke("set_hotkey", { hotkeyStr: hotkey });
      }

      setSaved(true);
      setTimeout(() => setSaved(false), 3000);
    } catch (err) {
      setError(String(err));
      console.error("Failed to save settings:", err);
    }
  };

  const handleClear = () => {
    localStorage.removeItem("openai_api_key");
    setApiKey("");
    setSaved(true);
    setTimeout(() => setSaved(false), 3000);
  };

  return (
    <div className="settings-overlay" onClick={onClose}>
      <div className="settings-modal" onClick={(e) => e.stopPropagation()}>
        <div className="settings-header">
          <h2>Settings</h2>
          <button className="close-btn" onClick={onClose}>
            ×
          </button>
        </div>

        <div className="settings-content">
          <div className="settings-section">
            <label htmlFor="api-key">OpenAI API Key</label>
            <input
              id="api-key"
              type="password"
              value={apiKey}
              onChange={(e) => setApiKey(e.target.value)}
              placeholder="sk-..."
              className="api-key-input"
            />
            <p className="help-text">
              Your API key is stored locally in your browser and never sent anywhere except to OpenAI.
            </p>
          </div>

          <div className="settings-section">
            <label htmlFor="optimization-mode">Optimization Mode</label>
            <select
              id="optimization-mode"
              value={selectedMode}
              onChange={(e) => setSelectedMode(e.target.value)}
              className="mode-select"
            >
              {modes.map((mode) => (
                <option key={mode.id} value={mode.id}>
                  {mode.name}
                </option>
              ))}
            </select>
            {modes.find(m => m.id === selectedMode) && (
              <p className="help-text">
                {modes.find(m => m.id === selectedMode)?.description}
              </p>
            )}
          </div>

          <div className="settings-section">
            <label htmlFor="hotkey">Promptimizer Hotkey</label>
            <input
              id="hotkey"
              type="text"
              value={hotkey}
              onChange={(e) => setHotkey(e.target.value)}
              placeholder="CommandOrControl+Shift+P"
              className="api-key-input"
            />
            <p className="help-text">
              Format: CommandOrControl+Shift+Key (e.g., CommandOrControl+Shift+P)
            </p>
          </div>

          {error && (
            <div className="error-banner">
              {error}
            </div>
          )}

          <div className="settings-section">
            <h3>How to get an OpenAI API Key</h3>
            <ol className="instructions">
              <li>
                Go to{" "}
                <a href="https://platform.openai.com/api-keys" target="_blank" rel="noopener noreferrer">
                  platform.openai.com/api-keys
                </a>
              </li>
              <li>Sign in or create an account</li>
              <li>Click "Create new secret key"</li>
              <li>Copy the key and paste it above</li>
              <li>Click "Save" to store it</li>
            </ol>
          </div>

          <div className="settings-section">
            <h3>Keyboard Shortcut</h3>
            <p className="shortcut-info">
              Press <kbd>Ctrl+Shift+P</kbd> anywhere to optimize text from your clipboard.
            </p>
          </div>

          {saved && (
            <div className="save-notification">
              Settings saved successfully!
            </div>
          )}
        </div>

        <div className="settings-footer">
          <button className="btn-secondary" onClick={handleClear}>
            Clear API Key
          </button>
          <button className="btn-primary" onClick={handleSave}>
            Save
          </button>
        </div>
      </div>
    </div>
  );
}
