//! Per-origin localStorage implementation backed by SQLite.
//!
//! Each origin gets isolated key-value storage with a 5MB quota.
//! Uses LRU eviction when quota is exceeded.

use discovery_error::{DiscoveryError, Origin, StorageError};
use rusqlite::{params, Connection};
use std::path::Path;

/// Per-origin localStorage backed by SQLite.
pub struct LocalStorage {
    conn: Connection,
    /// Maximum storage per origin in bytes.
    quota_bytes: u64,
}

impl LocalStorage {
    /// Open or create the localStorage database.
    pub fn open(db_path: &Path) -> Result<Self, DiscoveryError> {
        let conn = Connection::open(db_path).map_err(|e| {
            DiscoveryError::Storage(StorageError::Sqlite(e.to_string()))
        })?;

        conn.execute_batch(
            "PRAGMA journal_mode=WAL;

             CREATE TABLE IF NOT EXISTS local_storage (
                 origin TEXT NOT NULL,
                 key TEXT NOT NULL,
                 value TEXT NOT NULL,
                 last_accessed INTEGER NOT NULL,
                 PRIMARY KEY (origin, key)
             );

             CREATE INDEX IF NOT EXISTS idx_ls_origin
                 ON local_storage(origin);"
        )
        .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;

        Ok(Self {
            conn,
            quota_bytes: 5 * 1024 * 1024, // 5MB
        })
    }

    /// Open in-memory store for testing.
    pub fn open_in_memory() -> Result<Self, DiscoveryError> {
        let conn = Connection::open_in_memory().map_err(|e| {
            DiscoveryError::Storage(StorageError::Sqlite(e.to_string()))
        })?;

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS local_storage (
                 origin TEXT NOT NULL,
                 key TEXT NOT NULL,
                 value TEXT NOT NULL,
                 last_accessed INTEGER NOT NULL,
                 PRIMARY KEY (origin, key)
             );"
        )
        .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;

