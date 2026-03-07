//! # discovery-python
//!
//! RustPython VM embedding and PyScript implementation for Discovery Browser.
//!
//! This crate is the heart of Discovery. It:
//! 1. Builds a RustPython Interpreter per origin with PyScript globals injected
//! 2. Freezes the `pyscript` module into the VM
//! 3. Provides Rust `#[pyclass]` globals: document, window, console, location, history, navigator
//! 4. Enforces the Python import sandbox (deny by default, allowlist only)
//! 5. Manages VM lifecycle: create on navigation, destroy on origin change
//!
//! There is NO JavaScript. There is NO `js` module. There is NO Pyodide.
//! The globals are Rust objects speaking the PyScript interface. Always have been.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod dom_bindings;
pub mod event_bindings;
pub mod fetch_binding;
pub mod globals;
pub mod response_binding;
pub mod runtime;
pub mod sandbox;
pub mod vm_builder;
