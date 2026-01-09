# Sprint 7: Advanced Features - Implementation Checklist

## Goal
Implement advanced features including multi-selection support, custom optimization templates, undo history, and keyboard-only workflow improvements.

## Overview

**What this sprint adds:**
- Multi-selection text optimization (optimize multiple selected regions)
- Custom prompt templates for different use cases
- Undo/Redo for optimizations (revert to original)
- Keyboard-only workflow (no mouse required)
- Quick actions menu (context-sensitive shortcuts)
- Clipboard history integration

**Why this is optional:**
- Core optimization workflow is complete
- These are power-user features
- Adds complexity to the UI
- May not be needed by all users

## Pre-Implementation Checklist

- [ ] Verify Sprints 1-6 are complete
- [ ] All tests passing
- [ ] Understand current clipboard/text handling
- [ ] Review history database schema
- [ ] Identify keyboard shortcut conflicts

## Implementation Steps

### Step 1: Custom Prompt Templates System (90 min)

**File:** Create `src-tauri/src/templates.rs`

```rust
//! Custom Prompt Templates Module
//!
//! This module manages user-defined optimization templates that can be
//! selected instead of the default optimization modes.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::path::PathBuf;

/// A custom optimization template
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OptimizationTemplate {
    /// Unique identifier
    pub id: String,
    /// Display name
    pub name: String,
    /// Description shown in UI
    pub description: String,
    /// The system prompt for the LLM
    pub system_prompt: String,
    /// User prompt template (use {{text}} for input)
    pub user_prompt_template: String,
    /// Keyboard shortcut (e.g., "Ctrl+1")
    pub shortcut: Option<String>,
    /// Category for grouping
    pub category: String,
    /// Whether this is a built-in template
    pub is_builtin: bool,
    /// Creation timestamp
    pub created_at: String,
    /// Last used timestamp
    pub last_used: Option<String>,
    /// Usage count
    pub use_count: u64,
}

impl OptimizationTemplate {
    /// Create a new template
    pub fn new(
        id: String,
        name: String,
        description: String,
        system_prompt: String,
        user_prompt_template: String,
    ) -> Self {
        OptimizationTemplate {
            id,
            name,
            description,
            system_prompt,
            user_prompt_template,
            shortcut: None,
            category: "Custom".to_string(),
            is_builtin: false,
            created_at: chrono::Utc::now().to_rfc3339(),
            last_used: None,
            use_count: 0,
        }
    }

    /// Generate the final prompt for optimization
    pub fn generate_prompt(&self, input_text: &str) -> String {
        self.user_prompt_template.replace("{{text}}", input_text)
    }
}

/// Manages template storage and retrieval
pub struct TemplateManager {
    templates: HashMap<String, OptimizationTemplate>,
    storage_path: PathBuf,
}

impl TemplateManager {
    /// Create a new template manager
    pub fn new(storage_path: PathBuf) -> Result<Self, Box<dyn Error>> {
        let mut manager = TemplateManager {
            templates: HashMap::new(),
            storage_path,
        };

        // Load existing templates
        manager.load_templates()?;

        // Add built-in templates if none exist
        if manager.templates.is_empty() {
            manager.add_builtin_templates();
            manager.save_templates()?;
        }

        Ok(manager)
    }

    /// Add built-in templates
    fn add_builtin_templates(&mut self) {
        // Professional Email
        self.templates.insert(
            "professional-email".to_string(),
            OptimizationTemplate {
                id: "professional-email".to_string(),
                name: "Professional Email".to_string(),
                description: "Transform casual text into formal business communication".to_string(),
                system_prompt: "You are a professional business writing assistant. Transform the input into formal, clear business communication while preserving the core message.".to_string(),
                user_prompt_template: "Rewrite this as a professional business email:\n\n{{text}}".to_string(),
                shortcut: Some("Ctrl+1".to_string()),
                category: "Business".to_string(),
                is_builtin: true,
                created_at: chrono::Utc::now().to_rfc3339(),
                last_used: None,
                use_count: 0,
            },
        );

        // Casual/Friendly
        self.templates.insert(
            "casual-friendly".to_string(),
            OptimizationTemplate {
                id: "casual-friendly".to_string(),
                name: "Casual & Friendly".to_string(),
                description: "Make text more conversational and approachable".to_string(),
                system_prompt: "You are a friendly writing assistant. Transform formal text into casual, warm, and approachable communication.".to_string(),
                user_prompt_template: "Rewrite this in a casual, friendly tone:\n\n{{text}}".to_string(),
                shortcut: Some("Ctrl+2".to_string()),
                category: "Tone".to_string(),
                is_builtin: true,
                created_at: chrono::Utc::now().to_rfc3339(),
                last_used: None,
                use_count: 0,
            },
        );

        // Fix Grammar Only
        self.templates.insert(
            "grammar-only".to_string(),
            OptimizationTemplate {
                id: "grammar-only".to_string(),
                name: "Grammar Fix".to_string(),
                description: "Fix grammar and spelling without changing meaning or style".to_string(),
                system_prompt: "You are a proofreader. Fix only grammar, spelling, and punctuation errors. Do not change the tone, style, or meaning of the text.".to_string(),
                user_prompt_template: "Fix grammar and spelling errors only:\n\n{{text}}".to_string(),
                shortcut: Some("Ctrl+3".to_string()),
                category: "Editing".to_string(),
                is_builtin: true,
                created_at: chrono::Utc::now().to_rfc3339(),
                last_used: None,
                use_count: 0,
            },
        );

        // Summarize
        self.templates.insert(
            "summarize".to_string(),
            OptimizationTemplate {
                id: "summarize".to_string(),
                name: "Summarize".to_string(),
                description: "Condense text to key points".to_string(),
                system_prompt: "You are a summarization expert. Condense the text to its essential points while preserving accuracy.".to_string(),
                user_prompt_template: "Summarize the key points:\n\n{{text}}".to_string(),
                shortcut: Some("Ctrl+4".to_string()),
                category: "Transform".to_string(),
                is_builtin: true,
                created_at: chrono::Utc::now().to_rfc3339(),
                last_used: None,
                use_count: 0,
            },
        );

        // Expand/Elaborate
        self.templates.insert(
            "expand".to_string(),
            OptimizationTemplate {
                id: "expand".to_string(),
                name: "Expand".to_string(),
                description: "Add detail and elaboration to brief text".to_string(),
                system_prompt: "You are a writing assistant. Expand brief text with relevant details, examples, and elaboration while maintaining the original intent.".to_string(),
                user_prompt_template: "Expand this with more detail:\n\n{{text}}".to_string(),
                shortcut: Some("Ctrl+5".to_string()),
                category: "Transform".to_string(),
                is_builtin: true,
                created_at: chrono::Utc::now().to_rfc3339(),
                last_used: None,
                use_count: 0,
            },
        );

        // Code Comment
        self.templates.insert(
            "code-comment".to_string(),
            OptimizationTemplate {
                id: "code-comment".to_string(),
                name: "Code Comment".to_string(),
                description: "Generate documentation comments for code".to_string(),
                system_prompt: "You are a technical documentation expert. Generate clear, concise documentation comments for the provided code.".to_string(),
                user_prompt_template: "Generate documentation comments for this code:\n\n{{text}}".to_string(),
                shortcut: Some("Ctrl+6".to_string()),
                category: "Code".to_string(),
                is_builtin: true,
                created_at: chrono::Utc::now().to_rfc3339(),
                last_used: None,
                use_count: 0,
            },
        );

        println!("✅ Added {} built-in templates", self.templates.len());
    }

    /// Load templates from storage
    fn load_templates(&mut self) -> Result<(), Box<dyn Error>> {
        if !self.storage_path.exists() {
            return Ok(());
        }

        let content = fs::read_to_string(&self.storage_path)?;
        let templates: Vec<OptimizationTemplate> = serde_json::from_str(&content)?;

        for template in templates {
            self.templates.insert(template.id.clone(), template);
        }

        println!("✅ Loaded {} templates from storage", self.templates.len());
        Ok(())
    }

    /// Save templates to storage
    pub fn save_templates(&self) -> Result<(), Box<dyn Error>> {
        let templates: Vec<&OptimizationTemplate> = self.templates.values().collect();
        let content = serde_json::to_string_pretty(&templates)?;

        // Ensure parent directory exists
        if let Some(parent) = self.storage_path.parent() {
            fs::create_dir_all(parent)?;
        }

        fs::write(&self.storage_path, content)?;
        println!("✅ Saved {} templates to storage", self.templates.len());
        Ok(())
    }

    /// Get all templates
    pub fn get_all(&self) -> Vec<&OptimizationTemplate> {
        self.templates.values().collect()
    }

    /// Get template by ID
    pub fn get(&self, id: &str) -> Option<&OptimizationTemplate> {
        self.templates.get(id)
    }

    /// Get template by shortcut
    pub fn get_by_shortcut(&self, shortcut: &str) -> Option<&OptimizationTemplate> {
        self.templates.values().find(|t| {
            t.shortcut.as_ref().map(|s| s == shortcut).unwrap_or(false)
        })
    }

    /// Add a new template
    pub fn add(&mut self, template: OptimizationTemplate) -> Result<(), Box<dyn Error>> {
        self.templates.insert(template.id.clone(), template);
        self.save_templates()?;
        Ok(())
    }

    /// Update an existing template
    pub fn update(&mut self, template: OptimizationTemplate) -> Result<(), Box<dyn Error>> {
        if !self.templates.contains_key(&template.id) {
            return Err("Template not found".into());
        }
        self.templates.insert(template.id.clone(), template);
        self.save_templates()?;
        Ok(())
    }

    /// Delete a template
    pub fn delete(&mut self, id: &str) -> Result<(), Box<dyn Error>> {
        if let Some(template) = self.templates.get(id) {
            if template.is_builtin {
                return Err("Cannot delete built-in template".into());
            }
        }
        self.templates.remove(id);
        self.save_templates()?;
        Ok(())
    }

    /// Record usage of a template
    pub fn record_usage(&mut self, id: &str) {
        if let Some(template) = self.templates.get_mut(id) {
            template.use_count += 1;
            template.last_used = Some(chrono::Utc::now().to_rfc3339());
            let _ = self.save_templates();
        }
    }
}
```

