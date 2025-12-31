use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

/// Main configuration structure loaded from prompts.json
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptsConfig {
    pub version: String,
    #[serde(default)]
    pub metadata: ConfigMetadata,
    pub domains: Vec<DomainConfig>,
    pub settings: GlobalSettings,
    #[serde(default)]
    pub mcp_config: McpConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ConfigMetadata {
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub last_updated: String,
    #[serde(default)]
    pub mcp_ready: bool,
}

/// Domain-specific configuration (code, writing, general)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainConfig {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub detection_keywords: Vec<String>,
    #[serde(default)]
    pub context_markers: Vec<String>,
    pub prompts: DomainPrompts,
}

/// Two-stage prompts for each domain
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainPrompts {
    /// Stage 1: Domain detection and ambiguity analysis
    pub stage1_detector: String,
    /// Stage 2: Domain-aware optimization
    pub stage2_optimizer: String,
}

/// Global settings for optimization behavior
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalSettings {
    pub default_domain: String,
    #[serde(default = "default_true")]
    pub auto_detect: bool,
    #[serde(default = "default_confidence")]
    pub confidence_threshold: u8,
    pub model: String,
    pub temperature: TemperatureConfig,
    pub max_tokens: MaxTokensConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemperatureConfig {
    pub stage1: f32,
    pub stage2: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaxTokensConfig {
    pub stage1: u32,
    pub stage2: u32,
}

/// MCP Server configuration (future use)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct McpConfig {
    #[serde(default)]
    pub enabled: bool,
    pub server_path: Option<String>,
    #[serde(default)]
    pub protocol_version: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub notes: String,
}

/// Stage 1 detection result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectionResult {
    pub domain: String,
    #[serde(default)]
    pub ambiguous_terms: Vec<String>,
    #[serde(default)]
    pub detected_acronyms: HashMap<String, String>,
    pub confidence: u8,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub style: Option<String>,
}

/// Stage 2 optimization result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationResult {
    pub optimized: String,
    pub rationale: String,
}

// Helper functions for defaults
fn default_true() -> bool {
    true
}

fn default_confidence() -> u8 {
    60
}

impl PromptsConfig {
    /// Load configuration from prompts.json file
    pub fn load_from_file(path: &PathBuf) -> Result<Self, String> {
        let contents = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read prompts config at {:?}: {}", path, e))?;

        let config: PromptsConfig = serde_json::from_str(&contents)
            .map_err(|e| format!("Failed to parse prompts config: {}", e))?;

        // Validate configuration
        config.validate()?;

        Ok(config)
    }

    /// Validate configuration integrity
    fn validate(&self) -> Result<(), String> {
        if self.domains.is_empty() {
            return Err("No domains configured in prompts.json".to_string());
        }

        // Verify default domain exists
        if !self.domains.iter().any(|d| d.id == self.settings.default_domain) {
            return Err(format!(
                "Default domain '{}' not found in configuration",
                self.settings.default_domain
            ));
        }

        // Validate confidence threshold
        if self.settings.confidence_threshold > 100 {
            return Err("Confidence threshold must be 0-100".to_string());
        }

        Ok(())
    }

    /// Get domain configuration by ID
    pub fn get_domain(&self, domain_id: &str) -> Option<&DomainConfig> {
        self.domains.iter().find(|d| d.id == domain_id)
    }

    /// Get default domain configuration
    pub fn get_default_domain(&self) -> &DomainConfig {
        self.get_domain(&self.settings.default_domain)
            .expect("Default domain must exist after validation")
    }

    /// Detect domain from text using keyword matching (heuristic fallback)
    pub fn detect_domain_simple(&self, text: &str) -> String {
        let text_lower = text.to_lowercase();
        let mut scores: HashMap<String, usize> = HashMap::new();

        for domain in &self.domains {
            let mut score = 0;
            for keyword in &domain.detection_keywords {
                if text_lower.contains(&keyword.to_lowercase()) {
                    score += 1;
                }
            }
            scores.insert(domain.id.clone(), score);
        }

        // Find domain with highest score
        let best_domain = scores.iter()
            .max_by_key(|(_, score)| *score)
            .filter(|(_, score)| **score > 0) // Only if at least one keyword matched
            .map(|(id, _)| id.clone())
            .unwrap_or_else(|| self.settings.default_domain.clone());

        best_domain
    }
}

