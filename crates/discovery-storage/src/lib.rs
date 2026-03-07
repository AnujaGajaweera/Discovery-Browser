//! # discovery-storage
//!
//! Persistent storage for the Discovery Browser. Owned by the Browser process.
//! Content processes have no direct filesystem access — all storage operations
//! are routed through IPC.
//!
//! Provides: SQLite-backed history with FTS5, hierarchical bookmarks,
//! TOML preferences, and per-origin localStorage.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod bookmarks;
pub mod history;
pub mod local_storage;
pub mod preferences;