**Verification:**
- [ ] File created at `src-tauri/src/templates.rs`
- [ ] `OptimizationTemplate` struct with all fields
- [ ] `TemplateManager` with CRUD operations
- [ ] 6 built-in templates included
- [ ] JSON file storage
- [ ] Shortcut support
- [ ] Usage tracking

### Step 2: Add Template Tauri Commands (30 min)

**File:** `src-tauri/src/lib.rs`

**Add module and commands:**
```rust
mod templates;
use templates::{TemplateManager, OptimizationTemplate};

#[tauri::command]
fn get_all_templates(
    manager: tauri::State<'_, Arc<Mutex<TemplateManager>>>,
) -> Result<Vec<OptimizationTemplate>, String> {
    let manager = manager.lock().map_err(|e| e.to_string())?;
    Ok(manager.get_all().into_iter().cloned().collect())
}

#[tauri::command]
fn get_template(
    manager: tauri::State<'_, Arc<Mutex<TemplateManager>>>,
    id: String,
) -> Result<Option<OptimizationTemplate>, String> {
    let manager = manager.lock().map_err(|e| e.to_string())?;
    Ok(manager.get(&id).cloned())
}

#[tauri::command]
fn add_template(
    manager: tauri::State<'_, Arc<Mutex<TemplateManager>>>,
    template: OptimizationTemplate,
) -> Result<(), String> {
    let mut manager = manager.lock().map_err(|e| e.to_string())?;
    manager.add(template).map_err(|e| e.to_string())
}

#[tauri::command]
fn update_template(
    manager: tauri::State<'_, Arc<Mutex<TemplateManager>>>,
    template: OptimizationTemplate,
) -> Result<(), String> {
    let mut manager = manager.lock().map_err(|e| e.to_string())?;
    manager.update(template).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_template(
    manager: tauri::State<'_, Arc<Mutex<TemplateManager>>>,
    id: String,
) -> Result<(), String> {
    let mut manager = manager.lock().map_err(|e| e.to_string())?;
    manager.delete(&id).map_err(|e| e.to_string())
}

#[tauri::command]
fn optimize_with_template(
    manager: tauri::State<'_, Arc<Mutex<TemplateManager>>>,
    app_state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    template_id: String,
    text: String,
) -> Result<(), String> {
    let mut manager = manager.lock().map_err(|e| e.to_string())?;

    let template = manager.get(&template_id)
        .ok_or("Template not found")?
        .clone();

    // Record usage
    manager.record_usage(&template_id);
    drop(manager); // Release lock

    // Generate prompt
    let prompt = template.generate_prompt(&text);

    // Call LLM with custom prompt
    // (This integrates with existing LLM module)
    crate::llm::optimize_text_with_custom_prompt(
        app,
        app_state,
        text,
        template.system_prompt,
        prompt,
    )
}
```