/// Prompt manager with hot-reload capability
pub struct PromptManager {
    config: PromptsConfig,
    config_path: PathBuf,
}

impl PromptManager {
    pub fn new(config_path: PathBuf) -> Result<Self, String> {
        let config = PromptsConfig::load_from_file(&config_path)?;
        Ok(Self {
            config,
            config_path,
        })
    }

    pub fn get_config(&self) -> &PromptsConfig {
        &self.config
    }

    /// Reload configuration from disk (for hot-reloading)
    pub fn reload(&mut self) -> Result<(), String> {
        self.config = PromptsConfig::load_from_file(&self.config_path)?;
        println!("✅ Prompts configuration reloaded from {:?}", self.config_path);
        Ok(())
    }

    /// Get stage 1 prompt for domain detection
    pub fn get_stage1_prompt(&self, domain_hint: Option<&str>) -> &str {
        if let Some(domain_id) = domain_hint {
            if let Some(domain) = self.config.get_domain(domain_id) {
                return &domain.prompts.stage1_detector;
            }
        }
        &self.config.get_default_domain().prompts.stage1_detector
    }

    /// Get stage 2 prompt for optimization based on detected domain
    pub fn get_stage2_prompt(&self, detected_domain: &str) -> &str {
        self.config
            .get_domain(detected_domain)
            .map(|d| d.prompts.stage2_optimizer.as_str())
            .unwrap_or(&self.config.get_default_domain().prompts.stage2_optimizer)
    }

    /// Get domain name for display
    pub fn get_domain_name(&self, domain_id: &str) -> String {
        self.config
            .get_domain(domain_id)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| domain_id.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_domain_detection_simple_code() {
        let config = create_test_config();

        let text = "How do I configure MCP servers in my application using the SDK?";
        let detected = config.detect_domain_simple(text);
        assert_eq!(detected, "code".to_string());
    }

    #[test]
    fn test_domain_detection_simple_writing() {
        let config = create_test_config();

        let text = "Write a blog post about productivity for remote workers";
        let detected = config.detect_domain_simple(text);
        assert_eq!(detected, "writing".to_string());
    }

    #[test]
    fn test_domain_detection_simple_general() {
        let config = create_test_config();

        let text = "What is the meaning of life?";
        let detected = config.detect_domain_simple(text);
        assert_eq!(detected, "general".to_string()); // Falls back to default
    }

    #[test]
    fn test_config_validation() {
        let mut config = create_test_config();
        assert!(config.validate().is_ok());

        // Test invalid confidence
        config.settings.confidence_threshold = 150;
        assert!(config.validate().is_err());
    }

    // Helper to create test configuration
    fn create_test_config() -> PromptsConfig {
        PromptsConfig {
            version: "1.0.0".to_string(),
            metadata: ConfigMetadata::default(),
            domains: vec![
                DomainConfig {
                    id: "code".to_string(),
                    name: "Code & Technical".to_string(),
                    description: "".to_string(),
                    detection_keywords: vec!["mcp".to_string(), "server".to_string(), "api".to_string(), "sdk".to_string()],
                    context_markers: vec![],
                    prompts: DomainPrompts {
                        stage1_detector: "test".to_string(),
                        stage2_optimizer: "test".to_string(),
                    },
                },
                DomainConfig {
                    id: "writing".to_string(),
                    name: "Writing".to_string(),
                    description: "".to_string(),
                    detection_keywords: vec!["write".to_string(), "blog".to_string(), "article".to_string()],
                    context_markers: vec![],
                    prompts: DomainPrompts {
                        stage1_detector: "test".to_string(),
                        stage2_optimizer: "test".to_string(),
                    },
                },
                DomainConfig {
                    id: "general".to_string(),
                    name: "General".to_string(),
                    description: "".to_string(),
                    detection_keywords: vec![],
                    context_markers: vec![],
                    prompts: DomainPrompts {
                        stage1_detector: "test".to_string(),
                        stage2_optimizer: "test".to_string(),
                    },
                },
            ],
            settings: GlobalSettings {
                default_domain: "general".to_string(),
                auto_detect: true,
                confidence_threshold: 60,
                model: "test".to_string(),
                temperature: TemperatureConfig { stage1: 0.1, stage2: 0.3 },
                max_tokens: MaxTokensConfig { stage1: 500, stage2: 2000 },
            },
            mcp_config: McpConfig::default(),
        }
    }
}
