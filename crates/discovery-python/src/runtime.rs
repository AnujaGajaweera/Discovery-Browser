//! TabPythonRuntime — VM lifecycle management for a single origin.
//!
//! One TabPythonRuntime per tab/origin. Created on navigation, destroyed on
//! origin change or tab close. Executes page scripts and event handlers.

use discovery_error::{DiscoveryError, Origin, PythonError};
use discovery_ipc::{ConsoleLevel, ConsoleMsg, ContentToBrowser};
use std::collections::HashMap;

/// The Python runtime for a single tab/origin.
///
/// Wraps the RustPython Interpreter and provides methods for executing
/// page scripts and dispatching events.
pub struct TabPythonRuntime {
    /// The origin this runtime is bound to.
    origin: Origin,
    /// Whether the runtime has been initialized (globals injected, pyscript frozen).
    initialized: bool,
    /// Registered event handlers: (event_type, selector) → handler name.
    event_handlers: HashMap<(String, String), Vec<String>>,
    /// Console log buffer for DevTools.
    console_buffer: Vec<ConsoleMsg>,
    /// Whether the VM has been destroyed.
    destroyed: bool,
    /// Script execution watchdog timeout in milliseconds.
    watchdog_timeout_ms: u64,
}

impl TabPythonRuntime {
    /// Create a new, uninitialized runtime for the given origin.
    pub fn new(origin: Origin) -> Self {
        Self {
            origin,
            initialized: false,
            event_handlers: HashMap::new(),
            console_buffer: Vec::new(),
            destroyed: false,
            watchdog_timeout_ms: 16, // 16ms budget — one frame
        }
    }

    /// Initialize the runtime: inject globals, freeze pyscript module.
    ///
    /// This corresponds to calling `vm_builder::build_page_vm()` with
    /// the actual RustPython interpreter.
    pub fn initialize(&mut self) -> Result<(), DiscoveryError> {
        if self.destroyed {
            return Err(DiscoveryError::Python(PythonError::VmDestroyed));
        }

        tracing::info!("Initializing Python VM for origin {}", self.origin);

        // In a full build with RustPython, this would:
        // 1. Create rpy::Interpreter with Settings
        // 2. Inject globals (document, window, console, etc.)
        // 3. Register _discovery_events and _discovery_fetch native modules
        // 4. Freeze the pyscript module
        // 5. Apply import sandbox

        self.initialized = true;
        tracing::info!("Python VM initialized for origin {}", self.origin);
        Ok(())
    }

    /// Execute a Python script in this runtime.
    ///
    /// Used for `<script type="py">` inline scripts and external .py files.
    pub fn execute_script(
        &mut self,
        source: &str,
        filename: &str,
    ) -> Result<(), DiscoveryError> {
        if self.destroyed {
            return Err(DiscoveryError::Python(PythonError::VmDestroyed));
        }
        if !self.initialized {
            return Err(DiscoveryError::Python(PythonError::VmInitFailed {
                reason: "VM not initialized".into(),
            }));
        }

        tracing::debug!(
            "Executing script {} ({} bytes) in origin {}",
            filename,
            source.len(),
            self.origin
        );

        // In a full build, this would:
        // 1. Parse the source with rustpython-parser
        // 2. Compile with rustpython-compiler
        // 3. Execute the code object in the VM scope
        // 4. Collect any DOM mutations for Servo
        // 5. Handle any async operations (fetch, timers)

        // Validate: ensure no `from js import` patterns exist
        if source.contains("from js import") || source.contains("import js") {
            return Err(DiscoveryError::Python(PythonError::ImportDenied {
                module: "js".into(),
            }));
        }

        Ok(())
    }

    /// Register an event handler (backs the @when decorator).
    pub fn register_event_handler(
        &mut self,
        event_type: &str,
        selector: &str,
        handler_name: &str,
    ) -> Result<(), DiscoveryError> {
        if self.destroyed {
            return Err(DiscoveryError::Python(PythonError::VmDestroyed));
        }

        let key = (event_type.to_string(), selector.to_string());
        self.event_handlers
            .entry(key)
            .or_default()
            .push(handler_name.to_string());

        tracing::debug!(
            "Registered event handler: {}({}) → {}",
            event_type,
            selector,
            handler_name
        );
        Ok(())
    }

