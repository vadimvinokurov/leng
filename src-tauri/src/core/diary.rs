use rusqlite::{Connection, Result};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: i64,
    pub source: String,
    pub translation: String,
    pub created_at: i64,
    pub provider: String,
}

pub struct Diary {
    conn: Connection,
}

impl Diary {
    pub fn open(path: &Path) -> Result<Self> {
        Self::migrate(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::migrate(Connection::open_in_memory()?)
    }

    fn migrate(conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS entries (
                id INTEGER PRIMARY KEY,
                source TEXT NOT NULL,
                translation TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                provider TEXT NOT NULL
            );",
        )?;
        Ok(Self { conn })
    }

    /// Access to the connection — for `settings::load/save` (diary-first rule):
    /// the only external consumer.
    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub fn insert(&self, source: &str, translation: &str, provider: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO entries (source, translation, created_at, provider) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![
                source,
                translation,
                created_at_now(),
                provider,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn latest_for(&self, source: &str) -> Result<Option<Entry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, source, translation, created_at, provider
             FROM entries WHERE source = ?1
             ORDER BY id DESC LIMIT 1",
        )?;
        rows_to_entry(&mut stmt.query([source])?)
    }

    pub fn update_translation(&self, id: i64, translation: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE entries SET translation = ?1 WHERE id = ?2",
            rusqlite::params![translation, id],
        )?;
        Ok(())
    }
}

fn created_at_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}

fn rows_to_entry(rows: &mut rusqlite::Rows<'_>) -> Result<Option<Entry>> {
    if let Some(row) = rows.next()? {
        Ok(Some(Entry {
            id: row.get(0)?,
            source: row.get(1)?,
            translation: row.get(2)?,
            created_at: row.get(3)?,
            provider: row.get(4)?,
        }))
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_and_latest_roundtrip() {
        let diary = Diary::open_in_memory().unwrap();
        diary
            .insert("overhead", "накладные расходы", "llm")
            .unwrap();
        let entry = diary.latest_for("overhead").unwrap().unwrap();
        assert_eq!(entry.source, "overhead");
        assert_eq!(entry.translation, "накладные расходы");
        assert_eq!(entry.provider, "llm");
        assert_eq!(entry.id, 1);
    }

    #[test]
    fn latest_for_unknown_source_is_none() {
        let diary = Diary::open_in_memory().unwrap();
        assert!(diary.latest_for("missing").unwrap().is_none());
    }

    #[test]
    fn duplicate_source_inserts_new_row_and_latest_wins() {
        let diary = Diary::open_in_memory().unwrap();
        let first = diary.insert("backoff", "первый смысл", "llm").unwrap();
        let second = diary.insert("backoff", "второй смысл", "llm").unwrap();
        assert_ne!(first, second);
        let latest = diary.latest_for("backoff").unwrap().unwrap();
        assert_eq!(latest.id, second);
        assert_eq!(latest.translation, "второй смысл");
    }

    #[test]
    fn long_fragment_survives() {
        let diary = Diary::open_in_memory().unwrap();
        let long = "Rolling back the deploy turned out to be harder than expected.\n".repeat(12);
        diary.insert(&long, "перевод", "llm").unwrap();
        let entry = diary.latest_for(&long).unwrap().unwrap();
        assert_eq!(entry.translation, "перевод");
        assert_eq!(entry.source, long);
    }

    #[test]
    fn update_translation_replaces_inplace() {
        let diary = Diary::open_in_memory().unwrap();
        let id = diary.insert("cache", "кэш", "llm").unwrap();
        diary.update_translation(id, "кэшировать").unwrap();
        let entry = diary.latest_for("cache").unwrap().unwrap();
        assert_eq!(entry.id, id);
        assert_eq!(entry.translation, "кэшировать");
    }
}
