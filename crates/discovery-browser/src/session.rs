//! Session save/restore — remembers open tabs across restarts.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Session state that persists across browser restarts.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SessionData {
    pub tabs: Vec<SessionTab>,
    pub active_tab_index: usize,
    pub window_width: u32,
    pub window_height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionTab {
    pub url: String,
    pub title: String,
    pub pinned: bool,
}

/// Manages session persistence.
pub struct SessionManager {
    file_path: PathBuf,
}

impl SessionManager {
    pub fn new(file_path: PathBuf) -> Self {
        Self { file_path }
    }

    /// Restore the previous session. Returns number of tabs restored.
    pub fn restore(&self) -> usize {
        if !self.file_path.exists() {
            return 0;
        }

        let content = match std::fs::read_to_string(&self.file_path) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("Failed to read session file: {}", e);
                return 0;
            }
        };

        let data: SessionData = match serde_json::from_str(&content) {
            Ok(d) => d,
            Err(e) => {
                tracing::warn!("Failed to parse session file: {}", e);
                return 0;
            }
        };

        tracing::info!("Session restored: {} tabs", data.tabs.len());
        data.tabs.len()
    }

    /// Save the current session.
    pub fn save(&self, tab_urls: &[String]) {
        let data = SessionData {
            tabs: tab_urls.iter().map(|url| SessionTab {
                url: url.clone(),
                title: String::new(),
                pinned: false,
            }).collect(),
            active_tab_index: 0,
            window_width: 1280,
            window_height: 720,
        };

        let content = match serde_json::to_string_pretty(&data) {
            Ok(c) => c,
            Err(e) => {
                tracing::error!("Failed to serialize session: {}", e);
                return;
            }
        };

        if let Some(parent) = self.file_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        if let Err(e) = std::fs::write(&self.file_path, content) {
            tracing::error!("Failed to save session: {}", e);
        } else {
            tracing::debug!("Session saved: {} tabs", tab_urls.len());
        }
    }
}
