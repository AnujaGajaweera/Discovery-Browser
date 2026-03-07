//! Top-level browser application state.

use discovery_error::DiscoveryError;
use discovery_network::fetcher::{Fetcher, FetcherConfig};
use discovery_security::permissions::PermissionManager;
use discovery_storage::bookmarks::BookmarkStore;
use discovery_storage::preferences::{Preferences, PreferencesManager};
use std::path::PathBuf;

use crate::tab_manager::TabManager;
use crate::session::SessionManager;
use crate::navigation::NavigationState;

/// The top-level browser application — owns all subsystems.
pub struct BrowserApp {
    /// Configuration paths.
    pub data_dir: PathBuf,
    /// Tab manager — content process lifecycle.
    pub tabs: TabManager,
    /// Session save/restore.
    pub session: SessionManager,
    /// Permission grants.
    pub permissions: PermissionManager,
    /// Bookmark store.
    pub bookmarks: BookmarkStore,
    /// Navigation state.
    pub navigation: NavigationState,
    /// Whether the application is running.
    running: bool,
}

impl BrowserApp {
    /// Create a new browser application.
    pub fn new(data_dir: PathBuf) -> Result<Self, DiscoveryError> {
        tracing::info!("Discovery Browser initializing (data_dir: {})", data_dir.display());

        Ok(Self {
            data_dir: data_dir.clone(),
            tabs: TabManager::new(),
            session: SessionManager::new(data_dir.join("session.json")),
            permissions: PermissionManager::new(),
            bookmarks: BookmarkStore::new(),
            navigation: NavigationState::new(),
            running: false,
        })
    }

    /// Start the browser application event loop.
    pub fn start(&mut self) -> Result<(), DiscoveryError> {
        tracing::info!("Discovery Browser starting");
        self.running = true;

        // Restore session if configured
        let restored = self.session.restore();
        tracing::info!("Session restored: {} tabs", restored);

        // If no tabs restored, open new tab
        if restored == 0 {
            self.tabs.create_tab("discovery://newtab");
        }

        Ok(())
    }

    /// Main event loop tick.
    pub fn tick(&mut self) -> Result<bool, DiscoveryError> {
        if !self.running {
            return Ok(false);
        }

        // Process IPC messages from content processes
        self.tabs.process_messages()?;

        Ok(self.running)
    }

    /// Shut down the browser.
    pub fn shutdown(&mut self) {
        tracing::info!("Discovery Browser shutting down");

        // Save session
        let tab_urls: Vec<String> = self.tabs.all_urls();
        self.session.save(&tab_urls);

        // Shut down all content processes
        self.tabs.shutdown_all();

        self.running = false;
        tracing::info!("Discovery Browser shutdown complete");
    }

    /// Returns whether the browser is running.
    pub fn is_running(&self) -> bool {
        self.running
    }
}

impl Drop for BrowserApp {
    fn drop(&mut self) {
        if self.running {
            self.shutdown();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_browser_app_lifecycle() {
        let dir = std::env::temp_dir().join("discovery-test-app");
        let mut app = BrowserApp::new(dir.clone()).unwrap();
        app.start().unwrap();
        assert!(app.is_running());
        app.shutdown();
        assert!(!app.is_running());
        std::fs::remove_dir_all(&dir).ok();
    }
}
