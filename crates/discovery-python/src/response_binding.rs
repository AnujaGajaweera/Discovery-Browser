//! PyResponse — the Response object returned by fetch().
//!
//! Provides .json(), .text(), .status, .ok, .headers
//! Backed by the NetworkResponseMsg received from the Browser process via IPC.

use discovery_ipc::NetworkResponseMsg;
use serde_json::Value as JsonValue;

/// Python-facing Response object returned by fetch().
#[derive(Debug, Clone)]
pub struct PyResponse {
    pub status: u16,
    pub status_text: String,
    pub ok: bool,
    pub url: String,
    pub redirected: bool,
    pub headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl PyResponse {
    /// Create from an IPC NetworkResponseMsg.
    pub fn from_ipc(msg: &NetworkResponseMsg) -> Self {
        Self {
            status: msg.status,
            status_text: msg.status_text.clone(),
            ok: (200..300).contains(&msg.status),
            url: msg.url.to_string(),
            redirected: msg.redirected,
            headers: msg.headers.clone(),
            body: msg.body.clone(),
        }
    }

    /// .text() → string body
    pub fn text(&self) -> Result<String, String> {
        String::from_utf8(self.body.clone())
            .map_err(|e| format!("Response body is not valid UTF-8: {}", e))
    }

    /// .json() → parsed JSON value
    pub fn json(&self) -> Result<JsonValue, String> {
        let text = self.text()?;
        serde_json::from_str(&text)
            .map_err(|e| format!("Failed to parse JSON: {}", e))
    }

    /// .bytes() → raw body bytes
    pub fn bytes(&self) -> &[u8] {
        &self.body
    }

    /// Get a response header by name (case-insensitive).
    pub fn get_header(&self, name: &str) -> Option<&str> {
        let name_lower = name.to_lowercase();
        self.headers
            .iter()
            .find(|(k, _)| k.to_lowercase() == name_lower)
            .map(|(_, v)| v.as_str())
    }

    /// Get the Content-Type header.
    pub fn content_type(&self) -> Option<&str> {
        self.get_header("Content-Type")
    }

    /// Get the body length in bytes.
    pub fn content_length(&self) -> usize {
        self.body.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_response(status: u16, body: &str) -> PyResponse {
        PyResponse::from_ipc(&NetworkResponseMsg {
            id: discovery_ipc::RequestId(1),
            status,
            status_text: "OK".into(),
            headers: vec![
                ("Content-Type".into(), "application/json".into()),
            ],
            body: body.as_bytes().to_vec(),
            url: url::Url::parse("https://example.com/api").unwrap(),
            redirected: false,
        })
    }

    #[test]
    fn test_response_ok() {
        let resp = make_response(200, "hello");
        assert!(resp.ok);
        assert_eq!(resp.status, 200);
    }

    #[test]
    fn test_response_text() {
        let resp = make_response(200, "hello world");
        assert_eq!(resp.text().unwrap(), "hello world");
    }

    #[test]
    fn test_response_json() {
        let resp = make_response(200, r#"{"key": "value"}"#);
        let json = resp.json().unwrap();
        assert_eq!(json["key"], "value");
    }

    #[test]
    fn test_response_header() {
        let resp = make_response(200, "");
        assert_eq!(resp.get_header("content-type"), Some("application/json"));
    }

    #[test]
    fn test_response_not_ok() {
        let resp = make_response(404, "not found");
        assert!(!resp.ok);
    }
}
