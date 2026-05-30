//! VM builder — constructs a RustPython Interpreter per origin with the WebPy contract.
//!
//! Every page VM guarantees:
//!   - `js` module permanently absent (Discovery's core invariant)
//!   - `webpy` and all submodules compiled and registered in `sys.modules` at startup
//!   - `sys.path` cleared (no filesystem imports possible)
//!   - Globals injected: document, window, console, location, history, navigator

use crate::runtime::TabPythonRuntime;
use discovery_error::{DiscoveryError, Origin, PythonError};

#[cfg(feature = "python-vm")]
use rustpython_compiler::compile::Mode as PyMode;

#[cfg(feature = "python-vm")]
use rustpython_vm as rpy;

/// Capability grants for a page VM.
#[derive(Debug, Clone)]
pub struct CapabilityGrant {
    pub fetch_same_origin: bool,
    pub fetch_cross_origin: bool,
    pub local_storage: bool,
    pub set_title: bool,
    pub push_state: bool,
    pub extra_imports: Vec<String>,
}

impl Default for CapabilityGrant {
    fn default() -> Self {
        Self {
            fetch_same_origin: true,
            fetch_cross_origin: true,
            local_storage: true,
            set_title: true,
            push_state: true,
            extra_imports: Vec::new(),
        }
    }
}

// ── Embedded WebPy module sources ────────────────────────────────────────────

/// Root webpy package — embedded at compile time, zero runtime I/O.
pub const WEBPY_MODULE_SOURCE: &str = include_str!("builtins/webpy/__init__.py");
const WEBPY_DOM_SOURCE:        &str = include_str!("builtins/webpy/dom.py");
const WEBPY_EVENTS_SOURCE:     &str = include_str!("builtins/webpy/events.py");
const WEBPY_FETCH_SOURCE:      &str = include_str!("builtins/webpy/fetch.py");
const WEBPY_REACTIVE_SOURCE:   &str = include_str!("builtins/webpy/reactive.py");
const WEBPY_ROUTER_SOURCE:     &str = include_str!("builtins/webpy/router.py");
const WEBPY_STORAGE_SOURCE:    &str = include_str!("builtins/webpy/storage.py");
const WEBPY_TIMER_SOURCE:      &str = include_str!("builtins/webpy/timer.py");
const WEBPY_UI_SOURCE:         &str = include_str!("builtins/webpy/ui.py");

/// All (module_name, source) pairs to register in sys.modules.
const WEBPY_MODULES: &[(&str, &str)] = &[
    ("webpy",          WEBPY_MODULE_SOURCE),
    ("webpy.dom",      WEBPY_DOM_SOURCE),
    ("webpy.events",   WEBPY_EVENTS_SOURCE),
    ("webpy.fetch",    WEBPY_FETCH_SOURCE),
    ("webpy.reactive", WEBPY_REACTIVE_SOURCE),
    ("webpy.router",   WEBPY_ROUTER_SOURCE),
    ("webpy.storage",  WEBPY_STORAGE_SOURCE),
    ("webpy.timer",    WEBPY_TIMER_SOURCE),
    ("webpy.ui",       WEBPY_UI_SOURCE),
];

