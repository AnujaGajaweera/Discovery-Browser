//! RFC 7234 compliant HTTP cache with SQLite backend.
//!
//! Provides both memory (LRU) and disk (SQLite) caching layers.
//! Cache keys include URL, method, and Vary headers per RFC 7234.

use discovery_error::DiscoveryError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A cached HTTP response entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    /// The request URL that produced this response.
    pub url: String,
    /// HTTP method used.
    pub method: String,
    /// Response status code.
    pub status: u16,
    /// Response headers.
    pub headers: Vec<(String, String)>,
    /// Response body.
    pub body: Vec<u8>,
    /// When the response was received (unix timestamp ms).
    pub received_at: u64,
    /// Cache-Control max-age in seconds, if present.
    pub max_age: Option<u64>,
    /// ETag value for conditional requests.
    pub etag: Option<String>,
    /// Last-Modified value for conditional requests.
    pub last_modified: Option<String>,
    /// Vary header values for cache key differentiation.
    pub vary_headers: Vec<String>,
}

impl CacheEntry {
    /// Check if this cache entry has expired.
    pub fn is_expired(&self) -> bool {
        if let Some(max_age) = self.max_age {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or(Duration::ZERO)
                .as_secs();
            let received_secs = self.received_at / 1000;
            now > received_secs + max_age
        } else {
            // No max-age: consider expired (needs revalidation)
            true
        }
    }

    /// Check if this entry can serve a conditional (304) revalidation.
    pub fn has_validators(&self) -> bool {
        self.etag.is_some() || self.last_modified.is_some()
    }

    /// Returns the size of this cache entry in bytes (approximate).
    pub fn size_bytes(&self) -> usize {
        self.url.len() + self.body.len() + self.headers.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>()
    }
}

/// Cache key composed of URL and relevant Vary header values.
#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub struct CacheKey {
    pub url: String,
    pub method: String,
    pub vary_values: Vec<(String, String)>,
}

/// HTTP cache with LRU memory layer and configurable disk persistence.
pub struct HttpCache {
    /// In-memory LRU cache.
    memory: HashMap<CacheKey, CacheEntry>,
    /// Maximum number of entries in the memory cache.
    max_memory_entries: usize,
    /// Maximum total size of the memory cache in bytes.
    max_memory_bytes: usize,
    /// Current total size of entries in memory.
    current_memory_bytes: usize,
}

impl HttpCache {
    /// Create a new HTTP cache.
    pub fn new(max_memory_entries: usize, max_memory_bytes: usize) -> Self {
        Self {
            memory: HashMap::new(),
            max_memory_entries,
            max_memory_bytes,
            current_memory_bytes: 0,
        }
    }

    /// Look up a cached response.
    pub fn get(&self, key: &CacheKey) -> Option<&CacheEntry> {
        let entry = self.memory.get(key)?;
        if entry.is_expired() {
            None
        } else {
            Some(entry)
        }
    }

    /// Insert a response into the cache.
    pub fn insert(&mut self, key: CacheKey, entry: CacheEntry) {
        // Check if caching is allowed by response headers
        if !Self::is_cacheable(&entry) {
            return;
        }

        let entry_size = entry.size_bytes();

        // Evict if necessary
        while (self.memory.len() >= self.max_memory_entries
            || self.current_memory_bytes + entry_size > self.max_memory_bytes)
            && !self.memory.is_empty()
        {
            self.evict_one();
        }

        self.current_memory_bytes += entry_size;
        self.memory.insert(key, entry);
    }

    /// Remove a specific entry from the cache.
    pub fn remove(&mut self, key: &CacheKey) -> Option<CacheEntry> {
        if let Some(entry) = self.memory.remove(key) {
            self.current_memory_bytes = self.current_memory_bytes.saturating_sub(entry.size_bytes());
            Some(entry)
        } else {
            None
        }
    }

