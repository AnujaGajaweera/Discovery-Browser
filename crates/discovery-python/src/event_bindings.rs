//! Event bindings — backs pyscript.when() decorator.
//!
//! The `_discovery_events` internal module. Page authors never import this
//! directly; it is called by the frozen pyscript.py when @when() is used.

use std::collections::HashMap;

/// Registered event handler metadata.
#[derive(Debug, Clone)]
pub struct EventHandler {
    pub event_type: String,
    pub selector: Option<String>,
    pub handler_name: String,
    pub handler_id: u64,
}

/// Event registration backend for @when() decorator.
pub struct EventRegistry {
    handlers: Vec<EventHandler>,
    next_id: u64,
}

impl EventRegistry {
    pub fn new() -> Self {
        Self {
            handlers: Vec::new(),
            next_id: 1,
        }
    }

    /// Register a new event handler. Called by pyscript.when().
    pub fn register(
        &mut self,
        event_type: &str,
        selector: Option<&str>,
        handler_name: &str,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;

        let handler = EventHandler {
            event_type: event_type.to_string(),
            selector: selector.map(String::from),
            handler_name: handler_name.to_string(),
            handler_id: id,
        };

        tracing::debug!(
            "Event registered: {} {} → {} (id={})",
            event_type,
            selector.unwrap_or("*"),
            handler_name,
            id
        );

        self.handlers.push(handler);
        id
    }

    /// Unregister an event handler by ID.
    pub fn unregister(&mut self, handler_id: u64) {
        self.handlers.retain(|h| h.handler_id != handler_id);
    }

    /// Find all handlers matching an event type and target selector.
    pub fn find_handlers(
        &self,
        event_type: &str,
        target_selector: &str,
    ) -> Vec<&EventHandler> {
        self.handlers
            .iter()
            .filter(|h| {
                h.event_type == event_type
                    && h.selector
                        .as_ref()
                        .map(|s| selector_matches(s, target_selector))
                        .unwrap_or(true) // No selector = match all
            })
            .collect()
    }

    /// Find all handlers for a specific event type (regardless of selector).
    pub fn handlers_for_event(&self, event_type: &str) -> Vec<&EventHandler> {
        self.handlers
            .iter()
            .filter(|h| h.event_type == event_type)
            .collect()
    }

    /// Clear all registered handlers (called on VM destroy / navigation).
    pub fn clear(&mut self) {
        self.handlers.clear();
    }

    /// Get the total number of registered handlers.
    pub fn count(&self) -> usize {
        self.handlers.len()
    }
}

impl Default for EventRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Simple selector matching for event dispatch.
/// In a full build, this would use Servo's selector matching engine.
fn selector_matches(registered: &str, target: &str) -> bool {
    // Exact match: "#submit-btn" matches "#submit-btn"
    if registered == target {
        return true;
    }
    // Tag name match: "body" matches "body"
    if !registered.starts_with('#')
        && !registered.starts_with('.')
        && registered.to_lowercase() == target.to_lowercase()
    {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_and_find() {
        let mut registry = EventRegistry::new();
        registry.register("click", Some("#btn"), "on_click");
        let handlers = registry.find_handlers("click", "#btn");
        assert_eq!(handlers.len(), 1);
        assert_eq!(handlers[0].handler_name, "on_click");
    }

    #[test]
    fn test_unregister() {
        let mut registry = EventRegistry::new();
        let id = registry.register("click", Some("#btn"), "on_click");
        registry.unregister(id);
        assert_eq!(registry.count(), 0);
    }

    #[test]
    fn test_no_match_wrong_event() {
        let mut registry = EventRegistry::new();
        registry.register("click", Some("#btn"), "on_click");
        let handlers = registry.find_handlers("keydown", "#btn");
        assert!(handlers.is_empty());
    }

    #[test]
    fn test_clear() {
        let mut registry = EventRegistry::new();
        registry.register("click", Some("#a"), "h1");
        registry.register("click", Some("#b"), "h2");
        registry.clear();
        assert_eq!(registry.count(), 0);
    }
}
