# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Promptimus is a desktop application built with Tauri v2 (Rust backend) + React + TypeScript that optimizes text using AI. It runs as a global hotkey-enabled overlay that captures clipboard content, sends it to an LLM API (Groq), and displays an optimized version with a visual diff.

## Development Commands

### Frontend Development
- `npm run dev` - Start Vite dev server (port 1420)
- `npm run build` - Build frontend (TypeScript compilation + Vite build)
- `npm run preview` - Preview production build

### Tauri Development
- `npm run tauri dev` - Run Tauri app in development mode (hot reload enabled)
- `npm run tauri build` - Build production executable
- `cargo check` - Check Rust code (run from `src-tauri/` directory)

### Environment Setup
- Create a `.env` file in the project root with `GROQ_API_KEY=your_key_here`
- Get a free API key from https://console.groq.com/keys
- The `.env` file is gitignored for security

## Architecture

### Multi-Window System
The app uses two separate Tauri windows managed independently:

1. **Main Window** (`index.html` → `src/main.tsx` → `App.tsx`)
   - Background control panel
   - Shows app status and instructions
   - Handles settings UI

2. **Overlay Window** (`overlay.html` → `src/overlay.tsx`)
   - Created hidden at startup via `overlay::create_overlay_window()`
   - Shown on-demand when hotkey is pressed
   - Always-on-top, transparent, frameless window
   - Displays original/optimized text side-by-side with diff view
   - **Critical timing**: Window must be shown BEFORE emitting events (see `overlay.rs:28-47`)

### Event Flow Architecture

The app uses Tauri's event system for cross-process communication:

```
[Global Hotkey Press (Ctrl+Shift+P)]
    ↓
[hotkey.rs] → emit("hotkey-pressed")
    ↓
[App.tsx] → invoke("capture_clipboard") + invoke("show_overlay")
    ↓
[overlay.rs] → show window → emit("overlay-text")
    ↓
[overlay.tsx] → invoke("optimize_text")
    ↓
[llm.rs] → stream response → emit("llm-streaming") chunks
    ↓
[llm.rs] → emit("llm-complete") with final result
    ↓
[overlay.tsx] → shows diff + rationale
```

### Rust Modules (src-tauri/src/)

- **lib.rs**: Main entry point, app initialization, state management (stores `GROQ_API_KEY`)
- **hotkey.rs**: Registers `Ctrl+Shift+P` global shortcut using `tauri-plugin-global-shortcut`
- **clipboard.rs**: Windows clipboard operations via `clipboard-win` crate
- **llm.rs**: Groq API integration with streaming response handling
  - Uses `llama-3.3-70b-versatile` model
  - Implements JSON response cleaning/repair logic (handles common LLM formatting errors)
  - Streams chunks via `llm-streaming` events
- **overlay.rs**: Manages overlay window lifecycle (create/show/hide)
- **input_sim.rs**: Simulates keyboard paste events (Windows API via `windows` crate)

### Frontend Components (src/components/)

- **DiffView.tsx**: Word-level diff algorithm (unchanged/added/removed highlighting)
- **Settings.tsx**: API key configuration UI
- **ErrorDialog.tsx**: Modal error display
- **ErrorBoundary.tsx**: React error boundary for crash recovery

### State Management

- **Rust AppState**: Stores API key loaded from `.env` at startup
- **React State**: Local component state (no Redux/Context needed)
- **Event-Driven**: Cross-window communication via Tauri events

## Key Technical Details

### Vite Multi-Page Configuration
The `vite.config.ts` defines two entry points:
- `main` → index.html (main window)
- `overlay` → overlay.html (overlay window)

Both are built separately and served by Tauri.

### API Key Security
- API key is read from `.env` file at Rust startup (via `dotenvy` crate)
- Stored in `AppState` wrapped in `Mutex<Option<String>>`
- Never exposed to frontend JavaScript
- All LLM calls happen in Rust backend

### Windows-Specific Code
- Clipboard operations use `clipboard-win` crate
- Keyboard simulation uses Windows API (`Win32_UI_Input_KeyboardAndMouse`)
- Conditional compilation: `#[cfg(windows)]` in `Cargo.toml`

### LLM Response Parsing
The `llm.rs` module includes robust JSON repair logic to handle common LLM output issues:
- Strips markdown code fences (```json)
- Fixes missing braces and quotes
- Repairs typos like "ration" → "rationale"
- Handles missing quotes after colons

## Common Development Patterns

### Adding a New Tauri Command
1. Define function with `#[tauri::command]` attribute in appropriate module
2. Add to `invoke_handler!` in `lib.rs:44-52`
3. Call from frontend: `invoke("command_name", { params })`

### Adding a New Event Listener
1. Emit from Rust: `app.emit("event-name", payload)`
2. Listen in React: `listen<PayloadType>("event-name", handler)`
3. Cleanup: Store unlisten function and call in useEffect cleanup

### Window Management
- Get window reference: `app.get_webview_window("window-label")`
- Show/hide: `window.show()` / `window.hide()`
- Focus: `window.set_focus()`
- Emit to specific window: `window.emit("event", data)`

## Build Output
- Development: `target/debug/promptimus.exe`
- Production: `target/release/promptimus.exe`
- Installers: `target/release/bundle/`
