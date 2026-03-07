//! `window` global — global proxy object.

use discovery_error::Origin;

/// The `window` global object exposed to page scripts.
#[derive(Debug, Clone)]
pub struct WindowGlobal {
    pub origin: Origin,
    pub inner_width: f64,
    pub inner_height: f64,
    pub device_pixel_ratio: f64,
}

impl WindowGlobal {
    pub fn new(origin: Origin) -> Self {
        Self {
            origin,
            inner_width: 1280.0,
            inner_height: 720.0,
            device_pixel_ratio: 1.0,
        }
    }

    pub fn alert(&self, message: &str) {
        tracing::info!("window.alert(): {}", message);
    }

    pub fn confirm(&self, message: &str) -> bool {
        tracing::info!("window.confirm(): {}", message);
        false // Headless default
    }

    pub fn set_timeout(&self, _callback_id: u64, delay_ms: u64) -> u64 {
        tracing::debug!("window.setTimeout({}ms)", delay_ms);
        0 // Timer handle — routed through IPC to Browser process
    }

    pub fn set_interval(&self, _callback_id: u64, delay_ms: u64) -> u64 {
        tracing::debug!("window.setInterval({}ms)", delay_ms);
        0
    }

    pub fn clear_timeout(&self, handle: u64) {
        tracing::debug!("window.clearTimeout({})", handle);
    }

    pub fn clear_interval(&self, handle: u64) {
        tracing::debug!("window.clearInterval({})", handle);
    }

    pub fn scroll_to(&self, x: f64, y: f64) {
        tracing::debug!("window.scrollTo({}, {})", x, y);
    }

    pub fn scroll_by(&self, dx: f64, dy: f64) {
        tracing::debug!("window.scrollBy({}, {})", dx, dy);
    }
}
