//! # discovery-error
//!
//! Unified error taxonomy for the Discovery Browser.
//! All crates in the workspace depend on this crate for consistent error handling.
//!
//! Every fallible operation in Discovery returns `Result<T, DiscoveryError>`.
//! No panics in release builds. No unwrap. No expect.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The unified error type for all Discovery subsystems.
///
/// Each variant corresponds to a distinct subsystem and wraps
/// a more specific error type for that domain.
#[derive(Debug, Error)]
pub enum DiscoveryError {
    // ── Network errors ──────────────────────────────────────────────────
    #[error("Network error: {0}")]
    Network(#[from] NetworkError),

    // ── Storage errors ──────────────────────────────────────────────────
    #[error("Storage error: {0}")]
    Storage(#[from] StorageError),

    // ── Python runtime errors ───────────────────────────────────────────
    #[error("Python runtime error: {0}")]
    Python(#[from] PythonError),

    // ── IPC errors ──────────────────────────────────────────────────────
    #[error("IPC error: {0}")]
    Ipc(#[from] IpcError),

    // ── Rendering errors ────────────────────────────────────────────────
    #[error("Rendering error: {0}")]
    Rendering(#[from] RenderingError),

    // ── Security errors ─────────────────────────────────────────────────
    #[error("Security error: {0}")]
    Security(#[from] SecurityError),

    // ── Navigation errors ───────────────────────────────────────────────
    #[error("Navigation error: {0}")]
    Navigation(#[from] NavigationError),

    // ── UI errors ───────────────────────────────────────────────────────
    #[error("UI error: {0}")]
    Ui(#[from] UiError),

    // ── Generic I/O ─────────────────────────────────────────────────────
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Network subsystem errors.
#[derive(Debug, Error, Serialize, Deserialize, Clone)]
pub enum NetworkError {
    #[error("Connection failed: {url} — {reason}")]
    ConnectionFailed { url: String, reason: String },

    #[error("TLS handshake failed: {host} — {reason}")]
    TlsError { host: String, reason: String },

    #[error("HTTP error {status}: {url}")]
    HttpStatus { status: u16, url: String },

    #[error("CORS rejected: {origin} → {target}")]
    CorsRejected { origin: String, target: String },

    #[error("DNS resolution failed: {host}")]
    DnsError { host: String },

    #[error("Request timeout: {url} after {timeout_ms}ms")]
    Timeout { url: String, timeout_ms: u64 },

    #[error("Redirect loop detected: {url} (depth {depth})")]
    RedirectLoop { url: String, depth: u32 },

    #[error("Invalid URL: {url} — {reason}")]
    InvalidUrl { url: String, reason: String },

    #[error("Request cancelled")]
    Cancelled,

    #[error("CSP violation: {directive}")]
    CspViolation { directive: String },
}

/// Storage subsystem errors.
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sqlite(String),

    #[error("Storage quota exceeded for origin {origin}: {used_bytes}/{max_bytes} bytes")]
    QuotaExceeded {
        origin: String,
        used_bytes: u64,
        max_bytes: u64,
    },

    #[error("Preference not found: {key}")]
    PreferenceNotFound { key: String },

    #[error("Invalid preference value for {key}: {reason}")]
    InvalidPreference { key: String, reason: String },

    #[error("Migration failed from v{from} to v{to}: {reason}")]
    MigrationFailed { from: u32, to: u32, reason: String },

    #[error("Bookmark not found: {id}")]
    BookmarkNotFound { id: String },

    #[error("Storage I/O error: {0}")]
    Io(String),
}

/// Python runtime errors — surfaced to DevTools and error pages.
#[derive(Debug, Error, Serialize, Deserialize, Clone)]
pub enum PythonError {
    #[error("Python syntax error in {filename}:{line}: {message}")]
    SyntaxError {
        filename: String,
        line: u32,
        message: String,
    },

    #[error("Python runtime error: {error_type}: {message}")]
    RuntimeError {
        error_type: String,
        message: String,
        traceback: Option<String>,
    },

    #[error("Import denied: module '{module}' is not allowed in page scripts")]
    ImportDenied { module: String },

    #[error("VM initialization failed: {reason}")]
    VmInitFailed { reason: String },

    #[error("Script execution timeout after {timeout_ms}ms")]
    ExecutionTimeout { timeout_ms: u64 },

    #[error("Script execution failed: {message}")]
    ExecutionFailed { message: String },

    #[error("VM destroyed — origin navigated away")]
    VmDestroyed,

    #[error("sandbox violation: {reason}")]
    SandboxViolation { reason: String },
}

/// IPC errors between Browser and Content processes.
#[derive(Debug, Error)]
pub enum IpcError {
    #[error("IPC channel disconnected")]
    Disconnected,

    #[error("IPC send failed: {reason}")]
    SendFailed { reason: String },

    #[error("IPC receive timeout after {timeout_ms}ms")]
    ReceiveTimeout { timeout_ms: u64 },

    #[error("IPC deserialization failed: {reason}")]
    DeserializationFailed { reason: String },

    #[error("Unexpected IPC message type: expected {expected}, got {actual}")]
    UnexpectedMessage { expected: String, actual: String },
}

/// Rendering engine errors.
#[derive(Debug, Error)]
pub enum RenderingError {
    #[error("Servo initialization failed: {reason}")]
    ServoInitFailed { reason: String },

    #[error("WebRender error: {reason}")]
    WebRender { reason: String },

    #[error("DOM mutation failed: {reason}")]
    DomMutation { reason: String },

    #[error("Layout error: {reason}")]
    Layout { reason: String },

    #[error("GPU surface creation failed: {reason}")]
    GpuSurface { reason: String },
}

/// Security subsystem errors.
#[derive(Debug, Error, Serialize, Deserialize, Clone)]
pub enum SecurityError {
    #[error("Origin mismatch: {requesting} cannot access {target}")]
    OriginMismatch { requesting: String, target: String },

    #[error("Permission denied: {permission} for origin {origin}")]
    PermissionDenied { permission: String, origin: String },

    #[error("Seccomp installation failed: {reason}")]
    SeccompFailed { reason: String },

    #[error("Landlock restriction failed: {reason}")]
    LandlockFailed { reason: String },

    #[error("CSP violation: {directive} blocks {resource}")]
    CspViolation { directive: String, resource: String },

    #[error("Sandbox escape attempt detected: {detail}")]
    SandboxEscape { detail: String },
}

/// Navigation errors.
#[derive(Debug, Error)]
pub enum NavigationError {
    #[error("URL parse error: {input} — {reason}")]
    UrlParse { input: String, reason: String },

    #[error("Blocked navigation to {url}: {reason}")]
    Blocked { url: String, reason: String },

    #[error("Page load failed: {url} — {reason}")]
    LoadFailed { url: String, reason: String },

    #[error("History navigation out of bounds: index {index}, length {length}")]
    HistoryBounds { index: i32, length: usize },
}

/// UI subsystem errors.
#[derive(Debug, Error)]
pub enum UiError {
    #[error("Window creation failed: {reason}")]
    WindowCreation { reason: String },

    #[error("GPU adapter not found")]
    NoGpuAdapter,

    #[error("GPU device request failed: {reason}")]
    GpuDevice { reason: String },

    #[error("Render pipeline error: {reason}")]
    RenderPipeline { reason: String },

    #[error("Font loading failed: {font}: {reason}")]
    FontLoad { font: String, reason: String },
}

/// Convenience type alias used throughout all Discovery crates.
pub type Result<T> = std::result::Result<T, DiscoveryError>;

/// Origin representation for same-origin policy enforcement.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Origin {
    pub scheme: String,
    pub host: String,
    pub port: u16,
}

impl Origin {
    /// Parse an Origin from a URL.
    pub fn from_url(url: &url::Url) -> std::result::Result<Self, NavigationError> {
        let scheme = url.scheme().to_string();
        let host = url.host_str().unwrap_or("localhost").to_string();
        let port = url.port_or_known_default().unwrap_or(match scheme.as_str() {
            "https" => 443,
            "http" => 80,
            "discovery" => 0,
            _ => 0,
        });

        Ok(Self { scheme, host, port })
    }

    /// Check if two origins are the same per the same-origin policy.
    pub fn same_origin(&self, other: &Origin) -> bool {
        self.scheme == other.scheme && self.host == other.host && self.port == other.port
    }

    /// Returns the serialized origin string (e.g., "https://example.com:443").
    pub fn to_string_representation(&self) -> String {
        if (self.scheme == "https" && self.port == 443)
            || (self.scheme == "http" && self.port == 80)
        {
            format!("{}://{}", self.scheme, self.host)
        } else {
            format!("{}://{}:{}", self.scheme, self.host, self.port)
        }
    }
}

impl std::fmt::Display for Origin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_string_representation())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_origin_from_url() {
        let url = url::Url::parse("https://example.com/path?q=1").unwrap();
        let origin = Origin::from_url(&url).unwrap();
        assert_eq!(origin.scheme, "https");
        assert_eq!(origin.host, "example.com");
        assert_eq!(origin.port, 443);
    }

    #[test]
    fn test_same_origin() {
        let a = Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        };
        let b = Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        };
        let c = Origin {
            scheme: "http".into(),
            host: "example.com".into(),
            port: 80,
        };
        assert!(a.same_origin(&b));
        assert!(!a.same_origin(&c));
    }

    #[test]
    fn test_origin_display() {
        let origin = Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        };
        assert_eq!(origin.to_string(), "https://example.com");

        let custom_port = Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 8443,
        };
        assert_eq!(custom_port.to_string(), "https://example.com:8443");
    }

    #[test]
    fn test_error_display() {
        let err = DiscoveryError::Network(NetworkError::ConnectionFailed {
            url: "https://example.com".into(),
            reason: "refused".into(),
        });
        assert!(err.to_string().contains("Connection failed"));
    }
}
