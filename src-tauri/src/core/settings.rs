use rusqlite::Connection;
use rusqlite::Result;
use serde::{Deserialize, Serialize};

pub const DEFAULT_LLM_BASE_URL: &str = "https://ollama.com";
pub const DEFAULT_MODEL: &str = "gpt-oss:20b";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppSettings {
    pub llm_base_url: String,
    pub llm_api_key: String,
    pub llm_model: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            llm_base_url: DEFAULT_LLM_BASE_URL.into(),
            llm_api_key: String::new(),
            llm_model: DEFAULT_MODEL.into(),
        }
    }
}

impl AppSettings {
    fn key_values(&self) -> [(&'static str, &str); 3] {
        [
            ("llm_base_url", &self.llm_base_url),
            ("llm_api_key", &self.llm_api_key),
            ("llm_model", &self.llm_model),
        ]
    }
}

pub fn save(conn: &Connection, settings: &AppSettings) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )?;
    for (key, value) in settings.key_values() {
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            rusqlite::params![key, value],
        )?;
    }
    Ok(())
}

pub fn load(conn: &Connection) -> AppSettings {
    let mut settings = AppSettings::default();
    for key in ["llm_base_url", "llm_api_key", "llm_model"] {
        let value: Option<String> = conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .ok();
        match (key, value) {
            ("llm_base_url", Some(v)) => settings.llm_base_url = v,
            ("llm_api_key", Some(v)) => settings.llm_api_key = v,
            ("llm_model", Some(v)) => settings.llm_model = v,
            _ => {}
        }
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )
        .unwrap();
        conn
    }

    #[test]
    fn defaults_when_empty() {
        let got = load(&conn());
        assert_eq!(got, AppSettings::default());
        assert_eq!(got.llm_base_url, "https://ollama.com");
        assert_eq!(got.llm_api_key, "");
        assert_eq!(got.llm_model, "gpt-oss:20b");
    }

    #[test]
    fn save_then_load_roundtrip() {
        let connection = conn();
        let custom = AppSettings {
            llm_base_url: "http://localhost:11434".into(),
            llm_api_key: "sk-test".into(),
            llm_model: "llama3.2".into(),
        };
        save(&connection, &custom).unwrap();
        assert_eq!(load(&connection), custom);
    }

    /// The hotkey is no longer configurable: the trigger is fixed — a double
    /// ⌘C/⌃C. The legacy row from older databases is ignored.
    #[test]
    fn legacy_hotkey_row_is_ignored() {
        let connection = conn();
        connection
            .execute(
                "INSERT INTO settings (key, value) VALUES ('hotkey', 'Ctrl+Shift+L')",
                [],
            )
            .unwrap();
        save(&connection, &AppSettings::default()).unwrap();
        assert_eq!(load(&connection), AppSettings::default());
    }
}