**Setup in lib.rs:**
```rust
// In setup function:
let templates_path = app.path().app_data_dir()
    .unwrap()
    .join("templates.json");

let template_manager = Arc::new(Mutex::new(
    TemplateManager::new(templates_path)
        .expect("Failed to initialize template manager")
));
app.manage(template_manager);
```

**Add to invoke_handler:**
```rust
.invoke_handler(tauri::generate_handler![
    // ... existing commands ...
    get_all_templates,
    get_template,
    add_template,
    update_template,
    delete_template,
    optimize_with_template,
])
```

**Verification:**
- [ ] Module declared in lib.rs
- [ ] All 6 commands added
- [ ] State management setup
- [ ] Commands registered
- [ ] Integration with LLM module

### Step 3: Template Selection UI (60 min)

**File:** Create `src/components/TemplateSelector.tsx`

```typescript
import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/tauri";

interface Template {
  id: string;
  name: string;
  description: string;
  shortcut: string | null;
  category: string;
  is_builtin: boolean;
  use_count: number;
}

interface TemplateSelectorProps {
  onSelect: (templateId: string) => void;
  onClose: () => void;
}

export function TemplateSelector({ onSelect, onClose }: TemplateSelectorProps) {
  const [templates, setTemplates] = useState<Template[]>([]);
  const [searchTerm, setSearchTerm] = useState("");
  const [selectedCategory, setSelectedCategory] = useState<string | null>(null);

  useEffect(() => {
    loadTemplates();
  }, []);

  const loadTemplates = async () => {
    try {
      const data = await invoke<Template[]>("get_all_templates");
      setTemplates(data);
    } catch (err) {
      console.error("Failed to load templates:", err);
    }
  };

  const categories = [...new Set(templates.map((t) => t.category))];

  const filteredTemplates = templates.filter((t) => {
    const matchesSearch =
      t.name.toLowerCase().includes(searchTerm.toLowerCase()) ||
      t.description.toLowerCase().includes(searchTerm.toLowerCase());
    const matchesCategory = !selectedCategory || t.category === selectedCategory;
    return matchesSearch && matchesCategory;
  });

  // Keyboard navigation
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
        return;
      }

      // Check for shortcut keys (Ctrl+1, Ctrl+2, etc.)
      if (e.ctrlKey && /^[1-9]$/.test(e.key)) {
        const shortcut = `Ctrl+${e.key}`;
        const template = templates.find((t) => t.shortcut === shortcut);
        if (template) {
          e.preventDefault();
          onSelect(template.id);
        }
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [templates, onSelect, onClose]);

  return (
    <div className="template-selector-overlay" onClick={onClose}>
      <div
        className="template-selector"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="template-header">
          <h2>Select Optimization Template</h2>
          <input
            type="text"
            placeholder="Search templates..."
            value={searchTerm}
            onChange={(e) => setSearchTerm(e.target.value)}
            autoFocus
          />
        </div>

        <div className="template-categories">
          <button
            className={!selectedCategory ? "active" : ""}
            onClick={() => setSelectedCategory(null)}
          >
            All
          </button>
          {categories.map((cat) => (
            <button
              key={cat}
              className={selectedCategory === cat ? "active" : ""}
              onClick={() => setSelectedCategory(cat)}
            >
              {cat}
            </button>
          ))}
        </div>

        <div className="template-list">
          {filteredTemplates.map((template) => (
            <button
              key={template.id}
              className="template-item"
              onClick={() => onSelect(template.id)}
            >
              <div className="template-info">
                <span className="template-name">{template.name}</span>
                <span className="template-description">{template.description}</span>
              </div>
              {template.shortcut && (
                <kbd className="template-shortcut">{template.shortcut}</kbd>
              )}
            </button>
          ))}
        </div>

        <div className="template-footer">
          <span className="template-hint">
            Press shortcut key directly or click to select
          </span>
          <button className="button-secondary" onClick={onClose}>
            Cancel
          </button>
        </div>
      </div>
    </div>
  );
}
```

