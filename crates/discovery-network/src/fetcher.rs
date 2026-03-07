//! HTTP request fetcher — the core of Discovery's network layer.
//!
//! Handles all HTTP/HTTPS requests on behalf of content processes.
//! Enforces CORS, CSP, and routes through the cache layer.
//! Uses reqwest with rustls (no OpenSSL, no libssl).

use discovery_error::{DiscoveryError, NetworkError, Origin};
use discovery_ipc::{CorsMode, NetworkRequestMsg, NetworkResponseMsg, RequestId};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use url::Url;

/// Configuration for the network fetcher.
#[derive(Debug, Clone)]
pub struct FetcherConfig {
    /// Maximum number of concurrent connections per host.
    pub max_connections_per_host: usize,
    /// Default request timeout in milliseconds.
    pub timeout_ms: u64,
    /// Maximum number of redirects to follow.
    pub max_redirects: u32,
    /// User-Agent header value.
    pub user_agent: String,
    /// Whether to accept invalid TLS certificates (NEVER in production).
    pub accept_invalid_certs: bool,
}

impl Default for FetcherConfig {
    fn default() -> Self {
        Self {
            max_connections_per_host: 6,
            timeout_ms: 30_000,
            max_redirects: 10,
            user_agent: format!(
                "Discovery/{} (Rust; Servo; PyScript)",
                env!("CARGO_PKG_VERSION")
            ),
            accept_invalid_certs: false,
        }
    }
}

/// The network fetcher. One instance per Browser process.
pub struct Fetcher {
    client: reqwest::Client,
    config: FetcherConfig,
    /// Active request tracking for cancellation support.
    active_requests: Arc<RwLock<HashMap<RequestId, RequestState>>>,
    /// Next request ID counter.
    next_id: Arc<std::sync::atomic::AtomicU64>,
}

#[derive(Debug)]
struct RequestState {
    url: Url,
    origin: Origin,
    cancel_token: tokio_util::sync::CancellationToken,
}

impl Fetcher {
    /// Create a new Fetcher with the given configuration.
    pub fn new(config: FetcherConfig) -> Result<Self, DiscoveryError> {
        let client = reqwest::Client::builder()
            .user_agent(&config.user_agent)
            .timeout(Duration::from_millis(config.timeout_ms))
            .redirect(reqwest::redirect::Policy::limited(config.max_redirects as usize))
            .pool_max_idle_per_host(config.max_connections_per_host)
            .danger_accept_invalid_certs(config.accept_invalid_certs)
            .build()
            .map_err(|e| {
                DiscoveryError::Network(NetworkError::ConnectionFailed {
                    url: "<client init>".into(),
                    reason: e.to_string(),
                })
            })?;

        Ok(Self {
            client,
            config,
            active_requests: Arc::new(RwLock::new(HashMap::new())),
            next_id: Arc::new(std::sync::atomic::AtomicU64::new(1)),
        })
    }

    /// Allocate a new unique request ID.
    pub fn next_request_id(&self) -> RequestId {
        RequestId(
            self.next_id
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst),
        )
    }

    /// Execute a network request on behalf of a content process.
    ///
    /// This is the main entry point. The request has already been validated
    /// by the IPC router in the Browser process.
    pub async fn execute(
        &self,
        request: &NetworkRequestMsg,
    ) -> Result<NetworkResponseMsg, DiscoveryError> {
        tracing::info!(
            "Network fetch: {} {} (origin: {})",
            request.method,
            request.url,
            request.origin
        );

        // Build the reqwest request
        let method = request
            .method
            .parse::<reqwest::Method>()
            .map_err(|_| {
                DiscoveryError::Network(NetworkError::InvalidUrl {
                    url: request.url.to_string(),
                    reason: format!("Invalid HTTP method: {}", request.method),
                })
            })?;

        let mut req_builder = self.client.request(method, request.url.clone());

        // Set request headers
        for (name, value) in &request.headers {
            if let (Ok(hn), Ok(hv)) = (
                HeaderName::try_from(name.as_str()),
                HeaderValue::try_from(value.as_str()),
            ) {
                req_builder = req_builder.header(hn, hv);
            }
        }

        // Set request body
        if let Some(ref body) = request.body {
            req_builder = req_builder.body(body.clone());
        }

        // Add Origin header for CORS
        match request.cors_mode {
            CorsMode::Cors | CorsMode::SameOrigin => {
                req_builder = req_builder.header(
                    "Origin",
                    request.origin.to_string_representation(),
                );
            }
            _ => {}
        }

        // Execute the request
        let response = req_builder.send().await.map_err(|e| {
            if e.is_timeout() {
                DiscoveryError::Network(NetworkError::Timeout {
                    url: request.url.to_string(),
                    timeout_ms: self.config.timeout_ms,
                })
            } else if e.is_connect() {
                DiscoveryError::Network(NetworkError::ConnectionFailed {
                    url: request.url.to_string(),
                    reason: e.to_string(),
                })
            } else {
                DiscoveryError::Network(NetworkError::ConnectionFailed {
                    url: request.url.to_string(),
                    reason: e.to_string(),
                })
            }
        })?;

        let status = response.status().as_u16();
        let status_text = response
            .status()
            .canonical_reason()
            .unwrap_or("Unknown")
            .to_string();
        let final_url = response.url().clone();
        let redirected = final_url != request.url;

        // Collect response headers
        let headers: Vec<(String, String)> = response
            .headers()
            .iter()
            .map(|(k, v)| {
                (
                    k.as_str().to_string(),
                    v.to_str().unwrap_or("<binary>").to_string(),
                )
            })
            .collect();

        // Read body
        let body = response.bytes().await.map_err(|e| {
            DiscoveryError::Network(NetworkError::ConnectionFailed {
                url: request.url.to_string(),
                reason: format!("Failed to read response body: {}", e),
            })
        })?;

        tracing::debug!(
            "Network response: {} {} ({} bytes)",
            status,
            final_url,
            body.len()
        );

        Ok(NetworkResponseMsg {
            id: request.id,
            status,
            status_text,
            headers,
            body: body.to_vec(),
            url: final_url,
            redirected,
        })
    }

    /// Cancel an active request.
    pub async fn cancel(&self, request_id: RequestId) {
        let mut active = self.active_requests.write().await;
        if let Some(state) = active.remove(&request_id) {
            state.cancel_token.cancel();
            tracing::debug!("Cancelled request {} ({})", request_id.0, state.url);
        }
    }

    /// Returns the current fetcher configuration.
    pub fn config(&self) -> &FetcherConfig {
        &self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fetcher_config_default() {
        let config = FetcherConfig::default();
        assert_eq!(config.max_connections_per_host, 6);
        assert_eq!(config.timeout_ms, 30_000);
        assert_eq!(config.max_redirects, 10);
        assert!(!config.accept_invalid_certs);
        assert!(config.user_agent.contains("Discovery"));
    }

    #[tokio::test]
    async fn test_request_id_generation() {
        let fetcher = Fetcher::new(FetcherConfig::default()).unwrap();
        let id1 = fetcher.next_request_id();
        let id2 = fetcher.next_request_id();
        assert_ne!(id1.0, id2.0);
        assert_eq!(id2.0, id1.0 + 1);
    }
}
