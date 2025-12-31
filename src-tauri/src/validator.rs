use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const MAX_PROMPT_LENGTH: usize = 10_000;
const MIN_PROMPT_LENGTH: usize = 1;

/// Blocklist configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlocklistConfig {
    pub blocked_apps: Vec<String>,
    pub blocked_keywords: Vec<String>,
}

impl Default for BlocklistConfig {
    fn default() -> Self {
        BlocklistConfig {
            blocked_apps: vec![
                "1password".to_string(),
                "bitwarden".to_string(),
                "keepass".to_string(),
                "lastpass".to_string(),
                "dashlane".to_string(),
                "banking".to_string(),
                "finance".to_string(),
                "wallet".to_string(),
            ],
            blocked_keywords: vec![
                "password".to_string(),
                "pin entry".to_string(),
                "secure input".to_string(),
                "credit card".to_string(),
                "ssn".to_string(),
                "social security".to_string(),
            ],
        }
    }
}

impl BlocklistConfig {
    /// Load blocklist from JSON file, or use default if file doesn't exist
    pub fn load(path: PathBuf) -> Result<Self> {
        match std::fs::read_to_string(&path) {
            Ok(contents) => {
                let config: BlocklistConfig = serde_json::from_str(&contents)
                    .map_err(|e| anyhow!("Failed to parse blocklist.json: {}", e))?;
                println!("✅ Blocklist loaded from {:?}", path);
                Ok(config)
            }
            Err(_) => {
                // File doesn't exist, use default
                println!("⚠️  blocklist.json not found, using default blocklist");
                Ok(BlocklistConfig::default())
            }
        }
    }

    /// Check if an application name is blocked
    pub fn is_app_blocked(&self, app_name: &str) -> bool {
        let app_lower = app_name.to_lowercase();
        self.blocked_apps.iter().any(|blocked| {
            app_lower.contains(&blocked.to_lowercase())
        })
    }

    /// Check if text contains blocked keywords (case-insensitive)
    pub fn contains_blocked_keywords(&self, text: &str) -> bool {
        let text_lower = text.to_lowercase();
        self.blocked_keywords.iter().any(|keyword| {
            text_lower.contains(&keyword.to_lowercase())
        })
    }
}

/// Validate prompt text before processing
pub fn validate_prompt(text: &str) -> Result<()> {
    // Check if empty or only whitespace
    if text.trim().is_empty() {
        return Err(anyhow!("Prompt cannot be empty"));
    }

    // Check minimum length
    if text.len() < MIN_PROMPT_LENGTH {
        return Err(anyhow!("Prompt is too short (minimum {} characters)", MIN_PROMPT_LENGTH));
    }

    // Check maximum length
    if text.len() > MAX_PROMPT_LENGTH {
        return Err(anyhow!(
            "Prompt exceeds maximum length ({} characters). Current length: {}",
            MAX_PROMPT_LENGTH,
            text.len()
        ));
    }

    // Check for potential malicious content
    if contains_sql_injection(text) {
        return Err(anyhow!("Prompt contains potentially malicious SQL patterns"));
    }

    if contains_script_injection(text) {
        return Err(anyhow!("Prompt contains potentially malicious script patterns"));
    }

    Ok(())
}

/// Detect potential SQL injection attempts
fn contains_sql_injection(text: &str) -> bool {
    let sql_patterns = [
        "'; DROP TABLE",
        "'; DELETE FROM",
        "'; UPDATE ",
        "UNION SELECT",
        "OR 1=1",
        "OR '1'='1",
    ];

    let text_upper = text.to_uppercase();
    sql_patterns.iter().any(|pattern| text_upper.contains(pattern))
}

/// Detect potential script injection attempts
fn contains_script_injection(text: &str) -> bool {
    let script_patterns = [
        "<script",
        "javascript:",
        "onerror=",
        "onload=",
        "eval(",
        "alert(",
    ];

    let text_lower = text.to_lowercase();
    script_patterns.iter().any(|pattern| text_lower.contains(pattern))
}

/// Detect potential sensitive data in text
pub fn contains_sensitive_data(text: &str) -> Option<String> {
    // Credit card pattern (basic)
    if regex::Regex::new(r"\b\d{4}[\s-]?\d{4}[\s-]?\d{4}[\s-]?\d{4}\b")
        .unwrap()
        .is_match(text)
    {
        return Some("Credit card number detected".to_string());
    }

    // SSN pattern (basic US SSN)
    if regex::Regex::new(r"\b\d{3}-\d{2}-\d{4}\b")
        .unwrap()
        .is_match(text)
    {
        return Some("Social Security Number detected".to_string());
    }

    // API key patterns (common formats)
    if regex::Regex::new(r"(?i)(api[_-]?key|token|secret)[=:\s]+[a-zA-Z0-9_-]{20,}")
        .unwrap()
        .is_match(text)
    {
        return Some("API key or token detected".to_string());
    }

    // Password patterns
    if regex::Regex::new(r"(?i)(password|passwd|pwd)[=:\s]+\S+")
        .unwrap()
        .is_match(text)
    {
        return Some("Password detected".to_string());
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_prompt_normal() {
        assert!(validate_prompt("This is a normal prompt").is_ok());
        assert!(validate_prompt("Write a function to sort an array").is_ok());
    }

    #[test]
    fn test_validate_prompt_empty() {
        assert!(validate_prompt("").is_err());
        assert!(validate_prompt("   ").is_err());
    }

    #[test]
    fn test_validate_prompt_too_long() {
        let long_text = "a".repeat(MAX_PROMPT_LENGTH + 1);
        assert!(validate_prompt(&long_text).is_err());
    }

    #[test]
    fn test_sql_injection_detection() {
        assert!(validate_prompt("normal text").is_ok());
        assert!(validate_prompt("'; DROP TABLE users;").is_err());
        assert!(validate_prompt("SELECT * FROM users WHERE id = 1 OR 1=1").is_err());
    }

    #[test]
    fn test_script_injection_detection() {
        assert!(validate_prompt("normal text").is_ok());
        assert!(validate_prompt("<script>alert('xss')</script>").is_err());
        assert!(validate_prompt("javascript:void(0)").is_err());
    }

    #[test]
    fn test_blocklist_app_detection() {
        let blocklist = BlocklistConfig::default();

        assert!(blocklist.is_app_blocked("1Password"));
        assert!(blocklist.is_app_blocked("bitwarden.exe"));
        assert!(blocklist.is_app_blocked("KeePass"));
        assert!(!blocklist.is_app_blocked("VSCode"));
        assert!(!blocklist.is_app_blocked("Chrome"));
    }

    #[test]
    fn test_blocklist_keyword_detection() {
        let blocklist = BlocklistConfig::default();

        assert!(blocklist.contains_blocked_keywords("Enter your password"));
        assert!(blocklist.contains_blocked_keywords("PIN Entry Screen"));
        assert!(!blocklist.contains_blocked_keywords("This is a normal prompt"));
    }

    #[test]
    fn test_sensitive_data_detection() {
        // Credit card
        assert!(contains_sensitive_data("My card is 1234 5678 9012 3456").is_some());

        // SSN
        assert!(contains_sensitive_data("SSN: 123-45-6789").is_some());

        // API key
        assert!(contains_sensitive_data("API_KEY=abcdefghijklmnopqrstuvwxyz123456").is_some());

        // Normal text
        assert!(contains_sensitive_data("This is a normal prompt").is_none());
    }
}
