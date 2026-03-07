//! # discovery-servo
//!
//! Servo rendering engine embedding with SpiderMonkey permanently excised.
//!
//! This crate provides:
//! - `embedding.rs`: Implements Servo's EmbedderMethods trait
//! - `script_intercept.rs`: Routes type="py" to RustPython, blocks all JS
//! - `dom_bridge.rs`: Bridges Servo DOM ↔ RustPython PyClass objects
//! - `pipeline.rs`: Per-page WebRender surface management
//! - `event_bridge.rs`: Maps Servo input events to Python event dispatch
//!
//! SpiderMonkey is disabled at the Servo build graph level via
//! SERVO_DISABLE_SPIDERMONKEY=1. No JSRuntime is ever created.
//! All script hooks in Servo's pipeline are intercepted and routed to RustPython.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod dom_bridge;
pub mod embedding;
pub mod event_bridge;
pub mod pipeline;
pub mod script_intercept;
