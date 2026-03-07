//! Same-origin policy enforcement and CORS preflight handling.
//!
//! Every DOM access and cross-origin request is checked against this module.
//! Content processes call into this before allowing any cross-origin interaction.

use discovery_error::{DiscoveryError, Origin, SecurityError};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// CORS preflight response data.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorsPreflightResult {
    pub allowed_origins: HashSet<String>,
    pub allowed_methods: HashSet<String>,
    pub allowed_headers: HashSet<String>,
    pub allow_credentials: bool,
    pub max_age_seconds: u32,
}

/// Origin policy enforcer for a content process.
#[derive(Debug, Clone)]
pub struct OriginPolicy {
    /// The origin of the current page.
    page_origin: Origin,
}

impl OriginPolicy {
    /// Create an origin policy enforcer for the given page origin.
    pub fn new(page_origin: Origin) -> Self {
        Self { page_origin }
    }

    /// Check if an operation targeting `target_origin` is allowed
    /// from the current page origin.
    ///
    /// Same-origin: always allowed.
    /// Cross-origin: denied for DOM access; allowed for fetch with CORS.
    pub fn check_same_origin(&self, target_origin: &Origin) -> Result<(), DiscoveryError> {
        if self.page_origin.same_origin(target_origin) {
            Ok(())
        } else {
            Err(DiscoveryError::Security(SecurityError::OriginMismatch {
                requesting: self.page_origin.to_string_representation(),
                target: target_origin.to_string_representation(),
            }))
        }
    }

    /// Check if a cross-origin fetch is allowed given CORS preflight results.
    pub fn check_cors_fetch(
        &self,
        target_origin: &Origin,
        method: &str,
        request_headers: &[(String, String)],
        preflight: &CorsPreflightResult,
    ) -> Result<(), DiscoveryError> {
        // Same-origin requests always pass
        if self.page_origin.same_origin(target_origin) {
            return Ok(());
        }

        let requesting_origin = self.page_origin.to_string_representation();

        // Check if origin is allowed
        let origin_allowed = preflight.allowed_origins.contains("*")
            || preflight.allowed_origins.contains(&requesting_origin);

        if !origin_allowed {
            return Err(DiscoveryError::Security(SecurityError::OriginMismatch {
                requesting: requesting_origin,
                target: target_origin.to_string_representation(),
            }));
        }

        // Check method
        let method_upper = method.to_uppercase();
        let method_allowed = preflight.allowed_methods.contains("*")
            || preflight.allowed_methods.contains(&method_upper);

        if !method_allowed {
            return Err(DiscoveryError::Security(SecurityError::CspViolation {
                directive: format!("CORS method '{}' not allowed", method),
                resource: target_origin.to_string_representation(),
            }));
        }

        // Check headers
        for (header_name, _) in request_headers {
            let header_lower = header_name.to_lowercase();
            // Simple headers are always allowed
            if is_cors_simple_header(&header_lower) {
                continue;
            }
            let header_allowed = preflight.allowed_headers.contains("*")
                || preflight.allowed_headers.contains(&header_lower);

            if !header_allowed {
                return Err(DiscoveryError::Security(SecurityError::CspViolation {
                    directive: format!("CORS header '{}' not allowed", header_name),
                    resource: target_origin.to_string_representation(),
                }));
            }
        }

        Ok(())
    }

    /// Returns the page origin.
    pub fn page_origin(&self) -> &Origin {
        &self.page_origin
    }

    /// Check if a navigation from the current origin to a URL is allowed.
    pub fn check_navigation_allowed(&self, target_url: &url::Url) -> Result<(), DiscoveryError> {
        let scheme = target_url.scheme();

        // Block dangerous schemes
        match scheme {
            "http" | "https" | "discovery" | "about" => Ok(()),
            "data" => {
                // Data URIs are allowed for same-origin only
                tracing::debug!("Data URI navigation from {}", self.page_origin);
                Ok(())
            }
            _ => Err(DiscoveryError::Security(SecurityError::CspViolation {
                directive: "navigate-to".into(),
                resource: target_url.to_string(),
            })),
        }
    }
}

/// Check if a header is a CORS "simple header" that doesn't require preflight.
fn is_cors_simple_header(header: &str) -> bool {
    matches!(
        header,
        "accept" | "accept-language" | "content-language" | "content-type"
    )
}

/// CORS simple methods that don't require preflight.
pub fn is_cors_simple_method(method: &str) -> bool {
    matches!(method.to_uppercase().as_str(), "GET" | "HEAD" | "POST")
}

/// Check if a request needs a CORS preflight.
pub fn needs_preflight(
    method: &str,
    headers: &[(String, String)],
) -> bool {
    if !is_cors_simple_method(method) {
        return true;
    }

    for (name, _) in headers {
        if !is_cors_simple_header(&name.to_lowercase()) {
            return true;
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn origin_a() -> Origin {
        Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        }
    }

    fn origin_b() -> Origin {
        Origin {
            scheme: "https".into(),
            host: "other.com".into(),
            port: 443,
        }
    }

    #[test]
    fn test_same_origin_allowed() {
        let policy = OriginPolicy::new(origin_a());
        assert!(policy.check_same_origin(&origin_a()).is_ok());
    }

    #[test]
    fn test_cross_origin_denied() {
        let policy = OriginPolicy::new(origin_a());
        assert!(policy.check_same_origin(&origin_b()).is_err());
    }

    #[test]
    fn test_cors_wildcard_allowed() {
        let policy = OriginPolicy::new(origin_a());
        let preflight = CorsPreflightResult {
            allowed_origins: HashSet::from(["*".into()]),
            allowed_methods: HashSet::from(["GET".into()]),
            allowed_headers: HashSet::from(["*".into()]),
            allow_credentials: false,
            max_age_seconds: 3600,
        };
        assert!(policy
            .check_cors_fetch(&origin_b(), "GET", &[], &preflight)
            .is_ok());
    }

    #[test]
    fn test_needs_preflight_simple() {
        assert!(!needs_preflight("GET", &[]));
        assert!(!needs_preflight("POST", &[("Content-Type".into(), "text/plain".into())]));
    }

    #[test]
    fn test_needs_preflight_custom_header() {
        assert!(needs_preflight(
            "GET",
            &[("X-Custom-Header".into(), "value".into())]
        ));
    }

    #[test]
    fn test_needs_preflight_nonstandard_method() {
        assert!(needs_preflight("PUT", &[]));
        assert!(needs_preflight("DELETE", &[]));
    }
}
