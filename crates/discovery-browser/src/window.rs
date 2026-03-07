//! Browser window state management.

/// Browser window state.
pub struct BrowserWindow {
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub maximized: bool,
    pub fullscreen: bool,
    pub title: String,
}

impl BrowserWindow {
    pub fn new() -> Self {
        Self {
            width: 1280,
            height: 720,
            x: 0,
            y: 0,
            maximized: false,
            fullscreen: false,
            title: "Discovery".into(),
        }
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        self.width = w;
        self.height = h;
    }

    pub fn set_title(&mut self, title: &str) {
        self.title = if title.is_empty() {
            "Discovery".into()
        } else {
            format!("{} — Discovery", title)
        };
    }
}

impl Default for BrowserWindow {
    fn default() -> Self {
        Self::new()
    }
}
