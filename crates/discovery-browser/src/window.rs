//! Browser window state — position, size, fullscreen, HiDPI, multi-monitor.

use serde::{Deserialize, Serialize};

/// Physical position of the browser window on screen.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowPosition {
    pub x: i32,
    pub y: i32,
}

/// Persisted browser window geometry for session restore.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub width: u32,
    pub height: u32,
    pub position: WindowPosition,
    pub maximized: bool,
}

impl Default for WindowGeometry {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 720,
            position: WindowPosition { x: 100, y: 100 },
            maximized: false,
        }
    }
}

/// Browser window state — tracks the platform window's current configuration.
///
/// Persisted across restarts and communicated to the content process via IPC
/// so PyScript globals (`window.innerWidth` etc.) stay accurate.
pub struct BrowserWindow {
    /// Current window width in logical pixels.
    pub width: u32,
    /// Current window height in logical pixels.
    pub height: u32,
    /// Screen position.
    pub position: WindowPosition,
    /// Physical-to-logical pixel ratio (1.0 on standard, 2.0 on HiDPI).
    pub device_pixel_ratio: f64,
    /// Whether the window is maximized.
    pub maximized: bool,
    /// Whether the window is in fullscreen mode.
    pub fullscreen: bool,
    /// The platform window title.
    pub title: String,
    /// Whether the window has keyboard focus.
    pub focused: bool,
    /// Content area width (window width minus chrome UI).
    pub content_width: u32,
    /// Content area height (window height minus toolbar/tab bar).
    pub content_height: u32,
}

/// Height reserved by the browser chrome (toolbar + tab bar in pixels).
const CHROME_HEIGHT_PX: u32 = 88;

impl BrowserWindow {
    /// Create a new window state with default geometry.
    pub fn new() -> Self {
        Self {
            width: 1280,
            height: 720,
            position: WindowPosition { x: 100, y: 100 },
            device_pixel_ratio: 1.0,
            maximized: false,
            fullscreen: false,
            title: "Discovery".into(),
            focused: true,
            content_width: 1280,
            content_height: 720 - CHROME_HEIGHT_PX,
        }
    }

    /// Restore from persisted geometry.
    pub fn from_geometry(geo: &WindowGeometry, dpr: f64) -> Self {
        let mut w = Self::new();
        w.width = geo.width;
        w.height = geo.height;
        w.position = geo.position;
        w.maximized = geo.maximized;
        w.device_pixel_ratio = dpr;
        w.recalculate_content_area();
        w
    }

    /// Serialize to persisted geometry.
    pub fn geometry(&self) -> WindowGeometry {
        WindowGeometry {
            width: self.width,
            height: self.height,
            position: self.position,
            maximized: self.maximized,
        }
    }

    /// Handle a window resize event from winit.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        self.recalculate_content_area();
        tracing::debug!("Window resized: {}x{}", width, height);
    }

    /// Handle a DPI change event.
    pub fn set_dpr(&mut self, dpr: f64) {
        self.device_pixel_ratio = dpr;
        tracing::debug!("Window DPR changed: {}", dpr);
    }

    /// Set window focus state.
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// Enter or leave fullscreen mode.
    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
        self.recalculate_content_area();
    }

    /// Set the platform window title.
    ///
    /// Page title is prepended: "Page Title — Discovery"
    pub fn set_title(&mut self, page_title: &str) {
        self.title = if page_title.is_empty() {
            "Discovery".into()
        } else {
            format!("{} — Discovery", page_title)
        };
    }

    /// Physical (device) width in pixels.
    pub fn physical_width(&self) -> u32 {
        (self.width as f64 * self.device_pixel_ratio) as u32
    }

    /// Physical (device) height in pixels.
    pub fn physical_height(&self) -> u32 {
        (self.height as f64 * self.device_pixel_ratio) as u32
    }

    fn recalculate_content_area(&mut self) {
        self.content_width = self.width;
        let chrome = if self.fullscreen { 0 } else { CHROME_HEIGHT_PX };
        self.content_height = self.height.saturating_sub(chrome);
    }
}

impl Default for BrowserWindow {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resize() {
        let mut w = BrowserWindow::new();
        w.resize(1920, 1080);
        assert_eq!(w.width, 1920);
        assert_eq!(w.content_height, 1080 - CHROME_HEIGHT_PX);
    }

    #[test]
    fn test_fullscreen_removes_chrome() {
        let mut w = BrowserWindow::new();
        w.set_fullscreen(true);
        assert_eq!(w.content_height, w.height);
    }

    #[test]
    fn test_title_formatting() {
        let mut w = BrowserWindow::new();
        w.set_title("Rust Programming Language");
        assert!(w.title.contains("Rust Programming Language"));
        assert!(w.title.contains("Discovery"));
        w.set_title("");
        assert_eq!(w.title, "Discovery");
    }

    #[test]
    fn test_hidpi_physical_size() {
        let mut w = BrowserWindow::new();
        w.set_dpr(2.0);
        assert_eq!(w.physical_width(), w.width * 2);
    }

    #[test]
    fn test_geometry_roundtrip() {
        let w = BrowserWindow::new();
        let geo = w.geometry();
        let w2 = BrowserWindow::from_geometry(&geo, 1.0);
        assert_eq!(w2.width, w.width);
        assert_eq!(w2.height, w.height);
    }
}