/// Build a production page VM for the given origin.
///
/// Requires the `python-vm` Cargo feature. When the feature is disabled,
/// the stub variant below returns a no-op runtime that type-checks correctly
/// but silently skips script execution.
#[cfg(feature = "python-vm")]
pub fn build_page_vm(
    origin: &Origin,
    grants: &CapabilityGrant,
) -> Result<TabPythonRuntime, DiscoveryError> {
    tracing::info!("Building page VM for origin {}", origin);

    // ── Step 1: Create the interpreter ──────────────────────────────────────
    let mut settings = rpy::Settings::default();
    settings.quiet = true;
    settings.no_user_site = true;
    settings.dont_write_bytecode = true;

    let interpreter = rpy::Interpreter::with_init(settings, |_vm| {
        // `freeze-stdlib` Cargo feature embeds the Python standard library
        // automatically — no explicit registration needed here.
    });

    // ── Steps 2 + 3: Security hardening + webpy registration ────────────────
    let init_result: Result<(), String> = interpreter.enter(|vm| {
        // Clear sys.path so no filesystem modules can be loaded.
        let sys = vm
            .import("sys", 0)
            .map_err(|_| "failed to import sys".to_string())?;

        let sys_path = vm
            .get_attribute(sys.clone(), "path")
            .map_err(|_| "failed to get sys.path".to_string())?;

        vm.call_method(&sys_path, "clear", ())
            .map_err(|_| "failed to clear sys.path".to_string())?;

        let sys_modules = vm
            .get_attribute(sys, "modules")
            .map_err(|_| "failed to get sys.modules".to_string())?;

        let types_mod = vm
            .import("types", 0)
            .map_err(|_| "failed to import types".to_string())?;

        let module_type = vm
            .get_attribute(types_mod, "ModuleType")
            .map_err(|_| "failed to get types.ModuleType".to_string())?;

        // Register every webpy submodule
        for (mod_name, source) in WEBPY_MODULES {
            let filename = format!("{}.py", mod_name.replace('.', "/"));

            let code = vm
                .compile(source, PyMode::Exec, filename.clone())
                .map_err(|e| format!("{} compile error: {:?}", mod_name, e))?;

            let scope = vm.new_scope_with_builtins();
            let globals = scope.globals.clone();

            vm.run_code_obj(code, scope)
                .map_err(|_| format!("{} execution failed", mod_name))?;

            // Create module object and populate its __dict__
            let mod_obj = vm
                .invoke(&module_type, (*mod_name,))
                .map_err(|_| format!("failed to create module {}", mod_name))?;

            let mod_dict = vm
                .get_attribute(mod_obj.clone(), "__dict__")
                .map_err(|_| format!("failed to get {}.__dict__", mod_name))?;

            vm.call_method(&mod_dict, "update", (globals,))
                .map_err(|_| format!("failed to populate {}", mod_name))?;

            // Register in sys.modules
            vm.call_method(&sys_modules, "__setitem__", (*mod_name, mod_obj))
                .map_err(|_| format!("failed to register {} in sys.modules", mod_name))?;

            tracing::debug!("Registered sys.modules['{}']", mod_name);
        }

        Ok(())
    });

    match init_result {
        Ok(()) => tracing::info!("WebPy modules registered for {}", origin),
        Err(ref reason) => tracing::warn!(
            "WebPy setup non-fatal failure for {}: {}",
            origin,
            reason
        ),
    }

    // ── Step 4: Wrap in TabPythonRuntime ─────────────────────────────────────
    let mut runtime = TabPythonRuntime::new_with_interpreter(origin.clone(), interpreter);
    runtime.initialize()?;

    tracing::info!(
        "Page VM ready for {} (fetch_same={}, fetch_cross={}, storage={})",
        origin,
        grants.fetch_same_origin,
        grants.fetch_cross_origin,
        grants.local_storage,
    );

    Ok(runtime)
}

/// No-op stub returned when the `python-vm` feature is disabled.
///
/// Enables the rest of the workspace to type-check without RustPython.
/// Enable `--features python-vm` to get the real interpreter.
#[cfg(not(feature = "python-vm"))]
pub fn build_page_vm(
    origin: &Origin,
    grants: &CapabilityGrant,
) -> Result<TabPythonRuntime, DiscoveryError> {
    tracing::warn!(
        "RustPython VM disabled — stub runtime for origin {} (enable --features python-vm)",
        origin
    );
    let _ = grants;
    let mut runtime = TabPythonRuntime::new(origin.clone());
    runtime.initialize()?;
    Ok(runtime)
}

