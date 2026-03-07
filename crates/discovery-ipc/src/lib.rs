//! # discovery-ipc
//!
//! Typed IPC message schema for communication between the Browser process
//! (trusted, privileged) and Content processes (sandboxed, per-origin).
//!
//! All messages are serializable via serde. No raw pointers, no shared memory,
//! no Arcs — pure data that is safe to cross process boundaries.
//!
//! The Browser process owns all network I/O and persistent storage.
//! Content processes communicate exclusively through these message types.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use discovery_error::{Origin, PythonError};
use serde::{Deserialize, Serialize};
use url::Url;

// ─── ID Types ───────────────────────────────────────────────────────────────

/// Unique identifier for a browser tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TabId(pub u64);

/// Unique identifier for a network request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RequestId(pub u64);

/// Unique identifier for a timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TimerHandle(pub u64);

/// Unique identifier for a storage operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StorageOpId(pub u64);

// ─── Browser → Content Messages ─────────────────────────────────────────────

/// Messages sent from the trusted Browser process to a sandboxed Content process.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BrowserToContent {
    /// Navigate to a new URL. Content process should load and render the page.
    Navigate(NavigateMsg),

    /// A DOM event has been dispatched (e.g., from user interaction).
    FireEvent(DomEventMsg),

    /// Response to a network request initiated by the content process.
    NetworkResponse(NetworkResponseMsg),

    /// A timer has fired; content process should execute the callback.
    TimerFired(TimerHandle),

    /// Response to a storage operation requested by the content process.
    StorageResponse(StorageResponseMsg),

    /// A permission request was granted by the user.
    PermissionGranted(PermissionRequest),

    /// A permission request was denied by the user.
    PermissionDenied(PermissionRequest),

    /// Browser window was resized — content should adjust viewport.
    ViewportResized(ViewportSize),

    /// Graceful shutdown request.
    Shutdown,
}

/// Messages sent from a sandboxed Content process to the trusted Browser process.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ContentToBrowser {
    /// Page has finished initial load and is ready for interaction.
    PageReady(PageMetadata),

    /// Page title has changed (update tab bar).
    TitleChanged(String),

    /// Page favicon has changed (update tab bar).
    FaviconChanged(FaviconData),

    /// DOM mutation batch — used for DevTools DOM inspector sync.
    DomMutation(DomMutationMsg),

    /// Content process needs to make a network request (no direct socket access).
    NetworkRequest(NetworkRequestMsg),

    /// Content process wants to register a timer.
    TimerRequest(TimerRequestMsg),

    /// Content process wants to perform a storage operation.
    StorageRequest(StorageRequestMsg),

    /// Console output from page Python script.
    ConsoleMessage(ConsoleMsg),

    /// Content process is requesting a user permission.
    PermissionRequest(PermissionRequest),

    /// A Python error occurred in page script execution.
    PythonError(PythonError),

    /// Content process has crashed — sends best-effort crash report.
    Crashed(CrashReport),

    /// Content process wants to navigate to a new URL (e.g., location.href = ...).
    NavigationRequest(Url),

    /// Content process requests the browser open a download.
    DownloadRequest(DownloadRequestMsg),
}

// ─── Navigation Messages ────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavigateMsg {
    pub url: Url,
    pub referrer: Option<Url>,
    pub is_reload: bool,
}

// ─── DOM Event Messages ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomEventMsg {
    pub event_type: String,
    pub target_node_id: u64,
    pub target_selector: Option<String>,
    pub bubbles: bool,
    pub cancelable: bool,
    pub detail: EventDetail,
    pub timestamp_ms: f64,
}

/// Event-specific detail payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EventDetail {
    Mouse {
        client_x: f64,
        client_y: f64,
        button: u16,
        buttons: u16,
    },
    Keyboard {
        key: String,
        code: String,
        alt_key: bool,
        ctrl_key: bool,
        shift_key: bool,
        meta_key: bool,
        repeat: bool,
    },
    Input {
        value: String,
        input_type: String,
    },
    Focus,
    Submit,
    Load,
    Scroll {
        scroll_x: f64,
        scroll_y: f64,
    },
    Resize {
        width: f64,
        height: f64,
    },
    Generic,
}

// ─── Network Messages ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkRequestMsg {
    pub id: RequestId,
    pub url: Url,
    pub method: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub origin: Origin,
    pub cors_mode: CorsMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CorsMode {
    SameOrigin,
    Cors,
    NoCors,
    Navigate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkResponseMsg {
    pub id: RequestId,
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub url: Url,
    pub redirected: bool,
}

// ─── Timer Messages ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimerRequestMsg {
    pub handle: TimerHandle,
    pub delay_ms: u64,
    pub repeating: bool,
}

