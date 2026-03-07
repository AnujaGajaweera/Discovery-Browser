//! Fetch binding — backs pyscript.fetch() via IPC.
//!
//! The `_discovery_fetch` internal module. Page code calls `await fetch(url)`,
//! which routes through this module to send an IPC NetworkRequest to the
//! Browser process. The response comes back via IPC and resolves the Python awaitable.

use discovery_error::{DiscoveryError, NetworkError, Origin};
use discovery_ipc::{CorsMode, NetworkRequestMsg, NetworkResponseMsg, RequestId};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_REQUEST_ID: AtomicU64 = AtomicU64::new(1);

/// Build a NetworkRequestMsg from Python fetch() parameters.
///
/// Called by the frozen pyscript.py fetch() function via _discovery_fetch._fetch().
pub fn build_fetch_request(
    url: &str,
    options: &FetchOptions,
    origin: &Origin,
) -> Result<NetworkRequestMsg, DiscoveryError> {
    let parsed_url = url::Url::parse(url).map_err(|e| {
        DiscoveryError::Network(NetworkError::InvalidUrl {
            url: url.into(),
            reason: e.to_string(),
        })
    })?;

    let request_id = RequestId(NEXT_REQUEST_ID.fetch_add(1, Ordering::SeqCst));

    // Determine CORS mode
    let target_origin = discovery_error::Origin::from_url(&parsed_url)
        .unwrap_or_else(|_| origin.clone());
    let cors_mode = if origin.same_origin(&target_origin) {
        CorsMode::SameOrigin
    } else {
        CorsMode::Cors
    };

    Ok(NetworkRequestMsg {
        id: request_id,
        url: parsed_url,
        method: options.method.clone().unwrap_or_else(|| "GET".into()),
        headers: options
            .headers
            .clone()
            .unwrap_or_default()
            .into_iter()
            .collect(),
        body: options.body.clone().map(|b| b.into_bytes()),
        origin: origin.clone(),
        cors_mode,
    })
}

/// Parsed fetch() options from Python kwargs.
#[derive(Debug, Clone, Default)]
pub struct FetchOptions {
    pub method: Option<String>,
    pub headers: Option<Vec<(String, String)>>,
    pub body: Option<String>,
}

impl FetchOptions {
    /// Parse from Python dict-like kwargs.
    pub fn from_pairs(pairs: &[(String, String)]) -> Self {
        let mut opts = Self::default();
        for (key, value) in pairs {
            match key.as_str() {
                "method" => opts.method = Some(value.clone()),
                "body" => opts.body = Some(value.clone()),
                _ => {}
            }
        }
        opts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_same_origin_request() {
        let origin = Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        };
        let options = FetchOptions::default();
        let req = build_fetch_request("https://example.com/api/data", &options, &origin).unwrap();
        assert_eq!(req.method, "GET");
        assert!(matches!(req.cors_mode, CorsMode::SameOrigin));
    }

    #[test]
    fn test_build_cross_origin_request() {
        let origin = Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        };
        let options = FetchOptions {
            method: Some("POST".into()),
            body: Some(r#"{"key": "value"}"#.into()),
            ..Default::default()
        };
        let req = build_fetch_request("https://api.other.com/data", &options, &origin).unwrap();
        assert_eq!(req.method, "POST");
        assert!(matches!(req.cors_mode, CorsMode::Cors));
    }

    #[test]
    fn test_invalid_url() {
        let origin = Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        };
        let result = build_fetch_request("not-a-url", &FetchOptions::default(), &origin);
        assert!(result.is_err());
    }
}
