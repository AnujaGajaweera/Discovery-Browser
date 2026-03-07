//! # discovery-ui
//!
//! Native UI shell rendered with wgpu + winit (in production).
//! Provides GPU-accelerated tab bar, URL bar, toolbar, panels, and overlays.
//!
//! The UI is entirely Rust — no web technologies are used for browser chrome.
//! All UI rendering uses immediate-mode GPU commands via wgpu.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod devtools;
pub mod tab_bar;
pub mod toolbar;
pub mod url_bar;