// ─── Storage Messages ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageRequestMsg {
    pub id: StorageOpId,
    pub origin: Origin,
    pub operation: StorageOperation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StorageOperation {
    GetItem { key: String },
    SetItem { key: String, value: String },
    RemoveItem { key: String },
    Clear,
    Length,
    Key { index: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageResponseMsg {
    pub id: StorageOpId,
    pub result: StorageResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StorageResult {
    Value(Option<String>),
    Length(u32),
    Ok,
    Error(String),
}

// ─── Console Messages ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsoleMsg {
    pub level: ConsoleLevel,
    pub text: String,
    pub url: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsoleLevel {
    Log,
    Info,
    Warn,
    Error,
    Debug,
}

impl std::fmt::Display for ConsoleLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConsoleLevel::Log => write!(f, "LOG"),
            ConsoleLevel::Info => write!(f, "INFO"),
            ConsoleLevel::Warn => write!(f, "WARN"),
            ConsoleLevel::Error => write!(f, "ERROR"),
            ConsoleLevel::Debug => write!(f, "DEBUG"),
        }
    }
}

// ─── Permission Messages ────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionRequest {
    pub origin: Origin,
    pub permission: PermissionType,
    pub request_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PermissionType {
    Clipboard,
    Notifications,
    Geolocation,
    Camera,
    Microphone,
    Storage,
}

impl std::fmt::Display for PermissionType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PermissionType::Clipboard => write!(f, "clipboard"),
            PermissionType::Notifications => write!(f, "notifications"),
            PermissionType::Geolocation => write!(f, "geolocation"),
            PermissionType::Camera => write!(f, "camera"),
            PermissionType::Microphone => write!(f, "microphone"),
            PermissionType::Storage => write!(f, "persistent-storage"),
        }
    }
}

// ─── Crash Report ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrashReport {
    pub origin: Option<Origin>,
    pub message: String,
    pub backtrace: String,
    pub timestamp: u64,
}

// ─── Page Metadata ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageMetadata {
    pub url: Url,
    pub title: String,
    pub origin: Origin,
    pub content_type: String,
    pub has_python_scripts: bool,
}

// ─── Favicon ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FaviconData {
    pub url: Option<Url>,
    pub data: Vec<u8>,
    pub mime_type: String,
}

// ─── Viewport ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ViewportSize {
    pub width: u32,
    pub height: u32,
    pub device_pixel_ratio: f64,
}

// ─── DOM Mutation ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomMutationMsg {
    pub mutations: Vec<DomMutation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DomMutation {
    SetAttribute {
        node_id: u64,
        name: String,
        value: String,
    },
    RemoveAttribute {
        node_id: u64,
        name: String,
    },
    SetTextContent {
        node_id: u64,
        text: String,
    },
    SetInnerHtml {
        node_id: u64,
        html: String,
    },
    AppendChild {
        parent_id: u64,
        child_html: String,
    },
    RemoveChild {
        parent_id: u64,
        child_id: u64,
    },
    SetStyle {
        node_id: u64,
        property: String,
        value: String,
    },
    AddClass {
        node_id: u64,
        class: String,
    },
    RemoveClass {
        node_id: u64,
        class: String,
    },
}

// ─── Download ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadRequestMsg {
    pub url: Url,
    pub suggested_filename: Option<String>,
    pub mime_type: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_browser_to_content_serialization() {
        let msg = BrowserToContent::Navigate(NavigateMsg {
            url: Url::parse("https://example.com").unwrap(),
            referrer: None,
            is_reload: false,
        });
        let json = serde_json::to_string(&msg).unwrap();
        let _: BrowserToContent = serde_json::from_str(&json).unwrap();
    }

    #[test]
    fn test_content_to_browser_serialization() {
        let msg = ContentToBrowser::ConsoleMessage(ConsoleMsg {
            level: ConsoleLevel::Log,
            text: "Hello from Python".into(),
            url: Some("https://example.com/app.py".into()),
            line: Some(42),
            column: Some(1),
            timestamp_ms: 1234567890,
        });
        let json = serde_json::to_string(&msg).unwrap();
        let _: ContentToBrowser = serde_json::from_str(&json).unwrap();
    }

    #[test]
    fn test_crash_report_serialization() {
        let report = CrashReport {
            origin: Some(Origin {
                scheme: "https".into(),
                host: "example.com".into(),
                port: 443,
            }),
            message: "panicked at 'assertion failed'".into(),
            backtrace: "   0: std::backtrace::Backtrace::create\n".into(),
            timestamp: 1234567890,
        };
        let json = serde_json::to_string(&report).unwrap();
        let deserialized: CrashReport = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.message, report.message);
    }

    #[test]
    fn test_dom_event_msg() {
        let event = DomEventMsg {
            event_type: "click".into(),
            target_node_id: 42,
            target_selector: Some("#submit-btn".into()),
            bubbles: true,
            cancelable: true,
            detail: EventDetail::Mouse {
                client_x: 100.0,
                client_y: 200.0,
                button: 0,
                buttons: 1,
            },
            timestamp_ms: 1234.5,
        };
        let json = serde_json::to_string(&event).unwrap();
        let _: DomEventMsg = serde_json::from_str(&json).unwrap();
    }
}
