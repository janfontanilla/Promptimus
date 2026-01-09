import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Settings } from "./components/Settings";
import { FirstRunDialog } from "./components/FirstRunDialog";
import History from "./components/History";
import type { FocusedField } from './types';
import "./App.css";

// Format hotkey string for display (e.g., "CommandOrControl+Shift+P" -> "Ctrl+Shift+P")
function formatHotkeyDisplay(hotkey: string): string {
  return hotkey
    .replace("CommandOrControl", "Ctrl")
    .replace("Command", "Cmd")
    .replace("Control", "Ctrl");
}

function App() {
  const [showSettings, setShowSettings] = useState(false);
  const [showFirstRun, setShowFirstRun] = useState(false);
  const [showHistory, setShowHistory] = useState(false);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const [hotkey, setHotkey] = useState<string>("Ctrl+Shift+P");

  const handleFirstRunComplete = async () => {
    setShowFirstRun(false);
    // Reload the hotkey
    try {
      const configuredHotkey = await invoke<string | null>("get_hotkey");
      if (configuredHotkey) {
        setHotkey(formatHotkeyDisplay(configuredHotkey));
        setStatus(`Ready - Press ${formatHotkeyDisplay(configuredHotkey)} to optimize text from clipboard`);
      }
    } catch (err) {
      console.error("Failed to load hotkey:", err);
    }
  };

  useEffect(() => {
    // Check if first run and load hotkey
    const checkFirstRun = async () => {
      try {
        const isFirst = await invoke<boolean>("is_first_run");
        if (isFirst) {
          setShowFirstRun(true);
        } else {
          // Load the configured hotkey
          const configuredHotkey = await invoke<string | null>("get_hotkey");
          if (configuredHotkey) {
            setHotkey(formatHotkeyDisplay(configuredHotkey));
            setStatus(`Ready - Press ${formatHotkeyDisplay(configuredHotkey)} to optimize text from clipboard`);
          }
        }
      } catch (err) {
        console.error("Failed to check first run:", err);
      }
    };

    checkFirstRun();

    const unlistenReady = listen("app-ready", () => {
      console.log("✅ App ready");
    });

    const unlistenHotkey = listen<{ timestamp: number }>("hotkey-pressed", async (event) => {
      console.log(`✅ Hotkey pressed at ${event.payload.timestamp}`);
      setError("");
      setStatus("Checking focused field...");

      try {
        // First, try to get focused field info via Windows UI Automation
        const focusedField = await invoke<FocusedField | null>("get_focused_field_info");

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

        if (!clipboardText || clipboardText.trim() === "") {
          setError("Clipboard is empty. Copy some text first.");
          setStatus("Ready");
          return;
        }

        console.log("Showing overlay with text:", clipboardText.substring(0, 50) + "...");
        setStatus("Processing...");
        await invoke("show_overlay", { text: clipboardText });
      } catch (err) {
        console.error("Hotkey handler error:", err);
        setError(`Error: ${err}`);
        setStatus("Ready");
      }
    });

    const unlistenLLMComplete = listen<{ optimized: string; rationale: string }>(
      "llm-complete",
      () => {
        setStatus("Optimization complete!");
        setTimeout(() => setStatus("Ready"), 3000);
      }
    );

    const unlistenLLMError = listen<{ error: string }>("llm-error", (event) => {
      setError(`LLM Error: ${event.payload.error}`);
      setStatus("Ready");
    });

    // Focus monitor events (background monitoring - Sprint 6)
    const unlistenFocusMonitorShowIcon = listen<{ x: number; y: number }>(
      "focus-monitor-show-icon",
      async (event) => {
        console.log("🔔 Focus monitor: show icon at", event.payload);
        try {
          await invoke("show_floating_icon", {
            x: event.payload.x,
            y: event.payload.y,
          });
          setStatus("Click floating icon to optimize");
        } catch (err) {
          console.error("Failed to show floating icon:", err);
        }
      }
    );

    const unlistenFocusMonitorHideIcon = listen("focus-monitor-hide-icon", async () => {
      console.log("🔕 Focus monitor: hide icon");
      try {
        await invoke("hide_floating_icon");
      } catch (err) {
        // Icon might already be hidden, that's OK
      }
    });

    return () => {
      unlistenReady.then((fn) => fn());
      unlistenHotkey.then((fn) => fn());
      unlistenLLMComplete.then((fn) => fn());
      unlistenLLMError.then((fn) => fn());
      unlistenFocusMonitorShowIcon.then((fn) => fn());
      unlistenFocusMonitorHideIcon.then((fn) => fn());
    };
  }, []);

  return (
    <>
      <main className="main-container">
        <div className="app-header">
          <h1 className="app-title">Promptimus</h1>
          <p className="app-subtitle">AI-Powered Prompt Optimizer</p>
        </div>

        <div className="content-area">
          <div className="status-card">
            <div className="status-section">
              <h2>How to Use</h2>
              <ol className="usage-steps">
                <li>Copy any text you want to optimize</li>
                <li>Press <kbd>{hotkey}</kbd> anywhere</li>
                <li>Review the AI-optimized version</li>
                <li>Click "Replace" to use the improved text</li>
              </ol>
            </div>

            {status && (
              <div className={`status-message ${error ? "error" : "success"}`}>
                <div className="status-icon">{error ? "⚠️" : "✓"}</div>
                <div className="status-text">{error || status}</div>
              </div>
            )}
          </div>

          <div className="info-card">
            <h3>Features</h3>
            <ul className="feature-list">
              <li>
                <span className="feature-icon">🚀</span>
                <span>Real-time AI optimization with GPT-4</span>
              </li>
              <li>
                <span className="feature-icon">📝</span>
                <span>Visual diff showing all changes</span>
              </li>
              <li>
                <span className="feature-icon">⌨️</span>
                <span>Global hotkey works in any application</span>
              </li>
              <li>
                <span className="feature-icon">🔒</span>
                <span>API key stored securely on your device</span>
              </li>
            </ul>
          </div>
        </div>

        <div className="settings-button-container">
          <button className="history-btn" onClick={() => setShowHistory(true)}>
            📚 History
          </button>
          <button className="settings-btn" onClick={() => setShowSettings(true)}>
            ⚙️ Settings
          </button>
        </div>
      </main>

      {showSettings && <Settings onClose={() => setShowSettings(false)} />}
      {showFirstRun && <FirstRunDialog onComplete={handleFirstRunComplete} />}
      {showHistory && <History isOpen={showHistory} onClose={() => setShowHistory(false)} />}
    </>
  );
}

export default App;
