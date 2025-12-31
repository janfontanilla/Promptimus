use keyring::Entry;
use anyhow::{Result, anyhow};

const SERVICE_NAME: &str = "com.promptimus.app";
const USERNAME: &str = "groq_api_key";

/// Store API key securely in OS keychain
pub fn store_api_key(api_key: &str) -> Result<()> {
    if api_key.trim().is_empty() {
        return Err(anyhow!("API key cannot be empty"));
    }

    let entry = Entry::new(SERVICE_NAME, USERNAME)
        .map_err(|e| anyhow!("Failed to create keychain entry: {}", e))?;

    entry.set_password(api_key)
        .map_err(|e| anyhow!("Failed to store API key in keychain: {}", e))?;

    println!("✅ API key stored securely in OS keychain");
    Ok(())
}

/// Retrieve API key from OS keychain
pub fn retrieve_api_key() -> Result<String> {
    let entry = Entry::new(SERVICE_NAME, USERNAME)
        .map_err(|e| anyhow!("Failed to create keychain entry: {}", e))?;

    let password = entry.get_password()
        .map_err(|e| anyhow!("Failed to retrieve API key from keychain: {}. Please set your API key in Settings.", e))?;

    if password.trim().is_empty() {
        return Err(anyhow!("Retrieved API key is empty"));
    }

    Ok(password)
}

/// Delete API key from OS keychain
pub fn delete_api_key() -> Result<()> {
    let entry = Entry::new(SERVICE_NAME, USERNAME)
        .map_err(|e| anyhow!("Failed to create keychain entry: {}", e))?;

    entry.delete_password()
        .map_err(|e| anyhow!("Failed to delete API key from keychain: {}", e))?;

    println!("✅ API key deleted from OS keychain");
    Ok(())
}

/// Check if API key exists in keychain
pub fn has_api_key() -> bool {
    match retrieve_api_key() {
        Ok(key) => !key.trim().is_empty(),
        Err(_) => false,
    }
}

/// Migrate from .env file to keychain (one-time migration helper)
pub fn migrate_from_env() -> Result<()> {
    // Try to read from .env file
    if let Ok(api_key) = std::env::var("GROQ_API_KEY") {
        if !api_key.trim().is_empty() && !has_api_key() {
            println!("🔄 Migrating API key from .env to OS keychain...");
            store_api_key(&api_key)?;
            println!("✅ Migration complete! You can now remove GROQ_API_KEY from .env");
            return Ok(());
        }
    }

    // No migration needed
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_store_and_retrieve() {
        let test_key = "test-api-key-12345";

        // Clean up first
        let _ = delete_api_key();

        // Store
        assert!(store_api_key(test_key).is_ok());

        // Retrieve
        let retrieved = retrieve_api_key().unwrap();
        assert_eq!(retrieved, test_key);

        // Clean up
        assert!(delete_api_key().is_ok());
    }

    #[test]
    fn test_has_api_key() {
        // Clean up first
        let _ = delete_api_key();

        // Should not have key
        assert!(!has_api_key());

        // Store key
        store_api_key("test-key").unwrap();

        // Should have key
        assert!(has_api_key());

        // Clean up
        delete_api_key().unwrap();
    }

    #[test]
    fn test_empty_key_rejected() {
        assert!(store_api_key("").is_err());
        assert!(store_api_key("   ").is_err());
    }
}
