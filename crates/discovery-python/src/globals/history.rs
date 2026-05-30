//! `history` global — session history navigation (pushState / replaceState).
//!
//! Distinct from `TabNavigationSession` (which lives in discovery-browser):
//! this is the Python-visible History API exposed to page scripts.
//! Push/replace state messages are sent via IPC to the Browser process.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A single history state entry (HTML5 History API).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub state: Value,
    pub title: String,
    pub url: String,
}

/// The `history` global — Python-accessible History API.
#[derive(Debug, Clone)]
pub struct HistoryGlobal {
    entries: Vec<HistoryEntry>,
    current_index: usize,
}

impl HistoryGlobal {
    pub fn new(initial_url: &str) -> Self {
        Self {
            entries: vec![HistoryEntry {
                state: Value::Null,
                title: String::new(),
                url: initial_url.to_string(),
            }],
            current_index: 0,
        }
    }

    /// `history.length`
    pub fn length(&self) -> usize {
        self.entries.len()
    }

    /// `history.state` — the state object of the current entry.
    pub fn state(&self) -> &Value {
        &self.entries[self.current_index].state
    }

    /// `history.pushState(state, title, url)` — add a new history entry.
    pub fn push_state(&mut self, state: Value, title: &str, url: &str) {
        // Truncate forward entries
        self.entries.truncate(self.current_index + 1);
        self.entries.push(HistoryEntry {
            state,
            title: title.to_string(),
            url: url.to_string(),
        });
        self.current_index = self.entries.len() - 1;
        tracing::debug!("history.pushState(url={})", url);
        // In production: sends ContentToBrowser::HistoryPushState { url }
    }

    /// `history.replaceState(state, title, url)` — update the current entry.
    pub fn replace_state(&mut self, state: Value, title: &str, url: &str) {
        if let Some(entry) = self.entries.get_mut(self.current_index) {
            entry.state = state;
            entry.title = title.to_string();
            entry.url = url.to_string();
        }
        tracing::debug!("history.replaceState(url={})", url);
    }

    /// `history.back()` — go to the previous entry.
    pub fn back(&mut self) {
        if self.current_index > 0 {
            self.current_index -= 1;
            tracing::debug!("history.back() → {}", self.entries[self.current_index].url);
        }
    }

    /// `history.forward()` — go to the next entry.
    pub fn forward(&mut self) {
        if self.current_index + 1 < self.entries.len() {
            self.current_index += 1;
            tracing::debug!("history.forward() → {}", self.entries[self.current_index].url);
        }
    }

    /// `history.go(delta)` — navigate by relative offset.
    pub fn go(&mut self, delta: i64) {
        let new_index = self.current_index as i64 + delta;
        if new_index >= 0 && (new_index as usize) < self.entries.len() {
            self.current_index = new_index as usize;
        }
    }

    /// Current URL (derived from current entry).
    pub fn current_url(&self) -> &str {
        &self.entries[self.current_index].url
    }
}

impl Default for HistoryGlobal {
    fn default() -> Self {
        Self::new("about:blank")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_push_and_back() {
        let mut h = HistoryGlobal::new("https://a.com");
        h.push_state(Value::Null, "", "https://b.com");
        h.push_state(Value::Null, "", "https://c.com");
        assert_eq!(h.length(), 3);
        h.back();
        assert_eq!(h.current_url(), "https://b.com");
    }

    #[test]
    fn test_replace_state() {
        let mut h = HistoryGlobal::new("https://a.com");
        h.replace_state(Value::Bool(true), "New", "https://a.com?v=2");
        assert_eq!(h.current_url(), "https://a.com?v=2");
        assert_eq!(h.length(), 1);
    }

    #[test]
    fn test_go_delta() {
        let mut h = HistoryGlobal::new("https://a.com");
        h.push_state(Value::Null, "", "https://b.com");
        h.push_state(Value::Null, "", "https://c.com");
        h.go(-2);
        assert_eq!(h.current_url(), "https://a.com");
        h.go(1);
        assert_eq!(h.current_url(), "https://b.com");
    }
}