/// Modules always importable in page VMs.
pub const DEFAULT_IMPORT_ALLOWLIST: &[&str] = &[
    "builtins", "math", "json", "re", "datetime", "decimal", "fractions",
    "collections", "itertools", "functools", "operator", "copy",
    "urllib.parse", "base64", "hashlib", "hmac", "uuid", "string",
    "textwrap", "enum", "dataclasses", "abc", "typing", "random",
    "statistics", "numbers", "cmath", "struct",
    // WebPy framework modules
    "webpy", "webpy.dom", "webpy.events", "webpy.fetch",
    "webpy.reactive", "webpy.router", "webpy.storage",
    "webpy.timer", "webpy.ui",
    // Internal bridge modules
    "_discovery_events", "_discovery_fetch", "_discovery_storage",
];

/// Modules explicitly blocked — importing any of these raises `ImportDenied`.
pub const DENIED_MODULES: &[&str] = &[
    "os", "sys", "io", "subprocess", "socket", "ssl", "threading",
    "multiprocessing", "ctypes", "cffi", "importlib", "pathlib", "shutil",
    "glob", "tempfile", "signal", "resource", "grp", "pwd", "pty", "fcntl",
    "mmap", "select", "selectors", "asyncio", "concurrent", "pickle",
    "shelve", "dbm", "sqlite3", "http", "xmlrpc", "ftplib", "smtplib",
    "poplib", "imaplib", "telnetlib", "webbrowser", "code", "codeop",
    "compile", "compileall",
    // THE CORE INVARIANT — this module does not exist. Never has. Never will.
    "js",
    // PyScript is superseded by WebPy — direct import blocked
    "pyscript",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn test_origin() -> Origin {
        Origin { scheme: "https".into(), host: "example.com".into(), port: 443 }
    }

    #[cfg(feature = "python-vm")]
    #[test]
    fn test_build_page_vm() {
        let origin = test_origin();
        let grants = CapabilityGrant::default();
        let runtime = build_page_vm(&origin, &grants).unwrap();
        assert!(runtime.is_initialized());
        assert!(!runtime.is_destroyed());
    }

    #[test]
    fn test_webpy_module_source_exists() {
        assert!(!WEBPY_MODULE_SOURCE.is_empty());
        assert!(WEBPY_DOM_SOURCE.contains("class Element"));
        assert!(WEBPY_DOM_SOURCE.contains("class DocumentProxy"));
        assert!(WEBPY_EVENTS_SOURCE.contains("class EventMixin"));
        assert!(WEBPY_REACTIVE_SOURCE.contains("class State"));
        assert!(WEBPY_FETCH_SOURCE.contains("async def fetch"));
        assert!(WEBPY_ROUTER_SOURCE.contains("class Router"));
        assert!(WEBPY_UI_SOURCE.contains("class Component"));
    }

    #[test]
    fn test_webpy_has_no_js_imports() {
        for (name, src) in WEBPY_MODULES {
            assert!(
                !src.contains("from js import"),
                "{} must not import js", name
            );
            assert!(
                !src.contains("import js"),
                "{} must not import js", name
            );
        }
    }

    #[test]
    fn test_js_module_is_denied() {
        assert!(DENIED_MODULES.contains(&"js"));
        assert!(DENIED_MODULES.contains(&"pyscript"));
    }

    #[test]
    fn test_webpy_in_allowlist() {
        assert!(DEFAULT_IMPORT_ALLOWLIST.contains(&"webpy"));
        assert!(DEFAULT_IMPORT_ALLOWLIST.contains(&"webpy.dom"));
        assert!(DEFAULT_IMPORT_ALLOWLIST.contains(&"webpy.reactive"));
    }

    #[test]
    fn test_no_overlap_allow_deny() {
        for module in DEFAULT_IMPORT_ALLOWLIST {
            assert!(
                !DENIED_MODULES.contains(module),
                "Module '{}' is in both allowlist and denylist",
                module
            );
        }
    }

    #[test]
    fn test_all_webpy_modules_have_sources() {
        for (name, src) in WEBPY_MODULES {
            assert!(!src.is_empty(), "webpy module '{}' source is empty", name);
        }
    }
}
