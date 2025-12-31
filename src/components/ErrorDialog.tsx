import "./ErrorDialog.css";

interface ErrorDialogProps {
  message: string;
  onClose: () => void;
  isVisible: boolean;
}

export function ErrorDialog({ message, onClose, isVisible }: ErrorDialogProps) {
  if (!isVisible) return null;

  const getFriendlyMessage = (error: string): string => {
    const lowerError = error.toLowerCase();

    if (lowerError.includes("clipboard") && (lowerError.includes("empty") || lowerError.includes("no text"))) {
      return "No text in clipboard. Copy some text first.";
    }

    if (lowerError.includes("api key") || lowerError.includes("unauthorized") || lowerError.includes("401")) {
      return "OpenAI API key error. Check your key.";
    }

    if (lowerError.includes("timeout") || lowerError.includes("timed out")) {
      return "Request timed out. Try again.";
    }

    if (lowerError.includes("rate limit") || lowerError.includes("429")) {
      return "Rate limit reached. Wait a moment.";
    }

    if (lowerError.includes("network") || lowerError.includes("fetch")) {
      return "Network error. Check your connection.";
    }

    return error;
  };

  const friendlyMessage = getFriendlyMessage(message);

  return (
    <div className="error-dialog-overlay" onClick={onClose}>
      <div className="error-dialog" onClick={(e) => e.stopPropagation()}>
        <div className="error-dialog-header">
          <span className="error-icon">⚠️</span>
          <h3>Error</h3>
        </div>
        <div className="error-dialog-content">
          <p>{friendlyMessage}</p>
        </div>
        <div className="error-dialog-footer">
          <button className="error-dialog-button" onClick={onClose}>
            OK
          </button>
        </div>
      </div>
    </div>
  );
}
