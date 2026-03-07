//! Navigation state management — back/forward stack, URL bar, search.

use url::Url;

/// Per-tab navigation state with back/forward stack.
#[derive(Debug, Clone)]
pub struct NavigationEntry {
    pub url: Url,
    pub title: String,
    pub timestamp: i64,
}

/// Global navigation state.
pub struct NavigationState {
    /// Sessions indexed by tab id.
    sessions: std::collections::HashMap<u64, TabNavigationSession>,
}

/// Per-tab navigation session with back/forward stack.
pub struct TabNavigationSession {
    pub entries: Vec<NavigationEntry>,
    pub current_index: usize,
}

impl NavigationState {
    pub fn new() -> Self {
        Self {
            sessions: std::collections::HashMap::new(),
        }
    }

    /// Get or create a navigation session for a tab.
    pub fn session_for(&mut self, tab_id: u64) -> &mut TabNavigationSession {
        self.sessions
            .entry(tab_id)
            .or_insert_with(TabNavigationSession::new)
    }

    /// Remove the navigation session for a closed tab.
    pub fn remove_session(&mut self, tab_id: u64) {
        self.sessions.remove(&tab_id);
    }
}

impl Default for NavigationState {
    fn default() -> Self {
        Self::new()
    }
}

impl TabNavigationSession {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            current_index: 0,
        }
    }

    /// Navigate to a new URL, truncating forward history.
    pub fn navigate(&mut self, url: Url, title: &str) {
        // Truncate forward history
        if self.current_index + 1 < self.entries.len() {
            self.entries.truncate(self.current_index + 1);
        }

        self.entries.push(NavigationEntry {
            url,
            title: title.into(),
            timestamp: chrono::Utc::now().timestamp(),
        });
        self.current_index = self.entries.len() - 1;
    }

    /// Go back one entry. Returns the URL to navigate to.
    pub fn go_back(&mut self) -> Option<&NavigationEntry> {
        if self.current_index > 0 {
            self.current_index -= 1;
            self.entries.get(self.current_index)
        } else {
            None
        }
    }

    /// Go forward one entry.
    pub fn go_forward(&mut self) -> Option<&NavigationEntry> {
        if self.current_index + 1 < self.entries.len() {
            self.current_index += 1;
            self.entries.get(self.current_index)
        } else {
            None
        }
    }

    /// Can we go back?
    pub fn can_go_back(&self) -> bool {
        self.current_index > 0
    }

    /// Can we go forward?
    pub fn can_go_forward(&self) -> bool {
        self.current_index + 1 < self.entries.len()
    }

    /// Get the current entry.
    pub fn current(&self) -> Option<&NavigationEntry> {
        self.entries.get(self.current_index)
    }
}

impl Default for TabNavigationSession {
    fn default() -> Self {
        Self::new()
    }
}
