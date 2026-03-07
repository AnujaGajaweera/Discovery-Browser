//! DOM bindings — Element, NodeList, ClassList, Style Rust types.
//!
//! These types represent DOM nodes from Servo's tree, exposed to Python
//! scripts via RustPython. In a full build, each wraps a ServoNodeRef.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A DOM element binding exposed to Python scripts.
#[derive(Debug, Clone)]
pub struct DomElement {
    pub node_id: u64,
    pub tag_name: String,
    pub id: String,
    pub class_name: String,
    pub attributes: HashMap<String, String>,
    pub inner_html: String,
    pub text_content: String,
    pub value: String,
    pub class_list: Vec<String>,
    pub style: HashMap<String, String>,
    pub children: Vec<u64>,
    pub parent_id: Option<u64>,
}

impl DomElement {
    pub fn new(node_id: u64, tag_name: &str) -> Self {
        Self {
            node_id,
            tag_name: tag_name.to_string(),
            id: String::new(),
            class_name: String::new(),
            attributes: HashMap::new(),
            inner_html: String::new(),
            text_content: String::new(),
            value: String::new(),
            class_list: Vec::new(),
            style: HashMap::new(),
            children: Vec::new(),
            parent_id: None,
        }
    }

    pub fn set_attribute(&mut self, name: &str, value: &str) {
        self.attributes.insert(name.to_string(), value.to_string());
        if name == "id" {
            self.id = value.to_string();
        } else if name == "class" {
            self.class_name = value.to_string();
            self.class_list = value.split_whitespace().map(String::from).collect();
        }
    }

    pub fn get_attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(|s| s.as_str())
    }

    pub fn remove_attribute(&mut self, name: &str) {
        self.attributes.remove(name);
    }

    pub fn class_list_add(&mut self, cls: &str) {
        if !self.class_list.contains(&cls.to_string()) {
            self.class_list.push(cls.to_string());
            self.class_name = self.class_list.join(" ");
        }
    }

    pub fn class_list_remove(&mut self, cls: &str) {
        self.class_list.retain(|c| c != cls);
        self.class_name = self.class_list.join(" ");
    }

    pub fn class_list_toggle(&mut self, cls: &str) -> bool {
        if self.class_list.contains(&cls.to_string()) {
            self.class_list_remove(cls);
            false
        } else {
            self.class_list_add(cls);
            true
        }
    }

    pub fn class_list_contains(&self, cls: &str) -> bool {
        self.class_list.contains(&cls.to_string())
    }

    pub fn set_style(&mut self, property: &str, value: &str) {
        self.style.insert(property.to_string(), value.to_string());
    }

    pub fn get_style(&self, property: &str) -> Option<&str> {
        self.style.get(property).map(|s| s.as_str())
    }
}

/// A list of DOM elements returned by querySelectorAll.
#[derive(Debug, Clone)]
pub struct NodeList {
    pub node_ids: Vec<u64>,
}

impl NodeList {
    pub fn new(node_ids: Vec<u64>) -> Self {
        Self { node_ids }
    }

    pub fn length(&self) -> usize {
        self.node_ids.len()
    }

    pub fn item(&self, index: usize) -> Option<u64> {
        self.node_ids.get(index).copied()
    }
}

/// Tracks DOM mutations for batching and IPC transmission to Servo.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomMutationBatch {
    pub mutations: Vec<DomMutationRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DomMutationRecord {
    SetAttribute { node_id: u64, name: String, value: String },
    RemoveAttribute { node_id: u64, name: String },
    SetInnerHtml { node_id: u64, html: String },
    SetTextContent { node_id: u64, text: String },
    SetStyle { node_id: u64, property: String, value: String },
    AddClass { node_id: u64, class: String },
    RemoveClass { node_id: u64, class: String },
    SetValue { node_id: u64, value: String },
}

impl DomMutationBatch {
    pub fn new() -> Self {
        Self { mutations: Vec::new() }
    }

    pub fn push(&mut self, record: DomMutationRecord) {
        self.mutations.push(record);
    }

    pub fn drain(&mut self) -> Vec<DomMutationRecord> {
        std::mem::take(&mut self.mutations)
    }

    pub fn is_empty(&self) -> bool {
        self.mutations.is_empty()
    }
}

impl Default for DomMutationBatch {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dom_element() {
        let mut el = DomElement::new(1, "div");
        el.set_attribute("id", "main");
        assert_eq!(el.id, "main");
        assert_eq!(el.get_attribute("id"), Some("main"));
    }

    #[test]
    fn test_class_list() {
        let mut el = DomElement::new(1, "div");
        el.class_list_add("active");
        el.class_list_add("visible");
        assert!(el.class_list_contains("active"));
        assert_eq!(el.class_name, "active visible");

        el.class_list_remove("active");
        assert!(!el.class_list_contains("active"));
        assert_eq!(el.class_name, "visible");
    }

    #[test]
    fn test_class_list_toggle() {
        let mut el = DomElement::new(1, "div");
        assert!(el.class_list_toggle("active")); // Add → true
        assert!(!el.class_list_toggle("active")); // Remove → false
    }
}