    /// Dispatch an event to registered handlers.
    pub fn dispatch_event(
        &mut self,
        event_type: &str,
        selector: &str,
    ) -> Result<Vec<String>, DiscoveryError> {
        if self.destroyed {
            return Err(DiscoveryError::Python(PythonError::VmDestroyed));
        }

        let key = (event_type.to_string(), selector.to_string());
        let handlers = self
            .event_handlers
            .get(&key)
            .cloned()
            .unwrap_or_default();

        tracing::debug!(
            "Dispatching {}({}) → {} handlers",
            event_type,
            selector,
            handlers.len()
        );

        Ok(handlers)
    }

    /// Log a console message from page script.
    pub fn console_log(&mut self, level: ConsoleLevel, text: &str) {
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
        self.console_buffer.push(msg);
    }

    /// Drain console messages (for sending to Browser process via IPC).
    pub fn drain_console(&mut self) -> Vec<ConsoleMsg> {
        std::mem::take(&mut self.console_buffer)
    }

    /// Destroy this runtime. After this call, all operations return VmDestroyed.
    ///
    /// Called on navigation away from this origin or tab close.
    /// The RustPython interpreter and all Python objects are dropped.
    pub fn destroy(&mut self) {
        if !self.destroyed {
            tracing::info!("Destroying Python VM for origin {}", self.origin);
            self.event_handlers.clear();
            self.console_buffer.clear();
            self.destroyed = true;
        }
    }

    /// Returns the origin this runtime is bound to.
    pub fn origin(&self) -> &Origin {
        &self.origin
    }

    /// Returns whether this runtime has been initialized.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Returns whether this runtime has been destroyed.
    pub fn is_destroyed(&self) -> bool {
        self.destroyed
    }

    /// Set the watchdog timeout for script execution.
    pub fn set_watchdog_timeout(&mut self, timeout_ms: u64) {
        self.watchdog_timeout_ms = timeout_ms;
    }
}

impl Drop for TabPythonRuntime {
    fn drop(&mut self) {
        self.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_origin() -> Origin {
        Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        }
    }

    #[test]
    fn test_lifecycle() {
        let mut runtime = TabPythonRuntime::new(test_origin());
        assert!(!runtime.is_initialized());
        assert!(!runtime.is_destroyed());

        runtime.initialize().unwrap();
        assert!(runtime.is_initialized());

        runtime.destroy();
        assert!(runtime.is_destroyed());
    }

    #[test]
    fn test_execute_after_destroy_fails() {
        let mut runtime = TabPythonRuntime::new(test_origin());
        runtime.initialize().unwrap();
        runtime.destroy();
        assert!(runtime.execute_script("print('hello')", "<test>").is_err());
    }

    #[test]
    fn test_js_import_denied() {
        let mut runtime = TabPythonRuntime::new(test_origin());
        runtime.initialize().unwrap();
        let result = runtime.execute_script("from js import document", "<test>");
        assert!(result.is_err());
        match result {
            Err(DiscoveryError::Python(PythonError::ImportDenied { module })) => {
                assert_eq!(module, "js");
            }
            _ => panic!("Expected ImportDenied error"),
        }
    }

    #[test]
    fn test_event_handler_registration() {
        let mut runtime = TabPythonRuntime::new(test_origin());
        runtime.initialize().unwrap();
        runtime
            .register_event_handler("click", "#btn", "on_click")
            .unwrap();
        let handlers = runtime.dispatch_event("click", "#btn").unwrap();
        assert_eq!(handlers, vec!["on_click"]);
    }

    #[test]
    fn test_console_log() {
        let mut runtime = TabPythonRuntime::new(test_origin());
        runtime.console_log(ConsoleLevel::Log, "Hello from Python");
        let msgs = runtime.drain_console();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].text, "Hello from Python");
    }
}