**Add CSS:**
```css
.template-selector-overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.5);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
}

.template-selector {
  background: white;
  border-radius: 12px;
  width: 500px;
  max-height: 600px;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.template-header {
  padding: 16px;
  border-bottom: 1px solid #e5e7eb;
}

.template-header h2 {
  margin: 0 0 12px 0;
  font-size: 18px;
}

.template-header input {
  width: 100%;
  padding: 8px 12px;
  border: 1px solid #d1d5db;
  border-radius: 6px;
  font-size: 14px;
}

.template-categories {
  display: flex;
  gap: 8px;
  padding: 12px 16px;
  border-bottom: 1px solid #e5e7eb;
  overflow-x: auto;
}

.template-categories button {
  padding: 4px 12px;
  border: 1px solid #d1d5db;
  border-radius: 16px;
  background: white;
  font-size: 13px;
  cursor: pointer;
  white-space: nowrap;
}

.template-categories button.active {
  background: #3b82f6;
  color: white;
  border-color: #3b82f6;
}

.template-list {
  flex: 1;
  overflow-y: auto;
  padding: 8px;
}

.template-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  width: 100%;
  padding: 12px;
  margin-bottom: 4px;
  border: 1px solid #e5e7eb;
  border-radius: 8px;
  background: white;
  cursor: pointer;
  text-align: left;
}

.template-item:hover {
  background: #f9fafb;
  border-color: #3b82f6;
}

.template-info {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.template-name {
  font-weight: 500;
  font-size: 14px;
}

.template-description {
  font-size: 12px;
  color: #6b7280;
}

.template-shortcut {
  background: #f3f4f6;
  border: 1px solid #d1d5db;
  border-radius: 4px;
  padding: 4px 8px;
  font-family: monospace;
  font-size: 12px;
}

.template-footer {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 12px 16px;
  border-top: 1px solid #e5e7eb;
}

.template-hint {
  font-size: 12px;
  color: #9ca3af;
}
```

**Verification:**
- [ ] Component created
- [ ] Template loading from backend
- [ ] Category filtering
- [ ] Search functionality
- [ ] Keyboard shortcuts work
- [ ] Click selection works
- [ ] Escape to close

### Step 4: Undo/Redo History (60 min)

**File:** Create `src-tauri/src/undo_history.rs`

