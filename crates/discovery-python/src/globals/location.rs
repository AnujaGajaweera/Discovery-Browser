//! `location` global — current page URL with navigation controls.
//!
//! Setting `location.href`, calling `location.assign()`, `location.replace()`,
//! or `location.reload()` all route through IPC to the Browser process
//! as ContentToBrowser::NavigationRequest.

use url::Url;

/// The `location` global object exposed to page scripts.
#[derive(Debug, Clone)]
pub struct LocationGlobal {
    /// The current page URL.
    current: Url,
}

impl LocationGlobal {
    /// Create a new location global for the given URL.
    pub fn new(url: Url) -> Self {
        Self { current: url }
    }

    // ── URL decomposition (read-only properties) ──────────────────────────

    /// `location.href` — full URL string.
    pub fn href(&self) -> String {
        self.current.to_string()
    }

    /// `location.protocol` — scheme + ":" (e.g. "https:").
    pub fn protocol(&self) -> String {
        format!("{}:", self.current.scheme())
    }

    /// `location.host` — host + optional port.
    pub fn host(&self) -> String {
        match self.current.port() {
            Some(p) => format!("{}:{}", self.current.host_str().unwrap_or(""), p),
            None => self.current.host_str().unwrap_or("").to_string(),
        }
    }

    /// `location.hostname` — host without port.
    pub fn hostname(&self) -> String {
        self.current.host_str().unwrap_or("").to_string()
    }

    /// `location.port` — port as string, or "" if default.
    pub fn port(&self) -> String {
        self.current.port().map(|p| p.to_string()).unwrap_or_default()
    }

    /// `location.pathname` — path component.
    pub fn pathname(&self) -> String {
        self.current.path().to_string()
    }

    /// `location.search` — query string including "?", or "".
    pub fn search(&self) -> String {
        match self.current.query() {
            Some(q) => format!("?{}", q),
            None => String::new(),
        }
    }

    /// `location.hash` — fragment including "#", or "".
    pub fn hash(&self) -> String {
        match self.current.fragment() {
            Some(f) => format!("#{}", f),
            None => String::new(),
        }
    }

    /// `location.origin` — scheme + host + port.
    pub fn origin(&self) -> String {
        format!(
            "{}://{}",
            self.current.scheme(),
            self.host()
        )
    }

    // ── Navigation methods ────────────────────────────────────────────────

    /// `location.assign(url)` — navigate to url (adds to history).
    pub fn assign(&mut self, url: &str) {
        tracing::info!("location.assign({})", url);
        // In production: sends ContentToBrowser::NavigationRequest { url, replace: false }
        if let Ok(parsed) = self.resolve(url) {
            self.current = parsed;
        }
    }

    /// `location.replace(url)` — navigate to url (replaces history entry).
    pub fn replace(&mut self, url: &str) {
        tracing::info!("location.replace({})", url);
        // In production: sends ContentToBrowser::NavigationRequest { url, replace: true }
        if let Ok(parsed) = self.resolve(url) {
            self.current = parsed;
        }
    }

    /// `location.reload()` — reload the current page.
    pub fn reload(&self) {
        tracing::info!("location.reload()");
        // In production: sends ContentToBrowser::Reload
    }

    /// `location.href = url` — setter that navigates.
    pub fn set_href(&mut self, url: &str) {
        self.assign(url);
    }

    /// Resolve a possibly-relative URL against the current location.
    fn resolve(&self, url: &str) -> Result<Url, url::ParseError> {
        self.current.join(url)
    }
}

impl Default for LocationGlobal {
    fn default() -> Self {
        Self::new(Url::parse("about:blank").unwrap())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loc(url: &str) -> LocationGlobal {
        LocationGlobal::new(Url::parse(url).unwrap())
    }

    #[test]
    fn test_decomposition() {
        let l = loc("https://example.com:8443/path?q=1#section");
        assert_eq!(l.protocol(), "https:");
        assert_eq!(l.hostname(), "example.com");
        assert_eq!(l.port(), "8443");
        assert_eq!(l.pathname(), "/path");
        assert_eq!(l.search(), "?q=1");
        assert_eq!(l.hash(), "#section");
        assert_eq!(l.origin(), "https://example.com:8443");
    }

    #[test]
    fn test_default_port_omitted() {
        let l = loc("https://example.com/");
        assert_eq!(l.port(), "");
        assert_eq!(l.host(), "example.com");
    }

    #[test]
    fn test_assign_navigates() {
        let mut l = loc("https://example.com/");
        l.assign("https://new.example.com/page");
        assert_eq!(l.hostname(), "new.example.com");
    }

    #[test]
    fn test_relative_assign() {
        let mut l = loc("https://example.com/page/");
        l.assign("../other");
        assert!(l.href().contains("example.com"));
    }
}
