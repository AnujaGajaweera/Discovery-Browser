//! # discovery-security
//!
//! Sandbox enforcement, origin policy, and permission management for Discovery Browser.
//!
//! This crate provides five layers of security:
//! 1. Process isolation (via OS process per origin)
//! 2. Syscall filtering (seccomp-bpf on Linux)
//! 3. Filesystem restriction (Landlock on Linux 5.13+)
//! 4. Python import sandbox (RustPython importlib hook)
//! 5. Origin isolation (same-origin policy enforcement)

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod landlock;
pub mod origin_policy;
pub mod permissions;
pub mod seccomp;
