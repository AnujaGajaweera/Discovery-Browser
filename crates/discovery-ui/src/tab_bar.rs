//! Tab bar — renders horizontal tab strip with close buttons and indicators.

use serde::{Deserialize, Serialize};

/// Visual state of a single tab in the tab bar.
#[derive(Debug, Clone)]
pub struct TabBarItem {
    pub id: u64,
    pub title: String,
    pub favicon: Option<Vec<u8>>,
    pub active: bool,
    pub loading: bool,
    pub pinned: bool,
    pub crashed: bool,
    pub audio_playing: bool,
}

/// Tab bar widget state.
pub struct TabBar {
    pub tabs: Vec<TabBarItem>,
    pub scroll_offset: f32,
    pub dragging_tab: Option<u64>,
}

impl TabBar {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            scroll_offset: 0.0,
            dragging_tab: None,
        }
    }

    /// Update the tab bar with current tab states.
    pub fn update(&mut self, tabs: Vec<TabBarItem>) {
        self.tabs = tabs;
    }

    /// Get the tab at a screen position (for click handling).
    pub fn tab_at_position(&self, x: f32, _y: f32) -> Option<u64> {
        let tab_width = 200.0_f32;
        let min_tab_width = 50.0_f32;

        let actual_width = if self.tabs.is_empty() {
            tab_width
        } else {
            tab_width.min(1200.0 / self.tabs.len() as f32).max(min_tab_width)
        };

        let adjusted_x = x + self.scroll_offset;
        let index = (adjusted_x / actual_width) as usize;

        self.tabs.get(index).map(|t| t.id)
    }

    /// Check if a click is on the close button of a tab.
    pub fn is_close_button_click(&self, x: f32, y: f32) -> Option<u64> {
        let tab_width = 200.0_f32;
        let close_button_size = 16.0_f32;

        if let Some(tab_id) = self.tab_at_position(x, y) {
            let tab_index = self.tabs.iter().position(|t| t.id == tab_id);
            if let Some(idx) = tab_index {
                let tab_right_edge = (idx as f32 + 1.0) * tab_width - self.scroll_offset;
                let close_x = tab_right_edge - close_button_size - 8.0;
                if x >= close_x && x <= tab_right_edge - 8.0 {
                    return Some(tab_id);
                }
            }
        }
        None
    }
}

impl Default for TabBar {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tab_bar_empty() {
        let bar = TabBar::new();
        assert!(bar.tabs.is_empty());
    }

    #[test]
    fn test_tab_bar_update() {
        let mut bar = TabBar::new();
        let items = vec![
            TabBarItem {
                id: 1, title: "Tab 1".into(), favicon: None,
                active: true, loading: false, pinned: false,
                crashed: false, audio_playing: false,
            },
        ];
        bar.update(items);
        assert_eq!(bar.tabs.len(), 1);
    }
}
