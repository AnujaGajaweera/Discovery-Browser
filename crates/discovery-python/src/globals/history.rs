//! `history` global — back(), forward(), pushState(), replaceState().

/// The `history` global object exposed to page scripts.
#[derive(Debug, Clone)]
pub struct HistoryGlobal {
    /// Number of entries in the session history.
    pub length: usize,
    /// Current position in the session history.
    pub state: Option<String>,
}

impl HistoryGlobal {
    pub fn new() -> Self {
        Self {
            length: 1,
            state: None,
        }
    }

    pub fn back(&self) {
        tracing::info!("history.back()");
    }

    pub fn forward(&self) {
        tracing::info!("history.forward()");
    }

    pub fn go(&self, delta: i32) {
        tracing::info!("history.go({})", delta);
    }

    pub fn push_state(&mut self, state: &str, _title: &str, url: &str) {
        tracing::info!("history.pushState({}, {})", state, url);
        self.state = Some(state.to_string());
        self.length += 1;
    }

    pub fn replace_state(&mut self, state: &str, _title: &str, url: &str) {
        tracing::info!("history.replaceState({}, {})", state, url);
        self.state = Some(state.to_string());
    }
}

impl Default for HistoryGlobal {
    fn default() -> Self {
        Self::new()
    }
}
