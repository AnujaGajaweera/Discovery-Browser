//! `document` global — PyScript-compatible DOM root.
//!
//! Provides: querySelector, querySelectorAll, getElementById,
//! createElement, title, body, head, cookie.
//!
//! Backed by Servo's DOM — no JS proxy involved.

use discovery_error::Origin;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The `document` global object exposed to page scripts.
///
/// In a full RustPython build, this would be `#[pyclass]`.
/// It bridges PyScript's `document` API to Servo's DOM tree.
#[derive(Debug, Clone)]
pub struct DocumentGlobal {
    /// Origin of the page owning this document.
    pub origin: Origin,
    /// The document title.
    pub title: String,
    /// The document URL.
    pub url: String,
    /// Cookie string for this origin.
    pub cookie: String,
    /// The document's ready state.
    pub ready_state: ReadyState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadyState {
    Loading,
    Interactive,
    Complete,
}

impl std::fmt::Display for ReadyState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadyState::Loading => write!(f, "loading"),
            ReadyState::Interactive => write!(f, "interactive"),
            ReadyState::Complete => write!(f, "complete"),
        }
    }
}

impl DocumentGlobal {
    /// Create a new document global for the given origin.
    pub fn new(origin: Origin, url: String) -> Self {
        Self {
            origin,
            title: String::new(),
            url,
            cookie: String::new(),
            ready_state: ReadyState::Loading,
        }
    }

    // ── PyScript interface methods ──────────────────────────────────────

    /// querySelector(selector) → Element or None
    ///
    /// In a full build, this calls into Servo's DOM to find the first
    /// matching element and wraps it in a RustPython PyObject.
    pub fn query_selector(&self, _selector: &str) -> Option<u64> {
        // Returns node_id of the first matching element
        // In production: servo_dom.query_selector(selector).map(|n| n.id())
        None
    }

    /// querySelectorAll(selector) → list of Elements
    pub fn query_selector_all(&self, _selector: &str) -> Vec<u64> {
        Vec::new()
    }

    /// getElementById(id) → Element or None
    pub fn get_element_by_id(&self, id: &str) -> Option<u64> {
        self.query_selector(&format!("#{}", id))
    }

    /// createElement(tag) → new Element
    pub fn create_element(&self, _tag: &str) -> u64 {
        // In production: create a new Servo DOM node
        0
    }

    /// Get the document title.
    pub fn get_title(&self) -> &str {
        &self.title
    }

    /// Set the document title.
    pub fn set_title(&mut self, title: String) {
        self.title = title;
    }

    /// Get the document URL.
    pub fn get_url(&self) -> &str {
        &self.url
    }

    /// Get the document ready state.
    pub fn get_ready_state(&self) -> ReadyState {
        self.ready_state
    }

    /// Set the document ready state.
    pub fn set_ready_state(&mut self, state: ReadyState) {
        self.ready_state = state;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_document_creation() {
        let origin = Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        };
        let doc = DocumentGlobal::new(origin, "https://example.com/".into());
        assert_eq!(doc.get_url(), "https://example.com/");
        assert_eq!(doc.get_ready_state(), ReadyState::Loading);
    }

    #[test]
    fn test_document_title() {
        let origin = Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        };
        let mut doc = DocumentGlobal::new(origin, "https://example.com/".into());
        doc.set_title("Hello World".into());
        assert_eq!(doc.get_title(), "Hello World");
    }
}
