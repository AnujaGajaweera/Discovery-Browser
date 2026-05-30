//! # discovery-content
//!
//! Content process implementation — one per origin, fully sandboxed.
//!
//! Each content process:
//! 1. Applies seccomp-bpf + Landlock sandbox immediately after spawn
//! 2. Runs the Servo rendering pipeline for its origin
//! 3. Hosts a RustPython VM for that origin's PyScript
//! 4. Communicates with the Browser process exclusively via typed IPC
//! 5. Has no network sockets, no filesystem access, no ability to spawn processes
//! 6. Crash in this process shows an error page — other tabs are unaffected

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod crash_reporter;
pub mod page_controller;
pub mod scheduler;
pub mod script_loader;
