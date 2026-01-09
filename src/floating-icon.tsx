import React, { useEffect, useState } from "react";
import ReactDOM from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { FocusedField } from './types';
import "./floating-icon.css";

interface FloatingIconState {
  visible: boolean;
  position: { x: number; y: number };
}

function FloatingIcon() {
  const [isHovered, setIsHovered] = useState(false);
  const [isPulsing, setIsPulsing] = useState(true);

  useEffect(() => {
    const currentWindow = getCurrentWindow();

    // Listen for show/hide events from Rust
    const unlistenShow = currentWindow.listen<FloatingIconState>(
      "icon-show",
      (event) => {
        console.log("Icon show event received:", event.payload);
        setIsPulsing(true);
        // Stop pulsing after 3 seconds
        setTimeout(() => setIsPulsing(false), 3000);
      }
    );

    const unlistenHide = currentWindow.listen("icon-hide", () => {
      console.log("Icon hide event received");
    });

    return () => {
      unlistenShow.then((fn) => fn());
      unlistenHide.then((fn) => fn());
    };
  }, []);

  const handleClick = async () => {
    console.log("🖱️  Floating icon clicked!");

    try {
      // Get the focused field info (includes text content)
      const focusedField = await invoke<FocusedField | null>("get_focused_field_info");

      if (!focusedField) {
        console.error("❌ No focused field found when icon was clicked");
        await invoke("hide_floating_icon");
        return;
      }

      console.log(`✅ Got focused field text: ${focusedField.text.length} chars`);
      console.log(`📋 Element type: ${focusedField.element_type}`);

      // Hide the floating icon
      await invoke("hide_floating_icon");

      // Show overlay with the focused field's text
      await invoke("show_overlay", { text: focusedField.text });

      console.log("✅ Overlay shown with focused field text");
    } catch (err) {
      console.error("❌ Error in floating icon click handler:", err);
      // Hide icon even on error
      await invoke("hide_floating_icon");
    }
  };

  return (
    <div
      className={`floating-icon-container ${isPulsing ? "pulsing" : ""} ${
        isHovered ? "hovered" : ""
      }`}
      onMouseEnter={() => setIsHovered(true)}
      onMouseLeave={() => setIsHovered(false)}
      onClick={handleClick}
    >
      <svg
        className="icon"
        width="24"
        height="24"
        viewBox="0 0 24 24"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
      >
        {/* Sparkle/lightning bolt icon */}
        <path
          d="M13 2L3 14h8l-1 8 10-12h-8l1-8z"
          fill="currentColor"
          stroke="currentColor"
          strokeWidth="1.5"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </svg>
    </div>
  );
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <FloatingIcon />
  </React.StrictMode>
);