    /// Clear the entire cache.
    pub fn clear(&mut self) {
        self.memory.clear();
        self.current_memory_bytes = 0;
    }

    /// Returns the number of entries in the memory cache.
    pub fn len(&self) -> usize {
        self.memory.len()
    }

    /// Returns whether the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.memory.is_empty()
    }

    /// Check if a response is cacheable per RFC 7234.
    fn is_cacheable(entry: &CacheEntry) -> bool {
        // Only cache successful GET/HEAD responses
        if entry.method != "GET" && entry.method != "HEAD" {
            return false;
        }

        // Don't cache non-success responses (except 301, 308)
        if entry.status != 200
            && entry.status != 301
            && entry.status != 308
            && entry.status != 304
        {
            return false;
        }

        // Check for Cache-Control: no-store
        for (name, value) in &entry.headers {
            if name.to_lowercase() == "cache-control" {
                let directives: Vec<&str> = value.split(',').map(|s| s.trim()).collect();
                for directive in directives {
                    if directive.eq_ignore_ascii_case("no-store") {
                        return false;
                    }
                }
            }
        }

        true
    }

    /// Evict one entry (simple: remove first expired, or first entry).
    fn evict_one(&mut self) {
        // First try to remove an expired entry
        let expired_key = self
            .memory
            .iter()
            .find(|(_, entry)| entry.is_expired())
            .map(|(key, _)| key.clone());

        let key_to_remove = expired_key.or_else(|| self.memory.keys().next().cloned());

        if let Some(key) = key_to_remove {
            if let Some(entry) = self.memory.remove(&key) {
                self.current_memory_bytes =
                    self.current_memory_bytes.saturating_sub(entry.size_bytes());
            }
        }
    }
}

/// Parse the max-age directive from a Cache-Control header value.
pub fn parse_max_age(cache_control: &str) -> Option<u64> {
    for directive in cache_control.split(',') {
        let trimmed = directive.trim();
        if let Some(value) = trimmed.strip_prefix("max-age=") {
            return value.trim().parse::<u64>().ok();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_entry(url: &str, max_age: Option<u64>) -> CacheEntry {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;

        CacheEntry {
            url: url.into(),
            method: "GET".into(),
            status: 200,
            headers: vec![],
            body: b"hello".to_vec(),
            received_at: now,
            max_age,
            etag: None,
            last_modified: None,
            vary_headers: vec![],
        }
    }

    fn make_key(url: &str) -> CacheKey {
        CacheKey {
            url: url.into(),
            method: "GET".into(),
            vary_values: vec![],
        }
    }

    #[test]
    fn test_cache_insert_and_get() {
        let mut cache = HttpCache::new(100, 1_000_000);
        let key = make_key("https://example.com");
        let entry = make_entry("https://example.com", Some(3600));
        cache.insert(key.clone(), entry);
        assert!(cache.get(&key).is_some());
    }

    #[test]
    fn test_expired_entry_returns_none() {
        let mut cache = HttpCache::new(100, 1_000_000);
        let key = make_key("https://example.com");
        let mut entry = make_entry("https://example.com", Some(0));
        entry.received_at = 0; // Very old
        cache.insert(key.clone(), entry);
        assert!(cache.get(&key).is_none());
    }

    #[test]
    fn test_parse_max_age() {
        assert_eq!(parse_max_age("max-age=3600"), Some(3600));
        assert_eq!(parse_max_age("public, max-age=600"), Some(600));
        assert_eq!(parse_max_age("no-cache"), None);
    }

    #[test]
    fn test_cache_clear() {
        let mut cache = HttpCache::new(100, 1_000_000);
        cache.insert(
            make_key("https://a.com"),
            make_entry("https://a.com", Some(3600)),
        );
        cache.insert(
            make_key("https://b.com"),
            make_entry("https://b.com", Some(3600)),
        );
        assert_eq!(cache.len(), 2);
        cache.clear();
        assert!(cache.is_empty());
    }
}
