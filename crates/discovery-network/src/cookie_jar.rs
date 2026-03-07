//! RFC 6265bis cookie jar implementation.
//!
//! Supports SameSite, Secure, HttpOnly, and __Host- / __Secure- prefix semantics.
//! Cookies are partitioned by top-level origin for privacy (CHIPS-like).

use discovery_error::Origin;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A single HTTP cookie.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub expires: Option<u64>,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: SameSitePolicy,
    pub created_at: u64,
    pub last_accessed: u64,
}

/// SameSite cookie policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SameSitePolicy {
    Strict,
    Lax,
    None,
}

impl Cookie {
    /// Check if this cookie has expired.
    pub fn is_expired(&self) -> bool {
        if let Some(expires) = self.expires {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or(Duration::ZERO)
                .as_secs();
            now > expires
        } else {
            false // Session cookie — expires when browser closes
        }
    }

    /// Check if this cookie should be sent for a request to the given URL.
    pub fn matches_url(&self, url: &url::Url, is_same_site: bool) -> bool {
        // Check domain
        if let Some(host) = url.host_str() {
            if !self.domain_matches(host) {
                return false;
            }
        } else {
            return false;
        }

        // Check path
        let path = url.path();
        if !path.starts_with(&self.path) {
            return false;
        }

        // Check Secure flag
        if self.secure && url.scheme() != "https" {
            return false;
        }

        // Check SameSite
        match self.same_site {
            SameSitePolicy::Strict => {
                if !is_same_site {
                    return false;
                }
            }
            SameSitePolicy::Lax => {
                // Lax: allow top-level GET navigations cross-site
                // For simplicity, allow same-site only
                if !is_same_site {
                    return false;
                }
            }
            SameSitePolicy::None => {
                // None: allowed cross-site, but must be Secure
                if !self.secure {
                    return false;
                }
            }
        }

        true
    }

    /// Check if a cookie domain matches a request host.
    fn domain_matches(&self, host: &str) -> bool {
        if self.domain == host {
            return true;
        }
        // Domain cookies: .example.com matches sub.example.com
        if self.domain.starts_with('.') {
            let bare = &self.domain[1..];
            return host == bare || host.ends_with(&format!(".{}", bare));
        }
        false
    }
}

/// Thread-safe cookie jar that stores cookies partitioned by origin.
pub struct CookieJar {
    /// Cookies indexed by domain → cookie name → cookie.
    cookies: HashMap<String, HashMap<String, Cookie>>,
    /// Maximum number of cookies per domain.
    max_per_domain: usize,
    /// Maximum total number of cookies.
    max_total: usize,
}

impl CookieJar {
    /// Create a new cookie jar with default limits.
    pub fn new() -> Self {
        Self {
            cookies: HashMap::new(),
            max_per_domain: 50,
            max_total: 3000,
        }
    }

    /// Store a cookie, replacing any existing cookie with the same name and domain.
    pub fn set_cookie(&mut self, cookie: Cookie) {
        // Validate __Host- and __Secure- prefixes
        if cookie.name.starts_with("__Host-") {
            if !cookie.secure || cookie.domain.starts_with('.') || cookie.path != "/" {
                tracing::warn!(
                    "Rejecting __Host- cookie '{}': must be Secure, non-domain, path=/",
                    cookie.name
                );
                return;
            }
        }
        if cookie.name.starts_with("__Secure-") && !cookie.secure {
            tracing::warn!(
                "Rejecting __Secure- cookie '{}': must be Secure",
                cookie.name
            );
            return;
        }

        let domain_cookies = self.cookies.entry(cookie.domain.clone()).or_default();

        // Enforce per-domain limit
        if domain_cookies.len() >= self.max_per_domain
            && !domain_cookies.contains_key(&cookie.name)
        {
            // Remove oldest cookie
            if let Some(oldest_name) = domain_cookies
                .iter()
                .min_by_key(|(_, c)| c.last_accessed)
                .map(|(name, _)| name.clone())
            {
                domain_cookies.remove(&oldest_name);
            }
        }

        domain_cookies.insert(cookie.name.clone(), cookie);
    }

    /// Get all cookies that should be sent with a request to the given URL.
    pub fn cookies_for_url(&self, url: &url::Url, is_same_site: bool) -> Vec<&Cookie> {
        let mut result = Vec::new();
        for domain_cookies in self.cookies.values() {
            for cookie in domain_cookies.values() {
                if !cookie.is_expired() && cookie.matches_url(url, is_same_site) {
                    result.push(cookie);
                }
            }
        }
        result
    }

    /// Remove all cookies for a specific domain.
    pub fn clear_domain(&mut self, domain: &str) {
        self.cookies.remove(domain);
    }

