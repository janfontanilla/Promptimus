import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./History.css";

interface PromptHistory {
  id: string;
  timestamp: number;
  original_text: string;
  optimized_text: string;
  domain: string;
  confidence: number;
  rationale: string;
  application: string;
  accepted: boolean;
}

interface HistoryProps {
  isOpen: boolean;
  onClose: () => void;
}

export default function History({ isOpen, onClose }: HistoryProps) {
  const [history, setHistory] = useState<PromptHistory[]>([]);
  const [loading, setLoading] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [filterDomain, setFilterDomain] = useState("all");
  const [selectedEntry, setSelectedEntry] = useState<PromptHistory | null>(null);
  const [totalCount, setTotalCount] = useState(0);

  // Load history on mount and when filters change
  useEffect(() => {
    if (isOpen) {
      loadHistory();
      loadCount();
    }
  }, [isOpen, filterDomain]);

  const loadHistory = async () => {
    setLoading(true);
    try {
      let results: PromptHistory[];

      if (searchQuery.trim()) {
        // Full-text search
        results = await invoke("search_history", { query: searchQuery });
      } else if (filterDomain !== "all") {
        // Filter by domain
        results = await invoke("get_history_by_domain", {
          domain: filterDomain,
        });
      } else {
        // Get recent (default)
        results = await invoke("get_recent_history", { limit: 50 });
      }

      setHistory(results);
    } catch (error) {
      console.error("Failed to load history:", error);
    } finally {
      setLoading(false);
    }
  };

  const loadCount = async () => {
    try {
      const count = await invoke<number>("get_history_count");
      setTotalCount(count);
    } catch (error) {
      console.error("Failed to load count:", error);
    }
  };

  const handleSearch = () => {
    loadHistory();
  };

  const handleDelete = async (id: string) => {
    if (!confirm("Delete this history entry?")) return;

    try {
      await invoke("delete_history_entry", { id });
      loadHistory();
      loadCount();
      if (selectedEntry?.id === id) {
        setSelectedEntry(null);
      }
    } catch (error) {
      console.error("Failed to delete entry:", error);
      alert("Failed to delete entry");
    }
  };

  const handleExport = async () => {
    try {
      const json = await invoke<string>("export_history");
      const blob = new Blob([json], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `promptimus-history-${Date.now()}.json`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (error) {
      console.error("Failed to export history:", error);
      alert("Failed to export history");
    }
  };

  const handleClearAll = async () => {
    if (
      !confirm(
        "Are you sure you want to delete ALL history? This cannot be undone!"
      )
    ) {
      return;
    }

    try {
      await invoke("clear_all_history");
      setHistory([]);
      setSelectedEntry(null);
      setTotalCount(0);
      alert("History cleared successfully");
    } catch (error) {
      console.error("Failed to clear history:", error);
      alert("Failed to clear history");
    }
  };

  const formatDate = (timestamp: number) => {
    return new Date(timestamp * 1000).toLocaleString();
  };

  const formatDomain = (domain: string) => {
    const domainMap: { [key: string]: string } = {
      code: "💻 Code",
      writing: "✍️ Writing",
      general: "📝 General",
    };
    return domainMap[domain] || domain;
  };

  if (!isOpen) return null;

  return (
    <div className="history-modal-overlay" onClick={onClose}>
      <div className="history-modal" onClick={(e) => e.stopPropagation()}>
        <div className="history-header">
          <h2>Optimization History</h2>
          <button className="close-button" onClick={onClose}>
            ✕
          </button>
        </div>

        <div className="history-toolbar">
          <div className="search-box">
            <input
              type="text"
              placeholder="Search prompts..."
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              onKeyPress={(e) => e.key === "Enter" && handleSearch()}
            />
            <button onClick={handleSearch}>Search</button>
          </div>

          <div className="filter-box">
            <label>Filter:</label>
            <select
              value={filterDomain}
              onChange={(e) => setFilterDomain(e.target.value)}
            >
              <option value="all">All Domains</option>
              <option value="code">Code</option>
              <option value="writing">Writing</option>
              <option value="general">General</option>
            </select>
          </div>

          <div className="history-actions">
            <button onClick={handleExport}>Export JSON</button>
            <button onClick={handleClearAll} className="danger-button">
              Clear All
            </button>
          </div>
        </div>

        <div className="history-stats">
          Total entries: {totalCount} | Showing: {history.length}
        </div>

        <div className="history-content">
          <div className="history-list">
            {loading ? (
              <div className="loading">Loading...</div>
            ) : history.length === 0 ? (
              <div className="empty-state">
                <p>No history found</p>
                <p className="empty-hint">
                  Optimizations you create will appear here
                </p>
              </div>
            ) : (
              history.map((entry) => (
                <div
                  key={entry.id}
                  className={`history-item ${selectedEntry?.id === entry.id ? "selected" : ""}`}
                  onClick={() => setSelectedEntry(entry)}
                >
                  <div className="history-item-header">
                    <span className="history-domain">
                      {formatDomain(entry.domain)}
                    </span>
                    <span className="history-date">
                      {formatDate(entry.timestamp)}
                    </span>
                  </div>
                  <div className="history-item-text">
                    {entry.original_text.substring(0, 100)}
                    {entry.original_text.length > 100 && "..."}
                  </div>
                  <div className="history-item-footer">
                    <span className="history-confidence">
                      {(entry.confidence * 100).toFixed(0)}% confidence
                    </span>
                    {entry.accepted && (
                      <span className="history-accepted">✓ Accepted</span>
                    )}
                  </div>
                </div>
              ))
            )}
          </div>

          <div className="history-detail">
            {selectedEntry ? (
              <>
                <div className="detail-header">
                  <h3>Optimization Details</h3>
                  <button
                    className="delete-button"
                    onClick={() => handleDelete(selectedEntry.id)}
                  >
                    Delete
                  </button>
                </div>

                <div className="detail-section">
                  <h4>Original Prompt</h4>
                  <div className="detail-text">{selectedEntry.original_text}</div>
                </div>

                <div className="detail-section">
                  <h4>Optimized Prompt</h4>
                  <div className="detail-text optimized">
                    {selectedEntry.optimized_text}
                  </div>
                </div>

                <div className="detail-section">
                  <h4>Rationale</h4>
                  <div className="detail-text rationale">
                    {selectedEntry.rationale}
                  </div>
                </div>

                <div className="detail-meta">
                  <div className="meta-item">
                    <strong>Domain:</strong> {formatDomain(selectedEntry.domain)}
                  </div>
                  <div className="meta-item">
                    <strong>Confidence:</strong>{" "}
                    {(selectedEntry.confidence * 100).toFixed(1)}%
                  </div>
                  <div className="meta-item">
                    <strong>Application:</strong> {selectedEntry.application}
                  </div>
                  <div className="meta-item">
                    <strong>Date:</strong> {formatDate(selectedEntry.timestamp)}
                  </div>
                </div>
              </>
            ) : (
              <div className="detail-placeholder">
                <p>Select an entry to view details</p>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
