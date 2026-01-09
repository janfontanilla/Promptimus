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
    /// Create a new custom template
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
                system_prompt: "You are a professional business writing assistant. Transform the input into formal, clear business communication while preserving the core message. Return ONLY the rewritten text, no explanations.".to_string(),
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
                system_prompt: "You are a friendly writing assistant. Transform formal text into casual, warm, and approachable communication. Return ONLY the rewritten text, no explanations.".to_string(),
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
                system_prompt: "You are a proofreader. Fix only grammar, spelling, and punctuation errors. Do not change the tone, style, or meaning of the text. Return ONLY the corrected text, no explanations.".to_string(),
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
                system_prompt: "You are a summarization expert. Condense the text to its essential points while preserving accuracy. Return ONLY the summary, no explanations.".to_string(),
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
                system_prompt: "You are a writing assistant. Expand brief text with relevant details, examples, and elaboration while maintaining the original intent. Return ONLY the expanded text, no explanations.".to_string(),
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
                system_prompt: "You are a technical documentation expert. Generate clear, concise documentation comments for the provided code. Use appropriate comment syntax for the language. Return ONLY the commented code, no explanations.".to_string(),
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
    pub fn get_all(&self) -> Vec<OptimizationTemplate> {
        self.templates.values().cloned().collect()
    }

    /// Get template by ID
    pub fn get(&self, id: &str) -> Option<OptimizationTemplate> {
        self.templates.get(id).cloned()
    }

    /// Get template by shortcut
    pub fn get_by_shortcut(&self, shortcut: &str) -> Option<OptimizationTemplate> {
        self.templates.values().find(|t| {
            t.shortcut.as_ref().map(|s| s == shortcut).unwrap_or(false)
        }).cloned()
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
