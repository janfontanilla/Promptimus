use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

/// Represents a single prompt optimization history entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptHistory {
    pub id: String,
    pub timestamp: i64,
    pub original_text: String,
    pub optimized_text: String,
    pub domain: String,
    pub confidence: f32,
    pub rationale: String,
    pub application: String,
    pub accepted: bool,
}

/// Thread-safe database wrapper
#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    /// Initialize database with schema
    pub fn init(db_path: PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
        let conn = Connection::open(db_path)?;

        // Create main prompts table
        conn.execute(
            "CREATE TABLE IF NOT EXISTS prompts (
                id TEXT PRIMARY KEY,
                timestamp INTEGER NOT NULL,
                original_text TEXT NOT NULL,
                optimized_text TEXT NOT NULL,
                domain TEXT NOT NULL,
                confidence REAL,
                rationale TEXT,
                application TEXT,
                accepted INTEGER DEFAULT 0,
                created_at INTEGER DEFAULT (strftime('%s', 'now'))
            )",
            [],
        )?;

        // Create indexes for common queries
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_timestamp ON prompts(timestamp DESC)",
            [],
        )?;

        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_domain ON prompts(domain)",
            [],
        )?;

        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_application ON prompts(application)",
            [],
        )?;

        // Create FTS5 virtual table for full-text search
        conn.execute(
            "CREATE VIRTUAL TABLE IF NOT EXISTS prompts_fts USING fts5(
                original_text,
                optimized_text,
                content='prompts',
                content_rowid='rowid'
            )",
            [],
        )?;

        // Create triggers to keep FTS in sync
        conn.execute(
            "CREATE TRIGGER IF NOT EXISTS prompts_ai AFTER INSERT ON prompts BEGIN
                INSERT INTO prompts_fts(rowid, original_text, optimized_text)
                VALUES (new.rowid, new.original_text, new.optimized_text);
            END",
            [],
        )?;

        conn.execute(
            "CREATE TRIGGER IF NOT EXISTS prompts_ad AFTER DELETE ON prompts BEGIN
                DELETE FROM prompts_fts WHERE rowid = old.rowid;
            END",
            [],
        )?;

        conn.execute(
            "CREATE TRIGGER IF NOT EXISTS prompts_au AFTER UPDATE ON prompts BEGIN
                UPDATE prompts_fts SET
                    original_text = new.original_text,
                    optimized_text = new.optimized_text
                WHERE rowid = new.rowid;
            END",
            [],
        )?;

        Ok(Database {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Save a new optimization to history
    pub fn save_optimization(&self, history: &PromptHistory) -> Result<(), Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap();

        conn.execute(
            "INSERT INTO prompts (
                id, timestamp, original_text, optimized_text,
                domain, confidence, rationale, application, accepted
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                &history.id,
                history.timestamp,
                &history.original_text,
                &history.optimized_text,
                &history.domain,
                history.confidence,
                &history.rationale,
                &history.application,
                if history.accepted { 1 } else { 0 }
            ],
        )?;

        Ok(())
    }

    /// Get recent optimizations with limit
    pub fn get_recent(&self, limit: usize) -> Result<Vec<PromptHistory>, Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap();

        let mut stmt = conn.prepare(
            "SELECT id, timestamp, original_text, optimized_text, domain,
                    confidence, rationale, application, accepted
             FROM prompts
             ORDER BY timestamp DESC
             LIMIT ?1"
        )?;

        let rows = stmt.query_map([limit], |row| {
            Ok(PromptHistory {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                original_text: row.get(2)?,
                optimized_text: row.get(3)?,
                domain: row.get(4)?,
                confidence: row.get(5)?,
                rationale: row.get(6)?,
                application: row.get(7)?,
                accepted: row.get::<_, i32>(8)? != 0,
            })
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }

        Ok(results)
    }

    /// Full-text search across original and optimized prompts
    pub fn search(&self, query: &str) -> Result<Vec<PromptHistory>, Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap();

        let mut stmt = conn.prepare(
            "SELECT p.id, p.timestamp, p.original_text, p.optimized_text, p.domain,
                    p.confidence, p.rationale, p.application, p.accepted
             FROM prompts p
             INNER JOIN prompts_fts fts ON p.rowid = fts.rowid
             WHERE prompts_fts MATCH ?1
             ORDER BY p.timestamp DESC"
        )?;

        let rows = stmt.query_map([query], |row| {
            Ok(PromptHistory {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                original_text: row.get(2)?,
                optimized_text: row.get(3)?,
                domain: row.get(4)?,
                confidence: row.get(5)?,
                rationale: row.get(6)?,
                application: row.get(7)?,
                accepted: row.get::<_, i32>(8)? != 0,
            })
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }

        Ok(results)
    }

    /// Get optimizations filtered by domain
    pub fn get_by_domain(&self, domain: &str) -> Result<Vec<PromptHistory>, Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap();

        let mut stmt = conn.prepare(
            "SELECT id, timestamp, original_text, optimized_text, domain,
                    confidence, rationale, application, accepted
             FROM prompts
             WHERE domain = ?1
             ORDER BY timestamp DESC"
        )?;

        let rows = stmt.query_map([domain], |row| {
            Ok(PromptHistory {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                original_text: row.get(2)?,
                optimized_text: row.get(3)?,
                domain: row.get(4)?,
                confidence: row.get(5)?,
                rationale: row.get(6)?,
                application: row.get(7)?,
                accepted: row.get::<_, i32>(8)? != 0,
            })
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }

        Ok(results)
    }

    /// Get optimizations filtered by application
    pub fn get_by_application(&self, application: &str) -> Result<Vec<PromptHistory>, Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap();

        let mut stmt = conn.prepare(
            "SELECT id, timestamp, original_text, optimized_text, domain,
                    confidence, rationale, application, accepted
             FROM prompts
             WHERE application = ?1
             ORDER BY timestamp DESC"
        )?;

        let rows = stmt.query_map([application], |row| {
            Ok(PromptHistory {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                original_text: row.get(2)?,
                optimized_text: row.get(3)?,
                domain: row.get(4)?,
                confidence: row.get(5)?,
                rationale: row.get(6)?,
                application: row.get(7)?,
                accepted: row.get::<_, i32>(8)? != 0,
            })
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }

        Ok(results)
    }

    /// Get count of total optimizations
    pub fn get_total_count(&self) -> Result<usize, Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap();

        let count: usize = conn.query_row(
            "SELECT COUNT(*) FROM prompts",
            [],
            |row| row.get(0)
        )?;

        Ok(count)
    }

    /// Delete a single optimization by ID
    pub fn delete_by_id(&self, id: &str) -> Result<(), Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap();

        conn.execute("DELETE FROM prompts WHERE id = ?1", [id])?;

        Ok(())
    }

    /// Export all optimizations as JSON
    pub fn export_all(&self) -> Result<String, Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap();

        let mut stmt = conn.prepare(
            "SELECT id, timestamp, original_text, optimized_text, domain,
                    confidence, rationale, application, accepted
             FROM prompts
             ORDER BY timestamp DESC"
        )?;

        let rows = stmt.query_map([], |row| {
            Ok(PromptHistory {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                original_text: row.get(2)?,
                optimized_text: row.get(3)?,
                domain: row.get(4)?,
                confidence: row.get(5)?,
                rationale: row.get(6)?,
                application: row.get(7)?,
                accepted: row.get::<_, i32>(8)? != 0,
            })
        })?;

        let mut results = Vec::new();
        for row in rows {
            results.push(row?);
        }

        let json = serde_json::to_string_pretty(&results)?;
        Ok(json)
    }

    /// Clear all history (dangerous operation)
    pub fn clear_all(&self) -> Result<(), Box<dyn std::error::Error>> {
        let conn = self.conn.lock().unwrap();

        conn.execute("DELETE FROM prompts", [])?;

        Ok(())
    }
}

