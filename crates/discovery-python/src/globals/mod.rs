//! Python globals — Rust objects injected as builtins.
//!
//! Each sub-module defines one global object (document, window, console, etc.)
//! as a Rust struct that implements the PyScript interface.
//!
//! In a full RustPython build, these would be #[pyclass] structs.
//! Here they define the interface contract.

pub mod console;
pub mod document;
pub mod history;
pub mod location;
pub mod navigator;
pub mod window;
