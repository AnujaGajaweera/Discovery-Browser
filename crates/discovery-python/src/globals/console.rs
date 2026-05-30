//! `console` global — developer console output.
//!
//! Maps Python console.log() etc. to the Browser process DevTools console.
//! All messages are sent via ContentToBrowser::ConsoleMessage IPC.

use serde::{Deserialize, Serialize};

/// Severity level of a console message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsoleLevel {
    Log,
    Info,
    Warn,
    Error,
    Debug,
    Trace,
}

impl std::fmt::Display for ConsoleLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConsoleLevel::Log => write!(f, "LOG"),
            ConsoleLevel::Info => write!(f, "INFO"),
            ConsoleLevel::Warn => write!(f, "WARN"),
            ConsoleLevel::Error => write!(f, "ERROR"),
            ConsoleLevel::Debug => write!(f, "DEBUG"),
            ConsoleLevel::Trace => write!(f, "TRACE"),
        }
    }
}

/// The `console` global object exposed to page scripts.
#[derive(Debug, Clone)]
pub struct ConsoleGlobal {
    /// Source tag shown in DevTools (e.g. "example.com").
    pub source_tag: String,
    /// In-memory log for testing — in production this sends IPC messages.
    messages: Vec<(ConsoleLevel, String)>,
}

impl ConsoleGlobal {
    /// Create a new console for the given source origin.
    pub fn new(source_tag: impl Into<String>) -> Self {
        Self {
            source_tag: source_tag.into(),
            messages: Vec::new(),
        }
    }

    fn emit(&mut self, level: ConsoleLevel, message: String) {
        // In production: sends ContentToBrowser::ConsoleMessage { level, message, source }
        match level {
            ConsoleLevel::Error => tracing::error!("[console] {}", message),
            ConsoleLevel::Warn => tracing::warn!("[console] {}", message),
            ConsoleLevel::Debug => tracing::debug!("[console] {}", message),
            _ => tracing::info!("[console] {}", message),
        }
        self.messages.push((level, message));
    }

    /// `console.log(...args)`
    pub fn log(&mut self, message: &str) {
        self.emit(ConsoleLevel::Log, message.to_string());
    }

    /// `console.info(...args)`
    pub fn info(&mut self, message: &str) {
        self.emit(ConsoleLevel::Info, message.to_string());
    }

    /// `console.warn(...args)`
    pub fn warn(&mut self, message: &str) {
        self.emit(ConsoleLevel::Warn, message.to_string());
    }

    /// `console.error(...args)`
    pub fn error(&mut self, message: &str) {
        self.emit(ConsoleLevel::Error, message.to_string());
    }

    /// `console.debug(...args)`
    pub fn debug(&mut self, message: &str) {
        self.emit(ConsoleLevel::Debug, message.to_string());
    }

    /// `console.trace()` — emit a Python stack trace to DevTools.
    pub fn trace(&mut self, message: &str) {
        self.emit(ConsoleLevel::Trace, message.to_string());
    }

    /// `console.clear()` — clear the console in DevTools.
    pub fn clear(&mut self) {
        self.messages.clear();
        tracing::debug!("[console] cleared");
    }

    /// `console.group(label)` / `console.groupEnd()`
    pub fn group(&self, label: &str) {
        tracing::debug!("[console:group] {}", label);
    }

    pub fn group_end(&self) {
        tracing::debug!("[console:groupEnd]");
    }

    /// Returns all buffered messages (for testing).
    pub fn messages(&self) -> &[(ConsoleLevel, String)] {
        &self.messages
    }

    /// Count messages at a given level.
    pub fn count_level(&self, level: ConsoleLevel) -> usize {
        self.messages.iter().filter(|(l, _)| *l == level).count()
    }
}

impl Default for ConsoleGlobal {
    fn default() -> Self {
        Self::new("page")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_console_basic() {
        let mut c = ConsoleGlobal::new("example.com");
        c.log("hello");
        c.warn("careful");
        c.error("bad thing");
        assert_eq!(c.messages().len(), 3);
    }

    #[test]
    fn test_console_level_filter() {
        let mut c = ConsoleGlobal::new("test");
        c.warn("w1");
        c.warn("w2");
        c.error("e1");
        assert_eq!(c.count_level(ConsoleLevel::Warn), 2);
        assert_eq!(c.count_level(ConsoleLevel::Error), 1);
    }

    #[test]
    fn test_console_clear() {
        let mut c = ConsoleGlobal::new("test");
        c.log("a");
        c.log("b");
        c.clear();
        assert!(c.messages().is_empty());
    }
}
