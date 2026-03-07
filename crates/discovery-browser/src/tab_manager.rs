//! Tab manager — content process lifecycle: spawn, monitor, kill, recover.

use discovery_error::DiscoveryError;
use discovery_ipc::TabId;
use std::collections::HashMap;

/// State of a single tab.
#[derive(Debug, Clone)]
pub struct TabState {
    pub id: TabId,
    pub url: String,
    pub title: String,
    pub status: TabStatus,
    pub pinned: bool,
}

/// Tab lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabStatus {
    Loading,
    Ready,
    Crashed,
    Closing,
}

/// Manages all browser tabs and their associated content processes.
pub struct TabManager {
    tabs: HashMap<TabId, TabState>,
    active_tab: Option<TabId>,
    next_id: u64,
    tab_order: Vec<TabId>,
}

impl TabManager {
    pub fn new() -> Self {
        Self {
            tabs: HashMap::new(),
            active_tab: None,
            next_id: 1,
            tab_order: Vec::new(),
        }
    }

    /// Create a new tab and spawn its content process.
    pub fn create_tab(&mut self, url: &str) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;

        let tab = TabState {
            id,
            url: url.to_string(),
            title: "New Tab".into(),
            status: TabStatus::Loading,
            pinned: false,
        };

        tracing::info!("Tab created: {} → {}", id.0, url);
        self.tab_order.push(id);
        self.tabs.insert(id, tab);

        if self.active_tab.is_none() {
            self.active_tab = Some(id);
        }

        // In production: spawn content process via Command::new(content_binary)
        // and establish IPC channel

        id
    }

    /// Close a tab and kill its content process.
    pub fn close_tab(&mut self, id: TabId) -> Result<(), DiscoveryError> {
        if let Some(tab) = self.tabs.get_mut(&id) {
            tab.status = TabStatus::Closing;
            tracing::info!("Tab closing: {} ({})", id.0, tab.url);
        }

        self.tabs.remove(&id);
        self.tab_order.retain(|t| *t != id);

        // Update active tab
        if self.active_tab == Some(id) {
            self.active_tab = self.tab_order.last().copied();
        }

        Ok(())
    }

    /// Switch to a tab.
    pub fn activate_tab(&mut self, id: TabId) {
        if self.tabs.contains_key(&id) {
            self.active_tab = Some(id);
            tracing::debug!("Active tab: {}", id.0);
        }
    }

    /// Get the currently active tab.
    pub fn active_tab(&self) -> Option<&TabState> {
        self.active_tab.and_then(|id| self.tabs.get(&id))
    }

    /// Get a tab by ID.
    pub fn get_tab(&self, id: TabId) -> Option<&TabState> {
        self.tabs.get(&id)
    }

    /// Get a mutable tab by ID.
    pub fn get_tab_mut(&mut self, id: TabId) -> Option<&mut TabState> {
        self.tabs.get_mut(&id)
    }

    /// Get all tab URLs (for session save).
    pub fn all_urls(&self) -> Vec<String> {
        self.tab_order
            .iter()
            .filter_map(|id| self.tabs.get(id))
            .map(|t| t.url.clone())
            .collect()
    }

    /// Get all tabs in order.
    pub fn all_tabs(&self) -> Vec<&TabState> {
        self.tab_order
            .iter()
            .filter_map(|id| self.tabs.get(id))
            .collect()
    }

    /// Get the number of open tabs.
    pub fn count(&self) -> usize {
        self.tabs.len()
    }

    /// Mark a tab as crashed (content process died).
    pub fn mark_crashed(&mut self, id: TabId) {
        if let Some(tab) = self.tabs.get_mut(&id) {
            tab.status = TabStatus::Crashed;
            tracing::warn!("Tab {} crashed: {}", id.0, tab.url);
        }
    }

    /// Reload a crashed tab (spawn fresh content process).
    pub fn reload_tab(&mut self, id: TabId) -> Result<(), DiscoveryError> {
        if let Some(tab) = self.tabs.get_mut(&id) {
            tab.status = TabStatus::Loading;
            tracing::info!("Tab {} reloading: {}", id.0, tab.url);
            // In production: spawn new content process
        }
        Ok(())
    }

    /// Process IPC messages from all content processes.
    pub fn process_messages(&mut self) -> Result<(), DiscoveryError> {
        // In production: iterate over all content process IPC receivers
        // and route messages to the appropriate handler
        Ok(())
    }

    /// Shut down all tabs and content processes.
    pub fn shutdown_all(&mut self) {
        let tab_ids: Vec<TabId> = self.tabs.keys().copied().collect();
        for id in tab_ids {
            let _ = self.close_tab(id);
        }
        tracing::info!("All tabs shut down");
    }
}

impl Default for TabManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_and_close_tab() {
        let mut mgr = TabManager::new();
        let id = mgr.create_tab("https://example.com");
        assert_eq!(mgr.count(), 1);
        mgr.close_tab(id).unwrap();
        assert_eq!(mgr.count(), 0);
    }

    #[test]
    fn test_active_tab() {
        let mut mgr = TabManager::new();
        let id1 = mgr.create_tab("https://a.com");
        let id2 = mgr.create_tab("https://b.com");
        mgr.activate_tab(id2);
        assert_eq!(mgr.active_tab().unwrap().id, id2);
    }

    #[test]
    fn test_crash_and_reload() {
        let mut mgr = TabManager::new();
        let id = mgr.create_tab("https://example.com");
        mgr.mark_crashed(id);
        assert_eq!(mgr.get_tab(id).unwrap().status, TabStatus::Crashed);
        mgr.reload_tab(id).unwrap();
        assert_eq!(mgr.get_tab(id).unwrap().status, TabStatus::Loading);
    }
}
