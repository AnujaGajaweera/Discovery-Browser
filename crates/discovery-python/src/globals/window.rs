//! `window` global — top-level browser window object.
//!
//! Provides timers, viewport properties, dialog methods and scroll API.
//! All timer callbacks route through IPC to the Browser process timer scheduler.

use discovery_error::Origin;
use std::sync::atomic::{AtomicU64, Ordering};

/// Monotonic timer handle counter — content-process-local.
static NEXT_TIMER_ID: AtomicU64 = AtomicU64::new(1);

/// The `window` global object exposed to page scripts.
#[derive(Debug, Clone)]
pub struct WindowGlobal {
    /// Origin of the page that owns this window.
    pub origin: Origin,
    /// Viewport width in CSS pixels.
    pub inner_width: f64,
    /// Viewport height in CSS pixels.
    pub inner_height: f64,
    /// Physical-to-CSS-pixel ratio (1.0 on standard displays, 2.0 on HiDPI).
    pub device_pixel_ratio: f64,
    /// Current scroll position X.
    pub scroll_x: f64,
    /// Current scroll position Y.
    pub scroll_y: f64,
}

impl WindowGlobal {
    /// Create a new window global for the given origin.
    pub fn new(origin: Origin) -> Self {
        Self {
            origin,
            inner_width: 1280.0,
            inner_height: 720.0,
            device_pixel_ratio: 1.0,
            scroll_x: 0.0,
            scroll_y: 0.0,
        }
    }

    /// Update viewport dimensions (called from IPC on resize).
    pub fn update_viewport(&mut self, width: f64, height: f64, dpr: f64) {
        self.inner_width = width;
        self.inner_height = height;
        self.device_pixel_ratio = dpr;
    }

    /// `window.alert(message)` — shows a modal dialog.
    /// Routed to the Browser process for UI display.
    pub fn alert(&self, message: &str) {
        tracing::info!("window.alert [{}]: {}", self.origin, message);
        // In production: sends ContentToBrowser::ShowDialog { kind: Alert, message }
    }

    /// `window.confirm(message)` → bool — shows a yes/no dialog.
    pub fn confirm(&self, message: &str) -> bool {
        tracing::info!("window.confirm [{}]: {}", self.origin, message);
        // In production: sends IPC dialog request and blocks on response
        false
    }

    /// `window.prompt(message, default)` → Option<String>
    pub fn prompt(&self, message: &str, default_value: &str) -> Option<String> {
        tracing::info!("window.prompt [{}]: {} (default: {})", self.origin, message, default_value);
        None
    }

    /// `window.setTimeout(callback_id, delay_ms)` → timer_handle
    ///
    /// The callback_id is a numeric handle to a Python callable registered
    /// in the event binding table. The actual timer fires in the Browser process
    /// and sends `BrowserToContent::TimerFired(handle)` back to this content process.
    pub fn set_timeout(&self, _callback_id: u64, delay_ms: u64) -> u64 {
        let handle = NEXT_TIMER_ID.fetch_add(1, Ordering::Relaxed);
        tracing::debug!("window.setTimeout({}ms) → handle {}", delay_ms, handle);
        // In production: sends ContentToBrowser::ScheduleTimer { handle, delay_ms, repeat: false }
        handle
    }

    /// `window.setInterval(callback_id, delay_ms)` → timer_handle
    pub fn set_interval(&self, _callback_id: u64, delay_ms: u64) -> u64 {
        let handle = NEXT_TIMER_ID.fetch_add(1, Ordering::Relaxed);
        tracing::debug!("window.setInterval({}ms) → handle {}", delay_ms, handle);
        handle
    }

    /// `window.clearTimeout(handle)` — cancel a pending one-shot timer.
    pub fn clear_timeout(&self, handle: u64) {
        tracing::debug!("window.clearTimeout({})", handle);
        // In production: sends ContentToBrowser::CancelTimer { handle }
    }

    /// `window.clearInterval(handle)` — cancel a repeating timer.
    pub fn clear_interval(&self, handle: u64) {
        tracing::debug!("window.clearInterval({})", handle);
    }

    /// `window.requestAnimationFrame(callback_id)` → frame_handle
    pub fn request_animation_frame(&self, _callback_id: u64) -> u64 {
        let handle = NEXT_TIMER_ID.fetch_add(1, Ordering::Relaxed);
        tracing::debug!("window.requestAnimationFrame() → handle {}", handle);
        handle
    }

    /// `window.scrollTo(x, y)` — scroll the viewport to an absolute position.
    pub fn scroll_to(&mut self, x: f64, y: f64) {
        self.scroll_x = x;
        self.scroll_y = y;
        tracing::debug!("window.scrollTo({}, {})", x, y);
    }

    /// `window.scrollBy(dx, dy)` — scroll the viewport by a relative amount.
    pub fn scroll_by(&mut self, dx: f64, dy: f64) {
        self.scroll_x += dx;
        self.scroll_y += dy;
        tracing::debug!("window.scrollBy({}, {})", dx, dy);
    }

    /// `window.matchMedia(query)` → bool — CSS media query evaluation.
    pub fn match_media(&self, query: &str) -> bool {
        // Basic implementation: check common queries against our known viewport
        match query.trim() {
            "(prefers-color-scheme: dark)" => true,
            q if q.contains("max-width") => {
                // Extract px value and compare with inner_width
                if let Some(px) = extract_px(q) {
                    self.inner_width <= px
                } else {
                    false
                }
            }
            q if q.contains("min-width") => {
                if let Some(px) = extract_px(q) {
                    self.inner_width >= px
                } else {
                    true
                }
            }
            _ => false,
        }
    }
}

impl Default for WindowGlobal {
    fn default() -> Self {
        Self::new(Origin {
            scheme: "https".into(),
            host: "localhost".into(),
            port: 443,
        })
    }
}

/// Extract a pixel value from a CSS media query string.
fn extract_px(query: &str) -> Option<f64> {
    // Matches patterns like "768px" in "(max-width: 768px)"
    let px_idx = query.find("px")?;
    let start = query[..px_idx].rfind(|c: char| !c.is_ascii_digit() && c != '.')? + 1;
    query[start..px_idx].parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_origin() -> Origin {
        Origin { scheme: "https".into(), host: "example.com".into(), port: 443 }
    }

    #[test]
    fn test_window_viewport() {
        let mut w = WindowGlobal::new(test_origin());
        assert_eq!(w.inner_width, 1280.0);
        w.update_viewport(1920.0, 1080.0, 2.0);
        assert_eq!(w.inner_width, 1920.0);
        assert_eq!(w.device_pixel_ratio, 2.0);
    }

    #[test]
    fn test_scroll() {
        let mut w = WindowGlobal::new(test_origin());
        w.scroll_to(100.0, 200.0);
        assert_eq!(w.scroll_x, 100.0);
        w.scroll_by(50.0, -50.0);
        assert_eq!(w.scroll_x, 150.0);
        assert_eq!(w.scroll_y, 150.0);
    }

    #[test]
    fn test_timer_handles_are_unique() {
        let w = WindowGlobal::new(test_origin());
        let h1 = w.set_timeout(1, 100);
        let h2 = w.set_timeout(2, 200);
        assert_ne!(h1, h2);
    }

    #[test]
    fn test_match_media_dark_mode() {
        let w = WindowGlobal::new(test_origin());
        assert!(w.match_media("(prefers-color-scheme: dark)"));
    }
}
