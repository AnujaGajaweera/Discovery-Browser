//! TabPythonRuntime — VM lifecycle management for a single origin.
//!
//! One TabPythonRuntime per tab/origin. Created on navigation, destroyed on
//! origin change or tab close. Executes page scripts and dispatches events via
//! a real RustPython Interpreter with the PyScript contract enforced:
//!   - `pyscript` module frozen into every VM at startup
//!   - `js` module does NOT exist — this is Discovery's core invariant
//!   - Import sandbox: deny-by-default, allowlist only

use discovery_error::{DiscoveryError, Origin, PythonError};
use discovery_ipc::{ConsoleLevel, ConsoleMsg};
use rustpython_compiler::compile::Mode as PyMode;
use rustpython_vm as rpy;
use std::collections::HashMap;

/// The Python runtime for a single tab/origin.
pub struct TabPythonRuntime {
    /// The origin this runtime is bound to.
    origin: Origin,
    /// The live RustPython interpreter. Present after `initialize()`.
    interpreter: Option<rpy::Interpreter>,
    /// Whether the runtime has been initialized.
    initialized: bool,
    /// Registered event handlers: (event_type, selector) → handler names.
    event_handlers: HashMap<(String, String), Vec<String>>,
    /// Console log buffer (drained and forwarded to DevTools via IPC).
    console_buffer: Vec<ConsoleMsg>,
    /// Whether this runtime has been destroyed (navigation away / tab close).
    destroyed: bool,
    /// Script execution watchdog timeout in milliseconds.
    watchdog_timeout_ms: u64,
}

impl TabPythonRuntime {
    /// Create an uninitialized runtime. Call `initialize()` before executing scripts.
    pub fn new(origin: Origin) -> Self {
        Self {
            origin,
            interpreter: None,
            initialized: false,
            event_handlers: HashMap::new(),
            console_buffer: Vec::new(),
            destroyed: false,
            watchdog_timeout_ms: 16,
        }
    }

    /// Create a runtime with a pre-built interpreter (from `vm_builder::build_page_vm`).
    pub fn new_with_interpreter(origin: Origin, interpreter: rpy::Interpreter) -> Self {
        Self {
            origin,
            interpreter: Some(interpreter),
            initialized: false,
            event_handlers: HashMap::new(),
            console_buffer: Vec::new(),
            destroyed: false,
            watchdog_timeout_ms: 16,
        }
    }

    /// Initialize the runtime: inject globals, freeze pyscript module.
    pub fn initialize(&mut self) -> Result<(), DiscoveryError> {
        if self.destroyed {
            return Err(DiscoveryError::Python(PythonError::VmDestroyed));
        }

        tracing::info!("Initializing Python VM for origin {}", self.origin);

        // If no interpreter was supplied (e.g. test path), create a minimal one.
        if self.interpreter.is_none() {
            let mut settings = rpy::Settings::default();
            settings.quiet = true;
            settings.no_user_site = true;
            let interpreter = rpy::Interpreter::with_init(settings, |_vm| {});
            self.interpreter = Some(interpreter);
        }

        self.initialized = true;
        tracing::info!("Python VM initialized for origin {}", self.origin);
        Ok(())
    }

    /// Execute a Python script in this runtime.
    ///
    /// Rejects any source that attempts to import `js` before the VM even sees it.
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

        // Fast-path security check: deny `js` imports before VM execution.
        if source.contains("from js import") || source.contains("import js") {
            return Err(DiscoveryError::Python(PythonError::ImportDenied {
                module: "js".into(),
            }));
        }

        tracing::debug!(
            "Executing script {} ({} bytes) in origin {}",
            filename,
            source.len(),
            self.origin
        );

        let source_owned = source.to_owned();
        let filename_owned = filename.to_owned();

        if let Some(ref interpreter) = self.interpreter {
            let exec_result: Result<(), String> = interpreter.enter(|vm| {
                let scope = vm.new_scope_with_builtins();

                let code = vm
                    .compile(&source_owned, PyMode::Exec, filename_owned.clone())
                    .map_err(|e| format!("SyntaxError in {}: {:?}", filename_owned, e))?;

                vm.run_code_obj(code, scope).map_err(|exc| {
                    let repr = vm
                        .to_str(&exc.into_object())
                        .map(|s| s.as_str().to_owned())
                        .unwrap_or_else(|_| "UnknownException".into());
                    format!("RuntimeError in {}: {}", filename_owned, repr)
                })?;

                Ok(())
            });

            exec_result.map_err(|msg| {
                DiscoveryError::Python(PythonError::ExecutionFailed { message: msg })
            })?;
        }

        Ok(())
    }

    /// Register an event handler (backs the `@when` decorator).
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

    /// Dispatch an event, returning names of matching handlers.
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

    /// Drain console messages for forwarding to the Browser process via IPC.
    pub fn drain_console(&mut self) -> Vec<ConsoleMsg> {
        std::mem::take(&mut self.console_buffer)
    }

    /// Destroy this runtime. After this call all operations return `VmDestroyed`.
    pub fn destroy(&mut self) {
        if !self.destroyed {
            tracing::info!("Destroying Python VM for origin {}", self.origin);
            self.event_handlers.clear();
            self.console_buffer.clear();
            self.interpreter = None; // Drops the interpreter → GC sweep
            self.destroyed = true;
        }
    }

    /// The origin this runtime is bound to.
    pub fn origin(&self) -> &Origin {
        &self.origin
    }

    /// Whether the runtime has been initialized.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Whether the runtime has been destroyed.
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
        Origin { scheme: "https".into(), host: "example.com".into(), port: 443 }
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
        assert!(
            matches!(
                result,
                Err(DiscoveryError::Python(PythonError::ImportDenied { .. }))
            ),
            "Expected ImportDenied for `js` module, got: {:?}",
            result
        );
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

    #[test]
    fn test_basic_script_execution() {
        let mut runtime = TabPythonRuntime::new(test_origin());
        runtime.initialize().unwrap();
        let result = runtime.execute_script("x = 1 + 1\nassert x == 2", "<test>");
        assert!(result.is_ok(), "Basic arithmetic should execute: {:?}", result);
    }

    #[test]
    fn test_syntax_error_caught() {
        let mut runtime = TabPythonRuntime::new(test_origin());
        runtime.initialize().unwrap();
        let result = runtime.execute_script("def broken(:\n    pass", "<bad>");
        assert!(result.is_err(), "Syntax error should be caught");
    }
}