/// Helper function to generate a new unique ID
pub fn generate_id() -> String {
    Uuid::new_v4().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_database_init() {
        let db = Database::init(PathBuf::from(":memory:")).unwrap();
        assert!(db.get_total_count().unwrap() == 0);
    }

    #[test]
    fn test_save_and_retrieve() {
        let db = Database::init(PathBuf::from(":memory:")).unwrap();

        let history = PromptHistory {
            id: generate_id(),
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs() as i64,
            original_text: "test prompt".to_string(),
            optimized_text: "optimized test prompt".to_string(),
            domain: "code".to_string(),
            confidence: 0.95,
            rationale: "Added clarity".to_string(),
            application: "vscode".to_string(),
            accepted: true,
        };

        db.save_optimization(&history).unwrap();

        let recent = db.get_recent(10).unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].original_text, "test prompt");
    }

    #[test]
    fn test_full_text_search() {
        let db = Database::init(PathBuf::from(":memory:")).unwrap();

        let history1 = PromptHistory {
            id: generate_id(),
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs() as i64,
            original_text: "write a Python function".to_string(),
            optimized_text: "create a Python function to calculate".to_string(),
            domain: "code".to_string(),
            confidence: 0.90,
            rationale: "Clarified intent".to_string(),
            application: "vscode".to_string(),
            accepted: true,
        };

        db.save_optimization(&history1).unwrap();

        let results = db.search("Python").unwrap();
        assert_eq!(results.len(), 1);
    }
}
