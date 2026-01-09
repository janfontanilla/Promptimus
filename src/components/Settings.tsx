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

interface FocusMonitorConfig {
  poll_interval_ms: number;
  debounce_ms: number;
  enabled: boolean;
}

interface FocusMonitorMetrics {
  poll_count: number;
  text_fields_detected: number;
  icons_shown: number;
  avg_poll_time_us: number;
  max_poll_time_us: number;
  error_count: number;
  uptime_seconds: number;
}

export function Settings({ onClose }: SettingsProps) {
  const [apiKey, setApiKey] = useState("");
  const [saved, setSaved] = useState(false);
  const [modes, setModes] = useState<DomainInfo[]>([]);
  const [selectedMode, setSelectedMode] = useState("auto");
  const [hotkey, setHotkey] = useState<string>("");
  const [error, setError] = useState("");

  // Focus Monitor state (Sprint 6)
  const [focusMonitorRunning, setFocusMonitorRunning] = useState(false);
  const [focusMonitorConfig, setFocusMonitorConfig] = useState<FocusMonitorConfig>({
    poll_interval_ms: 100,
    debounce_ms: 300,
    enabled: false,
  });
  const [focusMonitorMetrics, setFocusMonitorMetrics] = useState<FocusMonitorMetrics | null>(null);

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

    // Load focus monitor state (Sprint 6)
    loadFocusMonitorState();
  }, []);

  // Load focus monitor state from backend
  const loadFocusMonitorState = async () => {
    try {
      const running = await invoke<boolean>("is_focus_monitor_running");
      setFocusMonitorRunning(running);

      const config = await invoke<FocusMonitorConfig>("get_focus_monitor_config");
      setFocusMonitorConfig(config);

      if (running) {
        const metrics = await invoke<FocusMonitorMetrics>("get_focus_monitor_metrics");
        setFocusMonitorMetrics(metrics);
      }
    } catch (err) {
      console.error("Failed to load focus monitor state:", err);
    }
  };

  // Refresh metrics periodically while monitor is running
  useEffect(() => {
    if (!focusMonitorRunning) return;

    const interval = setInterval(async () => {
      try {
        const metrics = await invoke<FocusMonitorMetrics>("get_focus_monitor_metrics");
        setFocusMonitorMetrics(metrics);
      } catch (err) {
        console.error("Failed to refresh metrics:", err);
      }
    }, 2000); // Refresh every 2 seconds

    return () => clearInterval(interval);
  }, [focusMonitorRunning]);

  // Toggle focus monitor
  const handleToggleFocusMonitor = async () => {
    try {
      if (focusMonitorRunning) {
        await invoke("stop_focus_monitor");
        setFocusMonitorRunning(false);
        setFocusMonitorMetrics(null);
        console.log("✅ Focus monitor stopped");
      } else {
        await invoke("start_focus_monitor");
        setFocusMonitorRunning(true);
        console.log("✅ Focus monitor started");
      }
    } catch (err) {
      setError(`Focus monitor error: ${err}`);
      console.error("Focus monitor error:", err);
    }
  };

  // Update focus monitor config
  const handleUpdateFocusMonitorConfig = async () => {
    try {
      await invoke("set_focus_monitor_config", {
        pollIntervalMs: focusMonitorConfig.poll_interval_ms,
        debounceMs: focusMonitorConfig.debounce_ms,
      });
      console.log("✅ Focus monitor config updated");
    } catch (err) {
      setError(`Failed to update config: ${err}`);
    }
  };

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

          {/* Focus Monitor Settings (Sprint 6) */}
          <div className="settings-section focus-monitor-section">
            <h3>Background Focus Monitoring</h3>
            <p className="help-text">
              When enabled, Promptimus automatically detects text fields and shows
              the floating icon without requiring the hotkey.
            </p>

            <div className="focus-monitor-toggle">
              <button
                className={`toggle-btn ${focusMonitorRunning ? 'running' : 'stopped'}`}
                onClick={handleToggleFocusMonitor}
              >
                {focusMonitorRunning ? '⏹ Stop Monitor' : '▶ Start Monitor'}
              </button>
              <span className={`status-badge ${focusMonitorRunning ? 'running' : 'stopped'}`}>
                {focusMonitorRunning ? 'Running' : 'Stopped'}
              </span>
            </div>

            <div className="config-sliders">
              <div className="slider-group">
                <label>Poll Interval: {focusMonitorConfig.poll_interval_ms}ms</label>
                <input
                  type="range"
                  min="50"
                  max="500"
                  step="50"
                  value={focusMonitorConfig.poll_interval_ms}
                  onChange={(e) => setFocusMonitorConfig({
                    ...focusMonitorConfig,
                    poll_interval_ms: parseInt(e.target.value)
                  })}
                  onMouseUp={handleUpdateFocusMonitorConfig}
                />
                <span className="slider-hint">Lower = more responsive, higher = less CPU</span>
              </div>

              <div className="slider-group">
                <label>Debounce Time: {focusMonitorConfig.debounce_ms}ms</label>
                <input
                  type="range"
                  min="100"
                  max="1000"
                  step="100"
                  value={focusMonitorConfig.debounce_ms}
                  onChange={(e) => setFocusMonitorConfig({
                    ...focusMonitorConfig,
                    debounce_ms: parseInt(e.target.value)
                  })}
                  onMouseUp={handleUpdateFocusMonitorConfig}
                />
                <span className="slider-hint">Time to wait before showing icon (prevents flickering)</span>
              </div>
            </div>

            {focusMonitorMetrics && (
              <div className="monitor-metrics">
                <h4>Monitor Statistics</h4>
                <div className="metrics-grid">
                  <div className="metric">
                    <span className="metric-value">{focusMonitorMetrics.poll_count}</span>
                    <span className="metric-label">Poll Count</span>
                  </div>
                  <div className="metric">
                    <span className="metric-value">{focusMonitorMetrics.text_fields_detected}</span>
                    <span className="metric-label">Fields Detected</span>
                  </div>
                  <div className="metric">
                    <span className="metric-value">{focusMonitorMetrics.icons_shown}</span>
                    <span className="metric-label">Icons Shown</span>
                  </div>
                  <div className="metric">
                    <span className="metric-value">{focusMonitorMetrics.avg_poll_time_us.toFixed(0)}μs</span>
                    <span className="metric-label">Avg Poll Time</span>
                  </div>
                  <div className="metric">
                    <span className="metric-value">{focusMonitorMetrics.uptime_seconds}s</span>
                    <span className="metric-label">Uptime</span>
                  </div>
                  <div className="metric">
                    <span className="metric-value">{focusMonitorMetrics.error_count}</span>
                    <span className="metric-label">Errors</span>
                  </div>
                </div>
              </div>
            )}

            <div className="warning-banner">
              ⚠️ Background monitoring uses ~1-2% CPU. Disable if you notice performance issues.
            </div>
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