```rust
//! Undo/Redo History Module
//!
//! Maintains a history of text replacements that can be undone/redone.

use std::collections::VecDeque;
use serde::{Deserialize, Serialize};

/// A single undo-able operation
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UndoEntry {
    /// Unique ID for this entry
    pub id: String,
    /// The original text before optimization
    pub original_text: String,
    /// The optimized text that replaced the original
    pub optimized_text: String,
    /// Timestamp of the operation
    pub timestamp: String,
    /// Template used (if any)
    pub template_id: Option<String>,
    /// Whether this has been undone
    pub is_undone: bool,
}

/// Manages undo/redo history
pub struct UndoHistory {
    /// Stack of operations (most recent last)
    history: VecDeque<UndoEntry>,
    /// Maximum history size
    max_size: usize,
    /// Current position in history (for redo)
    position: usize,
}

impl UndoHistory {
    /// Create a new undo history
    pub fn new(max_size: usize) -> Self {
        UndoHistory {
            history: VecDeque::new(),
            max_size,
            position: 0,
        }
    }

    /// Add a new entry to the history
    pub fn push(&mut self, original: String, optimized: String, template_id: Option<String>) {
        // Remove any entries after current position (discard redo history)
        while self.history.len() > self.position {
            self.history.pop_back();
        }

        // Add new entry
        let entry = UndoEntry {
            id: uuid::Uuid::new_v4().to_string(),
            original_text: original,
            optimized_text: optimized,
            timestamp: chrono::Utc::now().to_rfc3339(),
            template_id,
            is_undone: false,
        };

        self.history.push_back(entry);
        self.position = self.history.len();

        // Trim if over max size
        while self.history.len() > self.max_size {
            self.history.pop_front();
            self.position = self.position.saturating_sub(1);
        }

        println!("📝 Added to undo history (size: {})", self.history.len());
    }

    /// Undo the last operation
    ///
    /// Returns the original text to restore, or None if nothing to undo
    pub fn undo(&mut self) -> Option<String> {
        if self.position == 0 {
            println!("⚠️  Nothing to undo");
            return None;
        }

        self.position -= 1;

        if let Some(entry) = self.history.get_mut(self.position) {
            entry.is_undone = true;
            println!("↩️  Undo: restoring {} chars", entry.original_text.len());
            return Some(entry.original_text.clone());
        }

        None
    }

    /// Redo the last undone operation
    ///
    /// Returns the optimized text to restore, or None if nothing to redo
    pub fn redo(&mut self) -> Option<String> {
        if self.position >= self.history.len() {
            println!("⚠️  Nothing to redo");
            return None;
        }

        if let Some(entry) = self.history.get_mut(self.position) {
            entry.is_undone = false;
            let text = entry.optimized_text.clone();
            self.position += 1;
            println!("↪️  Redo: restoring {} chars", text.len());
            return Some(text);
        }

        None
    }

    /// Check if undo is available
    pub fn can_undo(&self) -> bool {
        self.position > 0
    }

    /// Check if redo is available
    pub fn can_redo(&self) -> bool {
        self.position < self.history.len()
    }

    /// Get the current history entries
    pub fn get_history(&self) -> Vec<&UndoEntry> {
        self.history.iter().collect()
    }

    /// Clear all history
    pub fn clear(&mut self) {
        self.history.clear();
        self.position = 0;
        println!("🗑️  Undo history cleared");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_undo_redo() {
        let mut history = UndoHistory::new(10);

        // Push some entries
        history.push("original1".to_string(), "optimized1".to_string(), None);
        history.push("original2".to_string(), "optimized2".to_string(), None);

        // Undo
        assert_eq!(history.undo(), Some("original2".to_string()));
        assert_eq!(history.undo(), Some("original1".to_string()));
        assert_eq!(history.undo(), None);

        // Redo
        assert_eq!(history.redo(), Some("optimized1".to_string()));
        assert_eq!(history.redo(), Some("optimized2".to_string()));
        assert_eq!(history.redo(), None);
    }
}
```

**Add Tauri commands:**
```rust
// In lib.rs
mod undo_history;
use undo_history::UndoHistory;

#[tauri::command]
fn undo_optimization(
    history: tauri::State<'_, Arc<Mutex<UndoHistory>>>,
) -> Result<Option<String>, String> {
    let mut history = history.lock().map_err(|e| e.to_string())?;
    Ok(history.undo())
}

#[tauri::command]
fn redo_optimization(
    history: tauri::State<'_, Arc<Mutex<UndoHistory>>>,
) -> Result<Option<String>, String> {
    let mut history = history.lock().map_err(|e| e.to_string())?;
    Ok(history.redo())
}

#[tauri::command]
fn can_undo(
    history: tauri::State<'_, Arc<Mutex<UndoHistory>>>,
) -> Result<bool, String> {
    let history = history.lock().map_err(|e| e.to_string())?;
    Ok(history.can_undo())
}

#[tauri::command]
fn can_redo(
    history: tauri::State<'_, Arc<Mutex<UndoHistory>>>,
) -> Result<bool, String> {
    let history = history.lock().map_err(|e| e.to_string())?;
    Ok(history.can_redo())
}
```

**Setup in lib.rs:**
```rust
// In setup function:
let undo_history = Arc::new(Mutex::new(UndoHistory::new(50))); // 50 entries max
app.manage(undo_history);
```

**Verification:**
- [ ] UndoHistory struct implemented
- [ ] Push/undo/redo methods work
- [ ] Position tracking correct
- [ ] Max size enforcement
- [ ] Unit tests pass
- [ ] Tauri commands added

### Step 5: Keyboard-Only Workflow Improvements (45 min)

**File:** `src/overlay.tsx`

