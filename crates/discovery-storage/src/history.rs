//! SQLite-backed browsing history with WAL mode and FTS5 full-text search.

use discovery_error::{DiscoveryError, StorageError};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// A single history entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub visit_count: u32,
    pub last_visit_at: i64,
    pub first_visit_at: i64,
}

/// History manager backed by SQLite with FTS5 search.
pub struct HistoryStore {
    conn: Connection,
}

impl HistoryStore {
    /// Open or create the history database at the given path.
    pub fn open(db_path: &Path) -> Result<Self, DiscoveryError> {
        let conn = Connection::open(db_path).map_err(|e| {
            DiscoveryError::Storage(StorageError::Sqlite(e.to_string()))
        })?;

        // Enable WAL mode for concurrent reads
        conn.execute_batch("PRAGMA journal_mode=WAL;").map_err(|e| {
            DiscoveryError::Storage(StorageError::Sqlite(e.to_string()))
        })?;

        // Create tables
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                url TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL DEFAULT '',
                visit_count INTEGER NOT NULL DEFAULT 1,
                last_visit_at INTEGER NOT NULL,
                first_visit_at INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_history_last_visit
                ON history(last_visit_at DESC);

            CREATE INDEX IF NOT EXISTS idx_history_visit_count
                ON history(visit_count DESC);

            CREATE VIRTUAL TABLE IF NOT EXISTS history_fts
                USING fts5(url, title, content=history, content_rowid=id);

            CREATE TRIGGER IF NOT EXISTS history_ai AFTER INSERT ON history BEGIN
                INSERT INTO history_fts(rowid, url, title) VALUES (new.id, new.url, new.title);
            END;

            CREATE TRIGGER IF NOT EXISTS history_ad AFTER DELETE ON history BEGIN
                INSERT INTO history_fts(history_fts, rowid, url, title)
                    VALUES('delete', old.id, old.url, old.title);
            END;

            CREATE TRIGGER IF NOT EXISTS history_au AFTER UPDATE ON history BEGIN
                INSERT INTO history_fts(history_fts, rowid, url, title)
                    VALUES('delete', old.id, old.url, old.title);
                INSERT INTO history_fts(rowid, url, title) VALUES (new.id, new.url, new.title);
            END;"
        )
        .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;

        Ok(Self { conn })
    }

    /// Open an in-memory history store (for testing).
    pub fn open_in_memory() -> Result<Self, DiscoveryError> {
        let conn = Connection::open_in_memory().map_err(|e| {
            DiscoveryError::Storage(StorageError::Sqlite(e.to_string()))
        })?;

        let store = Self { conn };
        // Re-run schema creation on the in-memory DB
        store.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                url TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL DEFAULT '',
                visit_count INTEGER NOT NULL DEFAULT 1,
                last_visit_at INTEGER NOT NULL,
                first_visit_at INTEGER NOT NULL
            );"
        ).map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;

        Ok(store)
    }

    /// Record a page visit. If the URL already exists, increment visit count.
    pub fn record_visit(&self, url: &str, title: &str) -> Result<(), DiscoveryError> {
        let now = chrono::Utc::now().timestamp();

        self.conn
            .execute(
                "INSERT INTO history (url, title, visit_count, last_visit_at, first_visit_at)
                 VALUES (?1, ?2, 1, ?3, ?3)
                 ON CONFLICT(url) DO UPDATE SET
                     title = ?2,
                     visit_count = visit_count + 1,
                     last_visit_at = ?3",
                params![url, title, now],
            )
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;

        Ok(())
    }

    /// Get recent history entries, newest first.
    pub fn get_recent(&self, limit: u32) -> Result<Vec<HistoryEntry>, DiscoveryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, url, title, visit_count, last_visit_at, first_visit_at
                 FROM history
                 ORDER BY last_visit_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;

        let entries = stmt
            .query_map(params![limit], |row| {
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    url: row.get(1)?,
                    title: row.get(2)?,
                    visit_count: row.get(3)?,
                    last_visit_at: row.get(4)?,
                    first_visit_at: row.get(5)?,
                })
            })
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?
            .filter_map(|entry| entry.ok())
            .collect();

        Ok(entries)
    }

    /// Search history using FTS5 full-text search.
    pub fn search(&self, query: &str, limit: u32) -> Result<Vec<HistoryEntry>, DiscoveryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT h.id, h.url, h.title, h.visit_count, h.last_visit_at, h.first_visit_at
                 FROM history h
                 JOIN history_fts fts ON h.id = fts.rowid
                 WHERE history_fts MATCH ?1
                 ORDER BY rank
                 LIMIT ?2",
            )
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;

        let entries = stmt
            .query_map(params![query, limit], |row| {
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    url: row.get(1)?,
                    title: row.get(2)?,
                    visit_count: row.get(3)?,
                    last_visit_at: row.get(4)?,
                    first_visit_at: row.get(5)?,
                })
            })
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?
            .filter_map(|entry| entry.ok())
            .collect();

        Ok(entries)
    }

    /// Delete a history entry by ID.
    pub fn delete(&self, id: i64) -> Result<(), DiscoveryError> {
        self.conn
            .execute("DELETE FROM history WHERE id = ?1", params![id])
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;
        Ok(())
    }

    /// Delete all history entries.
    pub fn clear(&self) -> Result<(), DiscoveryError> {
        self.conn
            .execute_batch("DELETE FROM history;")
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;
        Ok(())
    }

    /// Get the total number of history entries.
    pub fn count(&self) -> Result<u64, DiscoveryError> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM history", [], |row| row.get(0))
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;
        Ok(count as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_record_and_retrieve() {
        let store = HistoryStore::open_in_memory().unwrap();
        store.record_visit("https://example.com", "Example").unwrap();
        let recent = store.get_recent(10).unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].url, "https://example.com");
        assert_eq!(recent[0].title, "Example");
        assert_eq!(recent[0].visit_count, 1);
    }

    #[test]
    fn test_multiple_visits_increment_count() {
        let store = HistoryStore::open_in_memory().unwrap();
        store.record_visit("https://example.com", "Example").unwrap();
        store.record_visit("https://example.com", "Example - Updated").unwrap();
        let recent = store.get_recent(10).unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].visit_count, 2);
        assert_eq!(recent[0].title, "Example - Updated");
    }

    #[test]
    fn test_delete_entry() {
        let store = HistoryStore::open_in_memory().unwrap();
        store.record_visit("https://example.com", "Example").unwrap();
        let recent = store.get_recent(10).unwrap();
        store.delete(recent[0].id).unwrap();
        assert_eq!(store.count().unwrap(), 0);
    }

    #[test]
    fn test_clear_all() {
        let store = HistoryStore::open_in_memory().unwrap();
        store.record_visit("https://a.com", "A").unwrap();
        store.record_visit("https://b.com", "B").unwrap();
        store.clear().unwrap();
        assert_eq!(store.count().unwrap(), 0);
    }
}
