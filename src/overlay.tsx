import React, { useState, useEffect } from "react";
import ReactDOM from "react-dom/client";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { DiffView } from "./components/DiffView";
import { ErrorDialog } from "./components/ErrorDialog";
import { ErrorBoundary } from "./components/ErrorBoundary";
import "./overlay.css";

interface DetectionResult {
  domain: string;
  ambiguous_terms?: string[];
  detected_acronyms?: Record<string, string>;
  confidence: number;
  category?: string;
  style?: string;
}

function Overlay() {
  const [originalText, setOriginalText] = useState("");
  const [optimizedText, setOptimizedText] = useState("");
  const [rationale, setRationale] = useState("");
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState("");
  const [isComplete, setIsComplete] = useState(false);
  const [showErrorDialog, setShowErrorDialog] = useState(false);
  const [detectedDomain, setDetectedDomain] = useState<string>("");
  const [detectedAcronyms, setDetectedAcronyms] = useState<Record<string, string>>({});
  const [confidence, setConfidence] = useState<number>(0);
  const [isReplacing, setIsReplacing] = useState(false);

  useEffect(() => {
    console.log("🎯 Overlay component mounted, setting up event listeners...");

    const unlistenText = listen<{ text: string }>("overlay-text", (event) => {
      console.log("📥 Received overlay-text event:", event);
      console.log("📝 Text payload:", event.payload.text.substring(0, 50) + "...");

      setOriginalText(event.payload.text);
      console.log("✅ Set originalText state");

      setOptimizedText("");
      setRationale("");
      setError("");
      setIsComplete(false);
      setIsLoading(true);
      setDetectedDomain("");
      setDetectedAcronyms({});
      setConfidence(0);

      // API key is now loaded from .env file in Rust backend
      invoke("optimize_text", { text: event.payload.text })
        .catch((err) => {
          const errorMsg = err.toString();
          console.error("Failed to start optimization:", err);
          setError(errorMsg);
          setShowErrorDialog(true);
          setIsLoading(false);
        });
    });

    const unlistenStage1 = listen<{ detection: DetectionResult }>("stage1-complete", (event) => {
      console.log("🔍 Stage 1 detection complete:", event.payload.detection);
      setDetectedDomain(event.payload.detection.domain);
      setDetectedAcronyms(event.payload.detection.detected_acronyms || {});
      setConfidence(event.payload.detection.confidence);
    });

    const unlistenStreaming = listen<{ chunk: string }>("llm-streaming", (event) => {
      setOptimizedText((prev) => prev + event.payload.chunk);
    });

    const unlistenComplete = listen<{ optimized: string; rationale: string }>(
      "llm-complete",
      (event) => {
        setOptimizedText(event.payload.optimized);
        setRationale(event.payload.rationale);
        setIsLoading(false);
        setIsComplete(true);
      }
    );

    const unlistenError = listen<{ error: string }>("llm-error", (event) => {
      const errorMsg = event.payload.error;
      console.error("LLM Error:", errorMsg);
      setError(errorMsg);
      setShowErrorDialog(true);
      setIsLoading(false);
    });

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        handleCancel();
      }
    };

    window.addEventListener("keydown", handleKeyDown);

    return () => {
      unlistenText.then((fn) => fn());
      unlistenStage1.then((fn) => fn());
      unlistenStreaming.then((fn) => fn());
      unlistenComplete.then((fn) => fn());
      unlistenError.then((fn) => fn());
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, []);

  const handleClose = () => {
    invoke("hide_overlay").catch((err) => console.error("Failed to hide overlay:", err));
  };

  const handleCancel = () => {
    handleClose();
  };

  const handleCopy = () => {
    invoke("restore_clipboard", { text: optimizedText })
      .then(() => {
        console.log("Copied to clipboard");
      })
      .catch((err) => {
        const errorMsg = `Failed to copy: ${err}`;
        console.error(errorMsg);
        setError(errorMsg);
        setShowErrorDialog(true);
      });
  };

  const handleReplace = async () => {
    console.log("🔄 Attempting text replacement");
    setIsReplacing(true);

    try {
      // Try Windows UI Automation first (fastest, most reliable)
      await invoke("replace_focused_field_text", { text: optimizedText });
      console.log("✅ Replaced via UI Automation");
      await invoke("hide_overlay");
      setIsReplacing(false);
      return;
    } catch (uiaError) {
      console.warn("⚠️  UI Automation replacement failed:", uiaError);
      console.log("ℹ️  Falling back to clipboard paste");
    }

    try {
      // Fallback to clipboard + simulate paste
      await invoke("restore_clipboard", { text: optimizedText });
      await invoke("simulate_paste");
      console.log("✅ Replaced via clipboard paste");
      await invoke("hide_overlay");
    } catch (err) {
      console.error("❌ All replacement methods failed:", err);
      const errorMsg = `Failed to replace text: ${err}`;
      setError(errorMsg);
      setShowErrorDialog(true);
      // Keep overlay open so user can retry or copy manually
    } finally {
      setIsReplacing(false);
    }
  };

  const handleCloseErrorDialog = () => {
    setShowErrorDialog(false);
  };

  return (
    <div className="overlay-container">
      <div className="overlay-content">
        <div className="overlay-header">
          <h1>Promptimus</h1>
          <button className="close-button" onClick={handleClose}>
            ×
          </button>
        </div>

        {detectedDomain && (
          <div className="detection-info">
            <div className="domain-badge">
              <span className="badge-label">Domain:</span>
              <span className="badge-value">{detectedDomain}</span>
              <span className="confidence-score">({confidence}% confidence)</span>
            </div>
            {Object.keys(detectedAcronyms).length > 0 && (
              <div className="acronyms-list">
                <span className="acronyms-label">Detected Acronyms:</span>
                {Object.entries(detectedAcronyms).map(([key, value]) => (
                  <span key={key} className="acronym-item">
                    <strong>{key}</strong> = {value}
                  </span>
                ))}
              </div>
            )}
          </div>
        )}

        <div className="text-columns">
          <div className="column">
            <label>Original Text</label>
            <textarea
              className="text-area"
              value={originalText}
              readOnly
              placeholder="Original text will appear here..."
            />
          </div>

          <div className="column">
            <label>Optimized Text</label>
            <textarea
              className="text-area"
              value={optimizedText}
              readOnly
              placeholder="Optimized text will stream here..."
            />
          </div>
        </div>

        {isLoading && (
          <div className="loading-container">
            <div className="spinner"></div>
            <span>Optimizing your prompt...</span>
          </div>
        )}

        {isComplete && (
          <>
            <div className="diff-section">
              <label>Diff View</label>
              <DiffView original={originalText} optimized={optimizedText} />
            </div>

            {rationale && (
              <div className="rationale-section">
                <label>Rationale</label>
                <p>{rationale}</p>
              </div>
            )}
          </>
        )}

        <div className="button-container">
          <button
            className="btn btn-copy"
            onClick={handleCopy}
            disabled={!isComplete || isLoading}
          >
            Copy to Clipboard
          </button>
          <button
            className="btn btn-replace"
            onClick={handleReplace}
            disabled={!isComplete || isLoading || isReplacing}
          >
            {isReplacing ? "Replacing..." : "Replace Text"}
          </button>
          <button className="btn btn-cancel" onClick={handleCancel}>
            Cancel
          </button>
        </div>
      </div>

      <ErrorDialog
        message={error}
        onClose={handleCloseErrorDialog}
        isVisible={showErrorDialog}
      />
    </div>
  );
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ErrorBoundary>
      <Overlay />
    </ErrorBoundary>
  </React.StrictMode>,
);