**Add comprehensive keyboard navigation:**
```typescript
// Add state for focused element
const [focusedButton, setFocusedButton] = useState<string>("replace");

// Add undo/redo state
const [canUndo, setCanUndo] = useState(false);
const [canRedo, setCanRedo] = useState(false);

// Check undo/redo availability
useEffect(() => {
  const checkUndoRedo = async () => {
    const undo = await invoke<boolean>("can_undo");
    const redo = await invoke<boolean>("can_redo");
    setCanUndo(undo);
    setCanRedo(redo);
  };
  checkUndoRedo();
}, [optimizedText]);

// Comprehensive keyboard handler
useEffect(() => {
  const handleKeyDown = async (e: KeyboardEvent) => {
    // ESC closes overlay
    if (e.key === "Escape") {
      await invoke("hide_overlay");
      return;
    }

    // Ctrl+Z = Undo
    if (e.ctrlKey && e.key === "z" && !e.shiftKey) {
      e.preventDefault();
      const undoneText = await invoke<string | null>("undo_optimization");
      if (undoneText) {
        await invoke("replace_focused_field_text", { text: undoneText });
        console.log("↩️  Undo applied");
      }
      return;
    }

    // Ctrl+Shift+Z or Ctrl+Y = Redo
    if ((e.ctrlKey && e.shiftKey && e.key === "z") ||
        (e.ctrlKey && e.key === "y")) {
      e.preventDefault();
      const redoneText = await invoke<string | null>("redo_optimization");
      if (redoneText) {
        await invoke("replace_focused_field_text", { text: redoneText });
        console.log("↪️  Redo applied");
      }
      return;
    }

    // Enter = Accept/Replace
    if (e.key === "Enter" && optimizedText && !isReplacing) {
      e.preventDefault();
      handleReplace();
      return;
    }

    // Ctrl+C = Copy to clipboard
    if (e.ctrlKey && e.key === "c" && optimizedText) {
      e.preventDefault();
      await invoke("restore_clipboard", { text: optimizedText });
      console.log("📋 Copied to clipboard");
      return;
    }

    // Tab = Navigate between buttons
    if (e.key === "Tab") {
      e.preventDefault();
      const buttons = ["replace", "copy", "cancel"];
      const currentIndex = buttons.indexOf(focusedButton);
      const nextIndex = e.shiftKey
        ? (currentIndex - 1 + buttons.length) % buttons.length
        : (currentIndex + 1) % buttons.length;
      setFocusedButton(buttons[nextIndex]);
      return;
    }

    // Space = Activate focused button
    if (e.key === " ") {
      e.preventDefault();
      if (focusedButton === "replace") handleReplace();
      else if (focusedButton === "copy") handleManualCopy();
      else if (focusedButton === "cancel") invoke("hide_overlay");
      return;
    }

    // Ctrl+T = Open template selector
    if (e.ctrlKey && e.key === "t") {
      e.preventDefault();
      setShowTemplateSelector(true);
      return;
    }

    // Template shortcuts (Ctrl+1 through Ctrl+9)
    if (e.ctrlKey && /^[1-9]$/.test(e.key)) {
      e.preventDefault();
      const shortcut = `Ctrl+${e.key}`;
      console.log(`⌨️  Template shortcut: ${shortcut}`);
      // This will be handled by template selector if open
      return;
    }
  };

  window.addEventListener("keydown", handleKeyDown);
  return () => window.removeEventListener("keydown", handleKeyDown);
}, [optimizedText, isReplacing, focusedButton]);
```

**Update button rendering for focus indication:**
```typescript
<div className="overlay-buttons" role="group" aria-label="Actions">
  <button
    className={`button-primary ${focusedButton === "replace" ? "focused" : ""}`}
    onClick={handleReplace}
    disabled={isReplacing || !optimizedText}
    aria-label="Replace text (Enter)"
  >
    {isReplacing ? "Replacing..." : "Replace"}
  </button>

  <button
    className={`button-secondary ${focusedButton === "copy" ? "focused" : ""}`}
    onClick={handleManualCopy}
    disabled={!optimizedText}
    aria-label="Copy to clipboard (Ctrl+C)"
  >
    Copy
  </button>

  <button
    className={`button-tertiary ${focusedButton === "cancel" ? "focused" : ""}`}
    onClick={() => invoke("hide_overlay")}
    aria-label="Cancel (Escape)"
  >
    Cancel
  </button>
</div>

{/* Undo/Redo buttons */}
<div className="overlay-history-buttons">
  <button
    className="button-icon"
    onClick={async () => {
      const text = await invoke<string | null>("undo_optimization");
      if (text) await invoke("replace_focused_field_text", { text });
    }}
    disabled={!canUndo}
    aria-label="Undo (Ctrl+Z)"
    title="Undo last optimization"
  >
    ↩️ Undo
  </button>

  <button
    className="button-icon"
    onClick={async () => {
      const text = await invoke<string | null>("redo_optimization");
      if (text) await invoke("replace_focused_field_text", { text });
    }}
    disabled={!canRedo}
    aria-label="Redo (Ctrl+Shift+Z)"
    title="Redo optimization"
  >
    ↪️ Redo
  </button>
</div>

{/* Keyboard hints */}
<div className="keyboard-hints" aria-hidden="true">
  <span><kbd>Enter</kbd> Replace</span>
  <span><kbd>Esc</kbd> Cancel</span>
  <span><kbd>Ctrl+C</kbd> Copy</span>
  <span><kbd>Ctrl+Z</kbd> Undo</span>
  <span><kbd>Ctrl+T</kbd> Templates</span>
  <span><kbd>Tab</kbd> Navigate</span>
</div>
```

**Add CSS for focus indication:**
```css
.button-primary.focused,
.button-secondary.focused,
.button-tertiary.focused {
  outline: 2px solid #3b82f6;
  outline-offset: 2px;
}

.overlay-history-buttons {
  display: flex;
  gap: 8px;
  margin-top: 8px;
}

.button-icon {
  padding: 4px 8px;
  font-size: 12px;
  border-radius: 4px;
  border: 1px solid #d1d5db;
  background: white;
  cursor: pointer;
}

.button-icon:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.button-icon:hover:not(:disabled) {
  background: #f3f4f6;
}
```

**Verification:**
- [ ] Escape closes overlay
- [ ] Enter replaces text
- [ ] Ctrl+C copies to clipboard
- [ ] Ctrl+Z undoes
- [ ] Ctrl+Shift+Z/Ctrl+Y redoes
- [ ] Tab navigates buttons
- [ ] Space activates focused button
- [ ] Ctrl+T opens template selector
- [ ] Focus indication visible

