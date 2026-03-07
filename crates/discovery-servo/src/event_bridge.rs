//! Servo input events → Python event dispatch.

use discovery_ipc::{DomEventMsg, EventDetail};

/// Map Servo input events to DomEventMsg for Python dispatch.
pub struct EventBridge;

impl EventBridge {
    /// Map a mouse click to a DomEventMsg.
    pub fn mouse_click(
        target_node_id: u64,
        target_selector: Option<String>,
        x: f64,
        y: f64,
        button: u16,
    ) -> DomEventMsg {
        DomEventMsg {
            event_type: "click".into(),
            target_node_id,
            target_selector,
            bubbles: true,
            cancelable: true,
            detail: EventDetail::Mouse {
                client_x: x,
                client_y: y,
                button,
                buttons: 1 << button,
            },
            timestamp_ms: Self::now_ms(),
        }
    }

    /// Map a keydown event to a DomEventMsg.
    pub fn keydown(
        target_node_id: u64,
        key: &str,
        code: &str,
        modifiers: KeyModifiers,
    ) -> DomEventMsg {
        DomEventMsg {
            event_type: "keydown".into(),
            target_node_id,
            target_selector: None,
            bubbles: true,
            cancelable: true,
            detail: EventDetail::Keyboard {
                key: key.into(),
                code: code.into(),
                alt_key: modifiers.alt,
                ctrl_key: modifiers.ctrl,
                shift_key: modifiers.shift,
                meta_key: modifiers.meta,
                repeat: modifiers.repeat,
            },
            timestamp_ms: Self::now_ms(),
        }
    }

    /// Map a load event.
    pub fn load(target_node_id: u64) -> DomEventMsg {
        DomEventMsg {
            event_type: "load".into(),
            target_node_id,
            target_selector: Some("body".into()),
            bubbles: false,
            cancelable: false,
            detail: EventDetail::Load,
            timestamp_ms: Self::now_ms(),
        }
    }

    /// Map a submit event.
    pub fn submit(target_node_id: u64, target_selector: Option<String>) -> DomEventMsg {
        DomEventMsg {
            event_type: "submit".into(),
            target_node_id,
            target_selector,
            bubbles: true,
            cancelable: true,
            detail: EventDetail::Submit,
            timestamp_ms: Self::now_ms(),
        }
    }

    /// Map an input event.
    pub fn input(target_node_id: u64, target_selector: Option<String>, value: &str) -> DomEventMsg {
        DomEventMsg {
            event_type: "input".into(),
            target_node_id,
            target_selector,
            bubbles: true,
            cancelable: false,
            detail: EventDetail::Input {
                value: value.into(),
                input_type: "insertText".into(),
            },
            timestamp_ms: Self::now_ms(),
        }
    }

    fn now_ms() -> f64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64()
            * 1000.0
    }
}

/// Keyboard modifier state.
#[derive(Debug, Clone, Copy, Default)]
pub struct KeyModifiers {
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub meta: bool,
    pub repeat: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mouse_click() {
        let event = EventBridge::mouse_click(42, Some("#btn".into()), 100.0, 200.0, 0);
        assert_eq!(event.event_type, "click");
        assert_eq!(event.target_node_id, 42);
        assert!(event.bubbles);
    }

    #[test]
    fn test_load_event() {
        let event = EventBridge::load(1);
        assert_eq!(event.event_type, "load");
        assert!(!event.bubbles);
    }
}
