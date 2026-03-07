//! Servo DOM ↔ RustPython PyClass bridge.
//!
//! Translates DOM mutations from RustPython (Python code changing innerHTML, etc.)
//! into Servo DOM operations, and translates Servo DOM queries into Python objects.

use discovery_python::dom_bindings::{DomElement, DomMutationBatch, DomMutationRecord};
use std::collections::HashMap;

/// Bridge between Servo's DOM tree and RustPython's Python objects.
pub struct DomBridge {
    /// Cache of Python-visible DOM elements by node ID.
    elements: HashMap<u64, DomElement>,
    /// Pending mutation batch to apply to Servo.
    pending_mutations: DomMutationBatch,
    /// Next node ID for new elements.
    next_node_id: u64,
}

impl DomBridge {
    pub fn new() -> Self {
        Self {
            elements: HashMap::new(),
            pending_mutations: DomMutationBatch::new(),
            next_node_id: 1,
        }
    }

    /// Register a Servo DOM node so it can be accessed from Python.
    pub fn register_element(&mut self, tag_name: &str) -> u64 {
        let id = self.next_node_id;
        self.next_node_id += 1;
        let element = DomElement::new(id, tag_name);
        self.elements.insert(id, element);
        id
    }

    /// Get a DOM element by node ID.
    pub fn get_element(&self, node_id: u64) -> Option<&DomElement> {
        self.elements.get(&node_id)
    }

    /// Get a mutable DOM element by node ID.
    pub fn get_element_mut(&mut self, node_id: u64) -> Option<&mut DomElement> {
        self.elements.get_mut(&node_id)
    }

    /// Record a DOM mutation (from Python) for later application to Servo.
    pub fn record_mutation(&mut self, mutation: DomMutationRecord) {
        self.pending_mutations.push(mutation);
    }

    /// Apply pending mutations to the Servo DOM tree.
    ///
    /// Returns the batch of mutations that were applied.
    pub fn apply_mutations(&mut self) -> Vec<DomMutationRecord> {
        let mutations = self.pending_mutations.drain();
        tracing::debug!("Applying {} DOM mutations to Servo", mutations.len());

        // In production, each mutation would:
        // 1. Find the Servo DOM node by ID
        // 2. Apply the mutation (setAttribute, innerHTML, etc.)
        // 3. Trigger Servo layout invalidation
        // 4. Schedule WebRender repaint

        for mutation in &mutations {
            match mutation {
                DomMutationRecord::SetAttribute { node_id, name, value } => {
                    if let Some(el) = self.elements.get_mut(node_id) {
                        el.set_attribute(name, value);
                    }
                }
                DomMutationRecord::SetInnerHtml { node_id, html } => {
                    if let Some(el) = self.elements.get_mut(node_id) {
                        el.inner_html = html.clone();
                    }
                }
                DomMutationRecord::SetTextContent { node_id, text } => {
                    if let Some(el) = self.elements.get_mut(node_id) {
                        el.text_content = text.clone();
                    }
                }
                DomMutationRecord::AddClass { node_id, class } => {
                    if let Some(el) = self.elements.get_mut(node_id) {
                        el.class_list_add(class);
                    }
                }
                DomMutationRecord::RemoveClass { node_id, class } => {
                    if let Some(el) = self.elements.get_mut(node_id) {
                        el.class_list_remove(class);
                    }
                }
                DomMutationRecord::SetStyle { node_id, property, value } => {
                    if let Some(el) = self.elements.get_mut(node_id) {
                        el.set_style(property, value);
                    }
                }
                DomMutationRecord::SetValue { node_id, value } => {
                    if let Some(el) = self.elements.get_mut(node_id) {
                        el.value = value.clone();
                    }
                }
                DomMutationRecord::RemoveAttribute { node_id, name } => {
                    if let Some(el) = self.elements.get_mut(node_id) {
                        el.remove_attribute(name);
                    }
                }
            }
        }

        mutations
    }

    /// Clear all elements (called on navigation / VM destroy).
    pub fn clear(&mut self) {
        self.elements.clear();
        self.pending_mutations = DomMutationBatch::new();
        self.next_node_id = 1;
    }

    /// Get the number of tracked elements.
    pub fn element_count(&self) -> usize {
        self.elements.len()
    }
}

impl Default for DomBridge {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_and_get() {
        let mut bridge = DomBridge::new();
        let id = bridge.register_element("div");
        let el = bridge.get_element(id).unwrap();
        assert_eq!(el.tag_name, "div");
    }

    #[test]
    fn test_mutation_batch() {
        let mut bridge = DomBridge::new();
        let id = bridge.register_element("p");
        bridge.record_mutation(DomMutationRecord::SetTextContent {
            node_id: id,
            text: "Hello".into(),
        });
        let mutations = bridge.apply_mutations();
        assert_eq!(mutations.len(), 1);
        assert_eq!(bridge.get_element(id).unwrap().text_content, "Hello");
    }
}
