//! Python globals module — all global objects injected into page VM.
//!
//! These are the objects available at the top level of every PyScript:
//! `document`, `window`, `console`, `location`, `history`, `navigator`
//!
//! In a full RustPython build with `--features python-vm`, each of these
//! is a `#[pyclass]` registered with the interpreter. In the stub build
//! they are plain Rust structs exercised by unit tests.

pub mod console;
pub mod document;
pub mod history;
pub mod location;
pub mod navigator;
pub mod window;

pub use console::ConsoleGlobal;
pub use document::DocumentGlobal;
pub use history::HistoryGlobal;
pub use location::LocationGlobal;
pub use navigator::NavigatorGlobal;
pub use window::WindowGlobal;