        Ok(Self {
            conn,
            quota_bytes: 5 * 1024 * 1024,
        })
    }

    /// Get a value by key for the given origin.
    pub fn get_item(&self, origin: &Origin, key: &str) -> Result<Option<String>, DiscoveryError> {
        let origin_str = origin.to_string_representation();
        let now = chrono::Utc::now().timestamp();

        // Update last_accessed
        self.conn
            .execute(
                "UPDATE local_storage SET last_accessed = ?3 WHERE origin = ?1 AND key = ?2",
                params![origin_str, key, now],
            )
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;

        let result = self.conn.query_row(
            "SELECT value FROM local_storage WHERE origin = ?1 AND key = ?2",
            params![origin_str, key],
            |row| row.get::<_, String>(0),
        );

        match result {
            Ok(value) => Ok(Some(value)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(DiscoveryError::Storage(StorageError::Sqlite(e.to_string()))),
        }
    }

    /// Set a value for the given origin. Enforces quota with LRU eviction.
    pub fn set_item(
        &self,
        origin: &Origin,
        key: &str,
        value: &str,
    ) -> Result<(), DiscoveryError> {
        let origin_str = origin.to_string_representation();
        let now = chrono::Utc::now().timestamp();

        // Check current usage for this origin
        let current_usage = self.usage_bytes(origin)?;
        let new_value_size = key.len() as u64 + value.len() as u64;

        // If over quota, evict LRU entries
        if current_usage + new_value_size > self.quota_bytes {
            let needed = (current_usage + new_value_size).saturating_sub(self.quota_bytes);
            self.evict_lru(origin, needed)?;

            // Re-check
            let usage_after = self.usage_bytes(origin)?;
            if usage_after + new_value_size > self.quota_bytes {
                return Err(DiscoveryError::Storage(StorageError::QuotaExceeded {
                    origin: origin_str,
                    used_bytes: usage_after,
                    max_bytes: self.quota_bytes,
                }));
            }
        }

        self.conn
            .execute(
                "INSERT OR REPLACE INTO local_storage (origin, key, value, last_accessed)
                 VALUES (?1, ?2, ?3, ?4)",
                params![origin_str, key, value, now],
            )
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;

        Ok(())
    }

    /// Remove a key-value pair.
    pub fn remove_item(&self, origin: &Origin, key: &str) -> Result<(), DiscoveryError> {
        let origin_str = origin.to_string_representation();
        self.conn
            .execute(
                "DELETE FROM local_storage WHERE origin = ?1 AND key = ?2",
                params![origin_str, key],
            )
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;
        Ok(())
    }

    /// Clear all data for an origin.
    pub fn clear(&self, origin: &Origin) -> Result<(), DiscoveryError> {
        let origin_str = origin.to_string_representation();
        self.conn
            .execute(
                "DELETE FROM local_storage WHERE origin = ?1",
                params![origin_str],
            )
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;
        Ok(())
    }

    /// Get number of keys stored for an origin.
    pub fn length(&self, origin: &Origin) -> Result<u32, DiscoveryError> {
        let origin_str = origin.to_string_representation();
        let count: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM local_storage WHERE origin = ?1",
                params![origin_str],
                |row| row.get(0),
            )
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;
        Ok(count as u32)
    }

    /// Get the key at a given index for an origin.
    pub fn key(&self, origin: &Origin, index: u32) -> Result<Option<String>, DiscoveryError> {
        let origin_str = origin.to_string_representation();
        let result = self.conn.query_row(
            "SELECT key FROM local_storage WHERE origin = ?1 ORDER BY key LIMIT 1 OFFSET ?2",
            params![origin_str, index],
            |row| row.get::<_, String>(0),
        );

        match result {
            Ok(key) => Ok(Some(key)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(DiscoveryError::Storage(StorageError::Sqlite(e.to_string()))),
        }
    }

    /// Calculate total storage usage for an origin in bytes.
    fn usage_bytes(&self, origin: &Origin) -> Result<u64, DiscoveryError> {
        let origin_str = origin.to_string_representation();
        let total: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(LENGTH(key) + LENGTH(value)), 0) FROM local_storage WHERE origin = ?1",
                params![origin_str],
                |row| row.get(0),
            )
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;
        Ok(total as u64)
    }

    /// Evict LRU entries until at least `needed_bytes` are freed.
    fn evict_lru(&self, origin: &Origin, needed_bytes: u64) -> Result<(), DiscoveryError> {
        let origin_str = origin.to_string_representation();
        let mut freed: u64 = 0;

        let mut stmt = self
            .conn
            .prepare(
                "SELECT key, LENGTH(key) + LENGTH(value) as size
                 FROM local_storage
                 WHERE origin = ?1
                 ORDER BY last_accessed ASC",
            )
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;

        let keys_to_delete: Vec<String> = stmt
            .query_map(params![origin_str], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as u64))
            })
            .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?
            .filter_map(|r| r.ok())
            .take_while(|(_key, size)| {
                if freed >= needed_bytes {
                    return false;
                }
                freed += size;
                true
            })
            .map(|(key, _)| key)
            .collect();

        for key in &keys_to_delete {
            self.conn
                .execute(
                    "DELETE FROM local_storage WHERE origin = ?1 AND key = ?2",
                    params![origin_str, key],
                )
                .map_err(|e| DiscoveryError::Storage(StorageError::Sqlite(e.to_string())))?;
        }

        tracing::debug!(
            "Evicted {} entries for origin {}, freed ~{} bytes",
            keys_to_delete.len(),
            origin_str,
            freed
        );

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_origin() -> Origin {
        Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        }
    }

    #[test]
    fn test_set_and_get() {
        let store = LocalStorage::open_in_memory().unwrap();
        store.set_item(&test_origin(), "key1", "value1").unwrap();
        let val = store.get_item(&test_origin(), "key1").unwrap();
        assert_eq!(val.as_deref(), Some("value1"));
    }

    #[test]
    fn test_get_nonexistent() {
        let store = LocalStorage::open_in_memory().unwrap();
        let val = store.get_item(&test_origin(), "missing").unwrap();
        assert!(val.is_none());
    }

    #[test]
    fn test_remove_item() {
        let store = LocalStorage::open_in_memory().unwrap();
        store.set_item(&test_origin(), "key", "val").unwrap();
        store.remove_item(&test_origin(), "key").unwrap();
        assert!(store.get_item(&test_origin(), "key").unwrap().is_none());
    }

    #[test]
    fn test_clear_origin() {
        let store = LocalStorage::open_in_memory().unwrap();
        store.set_item(&test_origin(), "a", "1").unwrap();
        store.set_item(&test_origin(), "b", "2").unwrap();
        store.clear(&test_origin()).unwrap();
        assert_eq!(store.length(&test_origin()).unwrap(), 0);
    }

    #[test]
    fn test_origin_isolation() {
        let store = LocalStorage::open_in_memory().unwrap();
        let origin_a = test_origin();
        let origin_b = Origin {
            scheme: "https".into(),
            host: "other.com".into(),
            port: 443,
        };
        store.set_item(&origin_a, "key", "a-value").unwrap();
        store.set_item(&origin_b, "key", "b-value").unwrap();
        assert_eq!(
            store.get_item(&origin_a, "key").unwrap().as_deref(),
            Some("a-value")
        );
        assert_eq!(
            store.get_item(&origin_b, "key").unwrap().as_deref(),
            Some("b-value")
        );
    }
}