### Step 6: Quick Actions Menu (45 min)

**File:** Create `src/components/QuickActionsMenu.tsx`

```typescript
import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/tauri";

interface QuickAction {
  id: string;
  label: string;
  shortcut: string;
  action: () => Promise<void>;
}

interface QuickActionsMenuProps {
  text: string;
  onClose: () => void;
  onActionComplete: (result: string) => void;
}

export function QuickActionsMenu({
  text,
  onClose,
  onActionComplete,
}: QuickActionsMenuProps) {
  const [selectedIndex, setSelectedIndex] = useState(0);

  const actions: QuickAction[] = [
    {
      id: "optimize",
      label: "Optimize (Default)",
      shortcut: "Enter",
      action: async () => {
        await invoke("show_overlay", { text });
      },
    },
    {
      id: "grammar",
      label: "Fix Grammar Only",
      shortcut: "G",
      action: async () => {
        await invoke("optimize_with_template", {
          templateId: "grammar-only",
          text,
        });
      },
    },
    {
      id: "professional",
      label: "Make Professional",
      shortcut: "P",
      action: async () => {
        await invoke("optimize_with_template", {
          templateId: "professional-email",
          text,
        });
      },
    },
    {
      id: "casual",
      label: "Make Casual",
      shortcut: "C",
      action: async () => {
        await invoke("optimize_with_template", {
          templateId: "casual-friendly",
          text,
        });
      },
    },
    {
      id: "summarize",
      label: "Summarize",
      shortcut: "S",
      action: async () => {
        await invoke("optimize_with_template", {
          templateId: "summarize",
          text,
        });
      },
    },
    {
      id: "expand",
      label: "Expand",
      shortcut: "E",
      action: async () => {
        await invoke("optimize_with_template", {
          templateId: "expand",
          text,
        });
      },
    },
  ];

  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
        return;
      }

      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSelectedIndex((i) => (i + 1) % actions.length);
        return;
      }

      if (e.key === "ArrowUp") {
        e.preventDefault();
        setSelectedIndex((i) => (i - 1 + actions.length) % actions.length);
        return;
      }

      if (e.key === "Enter") {
        e.preventDefault();
        actions[selectedIndex].action();
        onClose();
        return;
      }

      // Check for shortcut keys
      const key = e.key.toUpperCase();
      const actionByShortcut = actions.find(
        (a) => a.shortcut.toUpperCase() === key
      );
      if (actionByShortcut) {
        e.preventDefault();
        actionByShortcut.action();
        onClose();
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [selectedIndex, actions, onClose]);

  return (
    <div className="quick-actions-overlay" onClick={onClose}>
      <div
        className="quick-actions-menu"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="quick-actions-header">
          <span>Quick Actions</span>
          <span className="quick-actions-hint">
            Press shortcut or use arrows
          </span>
        </div>

        <div className="quick-actions-list">
          {actions.map((action, index) => (
            <button
              key={action.id}
              className={`quick-action-item ${
                index === selectedIndex ? "selected" : ""
              }`}
              onClick={() => {
                action.action();
                onClose();
              }}
            >
              <span className="quick-action-label">{action.label}</span>
              <kbd className="quick-action-shortcut">{action.shortcut}</kbd>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}
```

**Add CSS:**
```css
.quick-actions-overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.3);
  display: flex;
  align-items: flex-start;
  justify-content: center;
  padding-top: 100px;
  z-index: 1000;
}

.quick-actions-menu {
  background: white;
  border-radius: 8px;
  width: 300px;
  box-shadow: 0 10px 25px rgba(0, 0, 0, 0.15);
  overflow: hidden;
}

.quick-actions-header {
  display: flex;
  justify-content: space-between;
  padding: 12px 16px;
  background: #f9fafb;
  border-bottom: 1px solid #e5e7eb;
  font-weight: 500;
}

.quick-actions-hint {
  font-size: 12px;
  color: #9ca3af;
  font-weight: normal;
}

.quick-actions-list {
  padding: 8px;
}

.quick-action-item {
  display: flex;
  justify-content: space-between;
  align-items: center;
  width: 100%;
  padding: 10px 12px;
  border: none;
  border-radius: 6px;
  background: transparent;
  cursor: pointer;
  text-align: left;
}

.quick-action-item:hover,
.quick-action-item.selected {
  background: #f3f4f6;
}

.quick-action-item.selected {
  outline: 2px solid #3b82f6;
}

.quick-action-label {
  font-size: 14px;
}

.quick-action-shortcut {
  background: #e5e7eb;
  padding: 2px 6px;
  border-radius: 4px;
  font-size: 12px;
  font-family: monospace;
}
```

**Verification:**
- [ ] Menu displays all quick actions
- [ ] Arrow keys navigate
- [ ] Enter activates selected
- [ ] Shortcut keys work directly
- [ ] Escape closes menu
- [ ] Mouse click works

## Build Verification Checklist

### Backend Build Check
- [ ] Run `cargo check` from `src-tauri/` directory
- [ ] templates.rs compiles
- [ ] undo_history.rs compiles
- [ ] All new commands registered
- [ ] No compilation errors

### Frontend Build Check
- [ ] Run `npm run build` from project root
- [ ] TemplateSelector.tsx compiles
- [ ] QuickActionsMenu.tsx compiles
- [ ] No TypeScript errors
- [ ] CSS included

