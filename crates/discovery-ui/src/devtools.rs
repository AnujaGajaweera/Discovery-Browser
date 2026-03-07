//! DevTools panel — Python console, DOM inspector, network log.
//!
//! Discovery's DevTools speak Python, not JavaScript.
//! The console runs Python code via the page's TabPythonRuntime.

use discovery_ipc::ConsoleMsg;

/// DevTools panel state.
pub struct DevToolsPanel {
    /// Whether the panel is visible.
    pub visible: bool,
    /// Active tab in the panel.
    pub active_tab: DevToolsTab,
    /// Console log history.
    pub console_history: Vec<ConsoleMsg>,
    /// Python command history (for up-arrow recall).
    pub command_history: Vec<String>,
    /// Network request log.
    pub network_log: Vec<NetworkLogEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DevToolsTab {
    Console,
    Elements,
    Network,
    Sources,
    Performance,
}

/// A network request log entry.
#[derive(Debug, Clone)]
pub struct NetworkLogEntry {
    pub id: u64,
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub content_type: Option<String>,
    pub size_bytes: Option<u64>,
    pub duration_ms: Option<u64>,
    pub timestamp: u64,
}

impl DevToolsPanel {
    pub fn new() -> Self {
        Self {
            visible: false,
            active_tab: DevToolsTab::Console,
            console_history: Vec::new(),
            command_history: Vec::new(),
            network_log: Vec::new(),
        }
    }

    /// Toggle DevTools visibility.
    pub fn toggle(&mut self) {
        self.visible = !self.visible;
    }

    /// Add console messages from IPC.
    pub fn add_console_messages(&mut self, messages: Vec<ConsoleMsg>) {
        self.console_history.extend(messages);
    }

    /// Add a network log entry.
    pub fn add_network_entry(&mut self, entry: NetworkLogEntry) {
        self.network_log.push(entry);
    }

    /// Execute a Python command in the DevTools console.
    ///
    /// The command is sent to the page's TabPythonRuntime for execution.
    pub fn execute_console_command(&mut self, command: &str) -> String {
        self.command_history.push(command.to_string());
        tracing::debug!("[DevTools Console] >>> {}", command);
        // In production: sends the command via IPC to the content process
        // for execution in the page's TabPythonRuntime
        format!(">>> {}\n[Execution requires running content process]", command)
    }

    /// Clear the console.
    pub fn clear_console(&mut self) {
        self.console_history.clear();
    }

    /// Clear the network log.
    pub fn clear_network(&mut self) {
        self.network_log.clear();
    }
}

impl Default for DevToolsPanel {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_toggle() {
        let mut panel = DevToolsPanel::new();
        assert!(!panel.visible);
        panel.toggle();
        assert!(panel.visible);
        panel.toggle();
        assert!(!panel.visible);
    }
}
