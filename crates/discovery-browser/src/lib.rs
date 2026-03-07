//! # discovery-browser
//!
//! Browser process — trusted, privileged, survives any content process crash.
//!
//! Responsibilities:
//! - Owns all network I/O (content processes have zero socket access)
//! - Owns all persistent storage (SQLite, TOML)
//! - Manages the native UI shell (wgpu/winit)
//! - Spawns and monitors content processes
//! - Routes IPC between content processes and network/storage layers
//! - Handles `discovery://` internal pages

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod app;
pub mod downloads;
pub mod internal_pages;
pub mod navigation;
pub mod session;
pub mod tab_manager;
pub mod window;
