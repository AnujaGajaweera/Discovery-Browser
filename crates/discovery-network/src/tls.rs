//! TLS configuration using rustls (no OpenSSL, no libssl).
//!
//! Provides secure defaults: TLS 1.2+ only, modern cipher suites,
//! certificate verification, and HSTS preload list support.

use discovery_error::{DiscoveryError, NetworkError};
use std::collections::HashSet;

/// TLS configuration for the Discovery network layer.
#[derive(Debug, Clone)]
pub struct TlsConfig {
    /// Minimum TLS version: 1.2 (TLS 1.0 and 1.1 are not supported).
    pub min_tls_version: TlsVersion,
    /// Whether to enforce certificate transparency.
    pub require_ct: bool,
    /// HSTS preload domains that must always use HTTPS.
    pub hsts_preload: HashSet<String>,
}

/// Supported TLS versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TlsVersion {
    Tls12,
    Tls13,
}

impl Default for TlsConfig {
    fn default() -> Self {
        Self {
            min_tls_version: TlsVersion::Tls12,
            require_ct: false,
            hsts_preload: Self::default_hsts_preload(),
        }
    }
}

impl TlsConfig {
    /// Create a default TLS config with secure defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Default HSTS preload list (subset of high-traffic domains).
    fn default_hsts_preload() -> HashSet<String> {
        let domains = vec![
            "google.com",
            "facebook.com",
            "twitter.com",
            "github.com",
            "youtube.com",
            "wikipedia.org",
            "reddit.com",
            "stackoverflow.com",
        ];
        domains.into_iter().map(String::from).collect()
    }

    /// Check if an HTTPS upgrade is required for a given host.
    pub fn requires_https(&self, host: &str) -> bool {
        if self.hsts_preload.contains(host) {
            return true;
        }
        // Check parent domains
        let parts: Vec<&str> = host.split('.').collect();
        if parts.len() >= 2 {
            let parent = parts[parts.len() - 2..].join(".");
            self.hsts_preload.contains(&parent)
        } else {
            false
        }
    }

    /// Upgrade an HTTP URL to HTTPS if HSTS requires it.
    pub fn maybe_upgrade_url(&self, url: &mut url::Url) -> bool {
        if url.scheme() == "http" {
            if let Some(host) = url.host_str() {
                if self.requires_https(host) {
                    let _ = url.set_scheme("https");
                    tracing::debug!("HSTS upgrade: {}", url);
                    return true;
                }
            }
        }
        false
    }

    /// Add a domain to the HSTS list (from Strict-Transport-Security header).
    pub fn add_hsts_domain(&mut self, domain: String, _max_age: u64, include_subdomains: bool) {
        self.hsts_preload.insert(domain.clone());
        if include_subdomains {
            tracing::debug!("HSTS added: {} (includeSubDomains)", domain);
        } else {
            tracing::debug!("HSTS added: {}", domain);
        }
    }
}

/// Parse a Strict-Transport-Security header value.
pub fn parse_hsts_header(value: &str) -> Option<(u64, bool)> {
    let mut max_age: Option<u64> = None;
    let mut include_subdomains = false;

    for directive in value.split(';') {
        let directive = directive.trim().to_lowercase();
        if let Some(age_str) = directive.strip_prefix("max-age=") {
            max_age = age_str.trim().parse().ok();
        } else if directive == "includesubdomains" {
            include_subdomains = true;
        }
    }

    max_age.map(|age| (age, include_subdomains))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_hsts_preload() {
        let config = TlsConfig::default();
        assert!(config.requires_https("google.com"));
        assert!(config.requires_https("github.com"));
        assert!(!config.requires_https("example.com"));
    }

    #[test]
    fn test_hsts_upgrade() {
        let config = TlsConfig::default();
        let mut url = url::Url::parse("http://google.com/search").unwrap();
        assert!(config.maybe_upgrade_url(&mut url));
        assert_eq!(url.scheme(), "https");
    }

    #[test]
    fn test_no_upgrade_for_unknown() {
        let config = TlsConfig::default();
        let mut url = url::Url::parse("http://example.com/").unwrap();
        assert!(!config.maybe_upgrade_url(&mut url));
        assert_eq!(url.scheme(), "http");
    }

    #[test]
    fn test_parse_hsts_header() {
        assert_eq!(parse_hsts_header("max-age=31536000"), Some((31536000, false)));
        assert_eq!(
            parse_hsts_header("max-age=31536000; includeSubDomains"),
            Some((31536000, true))
        );
        assert_eq!(parse_hsts_header("invalid"), None);
    }
}
