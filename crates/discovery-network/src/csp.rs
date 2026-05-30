//! Content Security Policy engine.
//!
//! Discovery's CSP enforces: script types are Python only (type="py").
//! JavaScript MIME types are blocked at the CSP level.
//! This is a defence-in-depth measure — the JS engine isn't present either.

use discovery_error::{DiscoveryError, SecurityError};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// CSP policy for a page.
#[derive(Debug, Clone)]
pub struct ContentSecurityPolicy {
    /// Allowed script types (always includes "py"; never includes "text/javascript").
    script_src: HashSet<String>,
    /// Allowed image sources.
    img_src: HashSet<String>,
    /// Allowed style sources.
    style_src: HashSet<String>,
    /// Allowed connect sources (fetch targets).
    connect_src: HashSet<String>,
    /// Default source for all resource types.
    default_src: HashSet<String>,
    /// Report URI for CSP violations.
    report_uri: Option<String>,
}

/// JavaScript MIME types that are always blocked, regardless of CSP.
const BLOCKED_JS_MIME_TYPES: &[&str] = &[
    "text/javascript",
    "application/javascript",
    "application/x-javascript",
    "text/ecmascript",
    "application/ecmascript",
    "text/jscript",
];

/// Python MIME types that are allowed for script execution.
const ALLOWED_PY_MIME_TYPES: &[&str] = &[
    "text/python",
    "application/python",
    "text/x-python",
];

impl ContentSecurityPolicy {
    /// Create a new CSP with Discovery's default policy.
    ///
    /// Default: Python scripts allowed, JavaScript blocked, same-origin for resources.
    pub fn default_policy() -> Self {
        Self::discovery_default()
    }

    /// Create the Discovery browser default CSP policy.
    ///
    /// Alias for `default_policy()` — used throughout the codebase and tests.
    /// Python scripts are allowed. JavaScript is blocked permanently.
    pub fn discovery_default() -> Self {
        let mut script_src = HashSet::new();
        script_src.insert("'self'".into());
        // Only Python script types are allowed
        for mime in ALLOWED_PY_MIME_TYPES {
            script_src.insert((*mime).to_string());
        }

        let mut default = HashSet::new();
        default.insert("'self'".into());

        Self {
            script_src,
            img_src: default.clone(),
            style_src: default.clone(),
            connect_src: default.clone(),
            default_src: default,
            report_uri: None,
        }
    }

    /// Parse a CSP header value into a policy.
    pub fn parse(header_value: &str) -> Self {
        let mut policy = Self::default_policy();

        for directive in header_value.split(';') {
            let directive = directive.trim();
            let parts: Vec<&str> = directive.split_whitespace().collect();
            if parts.is_empty() {
                continue;
            }

            let name = parts[0].to_lowercase();
            let values: HashSet<String> = parts[1..].iter().map(|s| s.to_string()).collect();

            match name.as_str() {
                "default-src" => policy.default_src = values,
                "script-src" => {
                    // Always filter out JS types even if the server includes them
                    let filtered: HashSet<String> = values
                        .into_iter()
                        .filter(|v| !BLOCKED_JS_MIME_TYPES.contains(&v.as_str()))
                        .collect();
                    policy.script_src = filtered;
                }
                "img-src" => policy.img_src = values,
                "style-src" => policy.style_src = values,
                "connect-src" => policy.connect_src = values,
                "report-uri" => {
                    policy.report_uri = parts.get(1).map(|s| s.to_string());
                }
                _ => {
                    tracing::debug!("Unknown CSP directive ignored: {}", name);
                }
            }
        }

        policy
    }

    /// Check if a script type is allowed by this policy.
    pub fn allows_script_type(&self, script_type: &str) -> bool {
        let lower = script_type.to_lowercase();

        // JavaScript is NEVER allowed, regardless of CSP
        if BLOCKED_JS_MIME_TYPES.contains(&lower.as_str()) {
            return false;
        }

        // Check if it's a known Python type
        matches!(lower.as_str(), "py" | "text/python" | "application/python" | "text/x-python")
    }

    /// Check if a MIME type is a blocked JavaScript type.
    pub fn is_blocked_js_mime(mime_type: &str) -> bool {
        BLOCKED_JS_MIME_TYPES.contains(&mime_type.to_lowercase().as_str())
    }

    /// Check if a connect-src (fetch target) is allowed.
    pub fn allows_connect(&self, url: &url::Url) -> bool {
        let sources = if self.connect_src.is_empty() {
            &self.default_src
        } else {
            &self.connect_src
        };

        if sources.contains("*") {
            return true;
        }

        if sources.contains("'self'") {
            // For 'self', the actual origin check is done by the origin policy module
            return true;
        }

        let url_str = url.to_string();
        sources.iter().any(|source| url_str.starts_with(source))
    }

    /// Evaluate a script load and return an error if blocked.
    pub fn evaluate_script(
        &self,
        script_type: &str,
        source_url: &str,
    ) -> Result<(), DiscoveryError> {
        if !self.allows_script_type(script_type) {
            return Err(DiscoveryError::Security(SecurityError::CspViolation {
                directive: format!("script-src: type '{}' not allowed", script_type),
                resource: source_url.to_string(),
            }));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_policy_allows_python() {
        let csp = ContentSecurityPolicy::default_policy();
        assert!(csp.allows_script_type("py"));
        assert!(csp.allows_script_type("text/python"));
        assert!(csp.allows_script_type("application/python"));
    }

    #[test]
    fn test_default_policy_blocks_javascript() {
        let csp = ContentSecurityPolicy::default_policy();
        assert!(!csp.allows_script_type("text/javascript"));
        assert!(!csp.allows_script_type("application/javascript"));
        assert!(!csp.allows_script_type("module"));
    }

    #[test]
    fn test_is_blocked_js_mime() {
        assert!(ContentSecurityPolicy::is_blocked_js_mime("text/javascript"));
        assert!(ContentSecurityPolicy::is_blocked_js_mime(
            "application/javascript"
        ));
        assert!(!ContentSecurityPolicy::is_blocked_js_mime("text/python"));
    }

    #[test]
    fn test_evaluate_script_blocks_js() {
        let csp = ContentSecurityPolicy::default_policy();
        assert!(csp.evaluate_script("text/javascript", "script.js").is_err());
        assert!(csp.evaluate_script("py", "script.py").is_ok());
    }
}
