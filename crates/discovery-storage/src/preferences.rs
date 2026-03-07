//! TOML-based typed user preferences.

use discovery_error::{DiscoveryError, StorageError};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// All user preferences with typed fields and defaults.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preferences {
    pub general: GeneralPrefs,
    pub appearance: AppearancePrefs,
    pub privacy: PrivacyPrefs,
    pub network: NetworkPrefs,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralPrefs {
    /// URL to load on startup.
    pub homepage: String,
    /// Whether to restore previous session on startup.
    pub restore_session: bool,
    /// Default search engine URL template (use %s for query).
    pub search_engine: String,
    /// Whether to show the bookmarks toolbar.
    pub show_bookmarks_bar: bool,
    /// Download directory path.
    pub download_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppearancePrefs {
    /// UI theme: "light", "dark", or "system".
    pub theme: String,
    /// Default page zoom level (1.0 = 100%).
    pub default_zoom: f64,
    /// Font size for UI elements.
    pub ui_font_size: u32,
    /// Minimum font size for page content.
    pub min_page_font_size: u32,
    /// Whether to use smooth scrolling.
    pub smooth_scrolling: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacyPrefs {
    /// Whether to send Do Not Track header.
    pub do_not_track: bool,
    /// Whether to accept third-party cookies.
    pub third_party_cookies: bool,
    /// Whether to clear history on exit.
    pub clear_on_exit: bool,
    /// Which data to clear on exit (if clear_on_exit is true).
    pub clear_on_exit_data: Vec<String>,
    /// Whether to block trackers (EasyList-based).
    pub block_trackers: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkPrefs {
    /// HTTP proxy URL, if any.
    pub proxy: Option<String>,
    /// Request timeout in seconds.
    pub timeout_seconds: u64,
    /// Maximum concurrent connections per host.
    pub max_connections_per_host: u32,
    /// Whether to prefetch DNS for links on the page.
    pub dns_prefetch: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            general: GeneralPrefs {
                homepage: "discovery://newtab".into(),
                restore_session: true,
                search_engine: "https://duckduckgo.com/?q=%s".into(),
                show_bookmarks_bar: true,
                download_dir: "~/Downloads".into(),
            },
            appearance: AppearancePrefs {
                theme: "system".into(),
                default_zoom: 1.0,
                ui_font_size: 14,
                min_page_font_size: 9,
                smooth_scrolling: true,
            },
            privacy: PrivacyPrefs {
                do_not_track: true,
                third_party_cookies: false,
                clear_on_exit: false,
                clear_on_exit_data: vec![
                    "cookies".into(),
                    "cache".into(),
                    "history".into(),
                ],
                block_trackers: true,
            },
            network: NetworkPrefs {
                proxy: None,
                timeout_seconds: 30,
                max_connections_per_host: 6,
                dns_prefetch: true,
            },
        }
    }
}

/// Preferences manager that handles loading/saving from TOML files.
pub struct PreferencesManager {
    prefs: Preferences,
    file_path: PathBuf,
}

impl PreferencesManager {
    /// Load preferences from a TOML file. Creates default if not found.
    pub fn load(file_path: &Path) -> Result<Self, DiscoveryError> {
        let prefs = if file_path.exists() {
            let content = std::fs::read_to_string(file_path).map_err(|e| {
                DiscoveryError::Storage(StorageError::Io(e.to_string()))
            })?;
            toml::from_str(&content).map_err(|e| {
                DiscoveryError::Storage(StorageError::InvalidPreference {
                    key: "root".into(),
                    reason: e.to_string(),
                })
            })?
        } else {
            Preferences::default()
        };

        let mgr = Self {
            prefs,
            file_path: file_path.to_path_buf(),
        };

        Ok(mgr)
    }

    /// Save current preferences to the TOML file.
    pub fn save(&self) -> Result<(), DiscoveryError> {
        let content = toml::to_string_pretty(&self.prefs).map_err(|e| {
            DiscoveryError::Storage(StorageError::Io(format!(
                "Failed to serialize preferences: {}",
                e
            )))
        })?;

        // Ensure parent directory exists
        if let Some(parent) = self.file_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                DiscoveryError::Storage(StorageError::Io(e.to_string()))
            })?;
        }

        std::fs::write(&self.file_path, content).map_err(|e| {
            DiscoveryError::Storage(StorageError::Io(e.to_string()))
        })?;

        tracing::debug!("Preferences saved to {}", self.file_path.display());
        Ok(())
    }

    /// Get a reference to the current preferences.
    pub fn get(&self) -> &Preferences {
        &self.prefs
    }

    /// Get a mutable reference to the current preferences.
    pub fn get_mut(&mut self) -> &mut Preferences {
        &mut self.prefs
    }

    /// Reset all preferences to defaults.
    pub fn reset(&mut self) {
        self.prefs = Preferences::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_default_preferences() {
        let prefs = Preferences::default();
        assert_eq!(prefs.general.homepage, "discovery://newtab");
        assert_eq!(prefs.appearance.theme, "system");
        assert!(prefs.privacy.do_not_track);
        assert_eq!(prefs.network.timeout_seconds, 30);
    }

    #[test]
    fn test_serialization_roundtrip() {
        let prefs = Preferences::default();
        let toml_str = toml::to_string_pretty(&prefs).unwrap();
        let parsed: Preferences = toml::from_str(&toml_str).unwrap();
        assert_eq!(parsed.general.homepage, prefs.general.homepage);
        assert_eq!(parsed.appearance.default_zoom, prefs.appearance.default_zoom);
    }

    #[test]
    fn test_load_from_file() {
        let dir = std::env::temp_dir().join("discovery-test-prefs");
        std::fs::create_dir_all(&dir).unwrap();
        let file_path = dir.join("prefs.toml");

        // Write default prefs
        let prefs = Preferences::default();
        let content = toml::to_string_pretty(&prefs).unwrap();
        let mut f = std::fs::File::create(&file_path).unwrap();
        f.write_all(content.as_bytes()).unwrap();

        // Load them back
        let mgr = PreferencesManager::load(&file_path).unwrap();
        assert_eq!(mgr.get().general.homepage, "discovery://newtab");

        // Cleanup
        std::fs::remove_dir_all(&dir).ok();
    }
}