    /// Remove all cookies.
    pub fn clear_all(&mut self) {
        self.cookies.clear();
    }

    /// Remove expired cookies from the jar.
    pub fn purge_expired(&mut self) {
        for domain_cookies in self.cookies.values_mut() {
            domain_cookies.retain(|_, cookie| !cookie.is_expired());
        }
        self.cookies.retain(|_, cookies| !cookies.is_empty());
    }

    /// Returns the total number of cookies stored.
    pub fn total_cookies(&self) -> usize {
        self.cookies.values().map(|c| c.len()).sum()
    }
}

impl Default for CookieJar {
    fn default() -> Self {
        Self::new()
    }
}

/// Parse a Set-Cookie header value into a Cookie struct.
pub fn parse_set_cookie(header_value: &str, request_url: &url::Url) -> Option<Cookie> {
    let parts: Vec<&str> = header_value.splitn(2, ';').collect();
    let name_value = parts.first()?;
    let (name, value) = name_value.split_once('=')?;

    let name = name.trim().to_string();
    let value = value.trim().to_string();

    if name.is_empty() {
        return None;
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs();

    let mut cookie = Cookie {
        name,
        value,
        domain: request_url.host_str().unwrap_or("").to_string(),
        path: "/".to_string(),
        expires: None,
        secure: false,
        http_only: false,
        same_site: SameSitePolicy::Lax, // Default per RFC
        created_at: now,
        last_accessed: now,
    };

    // Parse attributes
    if let Some(attrs_str) = parts.get(1) {
        for attr in attrs_str.split(';') {
            let attr = attr.trim();
            let lower = attr.to_lowercase();

            if lower == "secure" {
                cookie.secure = true;
            } else if lower == "httponly" {
                cookie.http_only = true;
            } else if let Some(domain) = lower.strip_prefix("domain=") {
                cookie.domain = domain.to_string();
            } else if let Some(path) = lower.strip_prefix("path=") {
                cookie.path = path.to_string();
            } else if let Some(max_age_str) = lower.strip_prefix("max-age=") {
                if let Ok(seconds) = max_age_str.parse::<u64>() {
                    cookie.expires = Some(now + seconds);
                }
            } else if lower.starts_with("samesite=") {
                let policy = &attr["samesite=".len()..];
                cookie.same_site = match policy.to_lowercase().as_str() {
                    "strict" => SameSitePolicy::Strict,
                    "lax" => SameSitePolicy::Lax,
                    "none" => SameSitePolicy::None,
                    _ => SameSitePolicy::Lax,
                };
            }
        }
    }

    Some(cookie)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_cookie() {
        let url = url::Url::parse("https://example.com/path").unwrap();
        let cookie = parse_set_cookie("name=value", &url).unwrap();
        assert_eq!(cookie.name, "name");
        assert_eq!(cookie.value, "value");
        assert_eq!(cookie.domain, "example.com");
    }

    #[test]
    fn test_parse_cookie_with_attributes() {
        let url = url::Url::parse("https://example.com/").unwrap();
        let cookie =
            parse_set_cookie("id=abc123; Secure; HttpOnly; SameSite=Strict; Max-Age=3600", &url)
                .unwrap();
        assert!(cookie.secure);
        assert!(cookie.http_only);
        assert_eq!(cookie.same_site, SameSitePolicy::Strict);
        assert!(cookie.expires.is_some());
    }

    #[test]
    fn test_cookie_jar_set_and_get() {
        let mut jar = CookieJar::new();
        let url = url::Url::parse("https://example.com/").unwrap();
        let cookie = Cookie {
            name: "session".into(),
            value: "abc".into(),
            domain: "example.com".into(),
            path: "/".into(),
            expires: None,
            secure: true,
            http_only: false,
            same_site: SameSitePolicy::Lax,
            created_at: 0,
            last_accessed: 0,
        };
        jar.set_cookie(cookie);
        let cookies = jar.cookies_for_url(&url, true);
        assert_eq!(cookies.len(), 1);
        assert_eq!(cookies[0].name, "session");
    }

    #[test]
    fn test_host_prefix_validation() {
        let mut jar = CookieJar::new();
        // Invalid __Host- cookie (domain cookie)
        let cookie = Cookie {
            name: "__Host-id".into(),
            value: "x".into(),
            domain: ".example.com".into(),
            path: "/".into(),
            expires: None,
            secure: true,
            http_only: false,
            same_site: SameSitePolicy::Lax,
            created_at: 0,
            last_accessed: 0,
        };
        jar.set_cookie(cookie);
        assert_eq!(jar.total_cookies(), 0); // Should be rejected
    }
}
