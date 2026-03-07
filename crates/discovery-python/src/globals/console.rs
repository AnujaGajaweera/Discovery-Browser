//! `console` global — log/warn/error/debug → DevTools IPC.

use discovery_ipc::{ConsoleLevel, ConsoleMsg};

/// The `console` global object exposed to page scripts.
#[derive(Debug, Clone)]
pub struct ConsoleGlobal {
    buffer: Vec<ConsoleMsg>,
}

impl ConsoleGlobal {
    pub fn new() -> Self {
        Self { buffer: Vec::new() }
    }

    pub fn log(&mut self, text: &str) {
        self.emit(ConsoleLevel::Log, text);
    }

    pub fn info(&mut self, text: &str) {
        self.emit(ConsoleLevel::Info, text);
    }

    pub fn warn(&mut self, text: &str) {
        self.emit(ConsoleLevel::Warn, text);
    }

    pub fn error(&mut self, text: &str) {
        self.emit(ConsoleLevel::Error, text);
    }

    pub fn debug(&mut self, text: &str) {
        self.emit(ConsoleLevel::Debug, text);
    }

    fn emit(&mut self, level: ConsoleLevel, text: &str) {
        let msg = ConsoleMsg {
            level,
            text: text.to_string(),
            url: None,
            line: None,
            column: None,
            timestamp_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
        };
        tracing::debug!("[console.{}] {}", level, text);
        self.buffer.push(msg);
    }

    /// Drain all buffered console messages for IPC transmission.
    pub fn drain(&mut self) -> Vec<ConsoleMsg> {
        std::mem::take(&mut self.buffer)
    }
}

impl Default for ConsoleGlobal {
    fn default() -> Self {
        Self::new()
    }
}
