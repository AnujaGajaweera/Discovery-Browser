//! Top-level browser application state.
//!
//! `BrowserApp` is the root of the Browser process — privileged, crash-isolated,
//! owns network I/O, storage, and content process lifecycle.

use discovery_error::DiscoveryError;
use discovery_security::permissions::PermissionManager;
use discovery_storage::bookmarks::BookmarkStore;
use std::path::PathBuf;

use crate::navigation::NavigationState;
use crate::session::SessionManager;
use crate::tab_manager::TabManager;

/// The top-level browser application — owns all subsystems.
pub struct BrowserApp {
    /// User data directory (history, bookmarks, session, prefs).
    pub data_dir: PathBuf,
    /// Tab manager — content process lifecycle.
    pub tabs: TabManager,
    /// Session save/restore across restarts.
    pub session: SessionManager,
    /// Per-origin permission grants.
    pub permissions: PermissionManager,
    /// Hierarchical bookmark store.
    pub bookmarks: BookmarkStore,
    /// Browser-level navigation state (per-tab back/forward sessions).
    pub navigation: NavigationState,
    /// Whether the application event loop is running.
    running: bool,
}

impl BrowserApp {
    /// Create and initialize a new browser application.
    pub fn new(data_dir: PathBuf) -> Result<Self, DiscoveryError> {
        tracing::info!("Discovery Browser initializing (data_dir: {})", data_dir.display());

        std::fs::create_dir_all(&data_dir).map_err(DiscoveryError::Io)?;

        Ok(Self {
            session: SessionManager::new(data_dir.join("session.json")),
            data_dir,
            tabs: TabManager::new(),
            permissions: PermissionManager::new(),
            bookmarks: BookmarkStore::new(),
            navigation: NavigationState::new(),
            running: false,
        })
    }

    /// Start the browser: restore session or open the new-tab page.
    pub fn start(&mut self) -> Result<(), DiscoveryError> {
        tracing::info!("Discovery Browser starting");
        self.running = true;

        let restored = self.session.restore();
        tracing::info!("Session restored: {} tabs", restored);

        if restored == 0 {
            self.tabs.create_tab("discovery://newtab");
        }

        Ok(())
    }

    /// Single event loop tick — processes pending IPC messages from content processes.
    ///
    /// Returns `Ok(true)` while running, `Ok(false)` after shutdown.
    pub fn tick(&mut self) -> Result<bool, DiscoveryError> {
        if !self.running {
            return Ok(false);
        }
        self.tabs.process_messages()?;
        Ok(self.running)
    }

    /// Save session and shut down all content processes.
    pub fn shutdown(&mut self) {
        tracing::info!("Discovery Browser shutting down");

        let tab_urls: Vec<String> = self.tabs.all_urls();
        self.session.save(&tab_urls);
        self.tabs.shutdown_all();

        self.running = false;
        tracing::info!("Discovery Browser shutdown complete");
    }

    /// Whether the browser event loop is active.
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