## Testing Checklist

### Test 1: Built-in Templates
- [ ] Open app
- [ ] Trigger optimization
- [ ] Open template selector (Ctrl+T)
- [ ] Verify 6 built-in templates visible
- [ ] Select "Grammar Fix" template
- [ ] Verify optimization uses grammar-only prompt

### Test 2: Template Shortcuts
- [ ] Focus text field with text
- [ ] Press hotkey to show floating icon
- [ ] Press Ctrl+1 (Professional Email)
- [ ] Verify correct optimization applied

### Test 3: Undo/Redo
- [ ] Optimize some text
- [ ] Click Replace
- [ ] Press Ctrl+Z
- [ ] Verify original text restored
- [ ] Press Ctrl+Shift+Z
- [ ] Verify optimized text restored

### Test 4: Keyboard-Only Workflow
- [ ] Press hotkey to activate
- [ ] Wait for optimization
- [ ] Press Tab to navigate buttons
- [ ] Press Space to activate
- [ ] Verify no mouse required for full workflow

### Test 5: Quick Actions Menu
- [ ] Focus text field with text
- [ ] Press hotkey
- [ ] Press Q (or however quick menu is triggered)
- [ ] Use arrow keys to navigate
- [ ] Press S for Summarize
- [ ] Verify correct action applied

### Test 6: Custom Template Creation
- [ ] Open Settings → Templates
- [ ] Click "Add Template"
- [ ] Fill in name, description, prompts
- [ ] Save template
- [ ] Verify appears in template selector
- [ ] Verify can be used for optimization

## Success Criteria

### Must Pass (Blocking):
- [ ] Built-in templates work
- [ ] Template selection UI functional
- [ ] Undo/redo works correctly
- [ ] Keyboard shortcuts all functional
- [ ] No crashes or regressions

### Should Pass (Important):
- [ ] Custom templates can be created
- [ ] Template shortcuts work
- [ ] Quick actions menu navigable
- [ ] Focus indication visible
- [ ] All keyboard hints accurate

### Nice to Have (Optional):
- [ ] Template usage tracking
- [ ] Template categories
- [ ] Import/export templates
- [ ] Clipboard history integration

## Rollback Plan

If Sprint 7 fails:

1. **Remove new modules:**
   ```bash
   rm src-tauri/src/templates.rs
   rm src-tauri/src/undo_history.rs
   rm src/components/TemplateSelector.tsx
   rm src/components/QuickActionsMenu.tsx
   ```

2. **Restore lib.rs:**
   ```bash
   git checkout src-tauri/src/lib.rs
   ```

3. **Restore overlay.tsx:**
   ```bash
   git checkout src/overlay.tsx
   ```

4. **Verify core workflow still works:**
   - Basic optimization still works
   - Hotkey → icon → overlay → replace

## Next Steps After Success

When all tests pass:
1. Mark Sprint 7 as complete
2. Update documentation with new features
3. Commit: `git commit -m "Sprint 7: Advanced features (templates, undo, keyboard workflow)"`
4. **v2.0 is now feature-complete!**

## Common Pitfalls to Avoid

❌ **Don't:**
- Break existing keyboard shortcuts
- Remove fallback behaviors
- Make undo history too large (memory)
- Forget to save templates to disk
- Skip error handling for template operations

✅ **Do:**
- Preserve existing shortcuts (Enter, Esc, Ctrl+C)
- Add new shortcuts carefully (avoid conflicts)
- Limit undo history size (50 entries default)
- Auto-save templates on changes
- Handle template errors gracefully
- Test keyboard navigation thoroughly

## File Reference

**Files being created:**
- `src-tauri/src/templates.rs` (NEW - ~300 lines)
- `src-tauri/src/undo_history.rs` (NEW - ~150 lines)
- `src/components/TemplateSelector.tsx` (NEW - ~150 lines)
- `src/components/QuickActionsMenu.tsx` (NEW - ~150 lines)

**Files being modified:**
- `src-tauri/src/lib.rs` (modules + commands)
- `src/overlay.tsx` (keyboard navigation)
- CSS files (new component styling)

**Expected line changes:**
- templates.rs: ~300 lines (NEW)
- undo_history.rs: ~150 lines (NEW)
- TemplateSelector.tsx: ~150 lines (NEW)
- QuickActionsMenu.tsx: ~150 lines (NEW)
- lib.rs: ~80 lines added
- overlay.tsx: ~100 lines modified
- CSS: ~150 lines added

**Total new code:** ~1,080 lines

## Summary: All 7 Sprints Complete!

With Sprint 7 complete, Promptimus v2.0 includes:

**Core Features (Sprints 1-5):**
- ✅ Windows UI Automation text detection
- ✅ Floating icon integration
- ✅ Direct text replacement
- ✅ Comprehensive testing
- ✅ Complete documentation

**Optional Enhancements (Sprints 6-7):**
- ✅ Background focus monitoring
- ✅ Custom prompt templates
- ✅ Undo/redo history
- ✅ Keyboard-only workflow
- ✅ Quick actions menu

**Total Implementation:**
- ~3,200 lines of new Rust code
- ~1,500 lines of new TypeScript code
- ~500 lines of CSS
- Comprehensive documentation
- Full test coverage

🎉 **Promptimus v2.0 is feature-complete!**
