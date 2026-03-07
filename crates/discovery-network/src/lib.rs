//! # discovery-network
//!
//! Network layer for the Discovery Browser. Owned by the Browser process.
//! Content processes have zero socket access — all network requests are
//! routed through IPC to this module.
//!
//! Provides: HTTP/1.1 + HTTP/2, TLS via rustls, RFC 7234 caching,
//! RFC 6265bis cookies, CSP enforcement, and CORS checking.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod cache;
pub mod cookie_jar;
pub mod csp;
pub mod fetcher;
pub mod tls;
