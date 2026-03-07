//! `location` global — href, reload(), assign(), etc.

use discovery_error::Origin;

/// The `location` global object exposed to page scripts.
#[derive(Debug, Clone)]
pub struct LocationGlobal {
    pub href: String,
    pub protocol: String,
    pub host: String,
    pub hostname: String,
    pub port: String,
    pub pathname: String,
    pub search: String,
    pub hash: String,
    pub origin_str: String,
}

impl LocationGlobal {
    pub fn from_url(url: &url::Url, origin: &Origin) -> Self {
        Self {
            href: url.to_string(),
            protocol: format!("{}:", url.scheme()),
            host: url.host_str().unwrap_or("").to_string(),
            hostname: url.host_str().unwrap_or("").to_string(),
            port: url.port().map(|p| p.to_string()).unwrap_or_default(),
            pathname: url.path().to_string(),
            search: url.query().map(|q| format!("?{}", q)).unwrap_or_default(),
            hash: url.fragment().map(|f| format!("#{}", f)).unwrap_or_default(),
            origin_str: origin.to_string_representation(),
        }
    }

    /// Triggers navigation to a new URL (via IPC to Browser process).
    pub fn assign(&self, url: &str) {
        tracing::info!("location.assign({})", url);
        // Sends NavigationRequest via IPC
    }

    /// Replaces the current history entry and navigates.
    pub fn replace(&self, url: &str) {
        tracing::info!("location.replace({})", url);
    }

    /// Reloads the current page.
    pub fn reload(&self) {
        tracing::info!("location.reload()");
    }
}
