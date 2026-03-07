//! VM builder — THE critical file in Discovery.
//!
//! Establishes the PyScript contract:
//! - Globals (document, window, console, location, history, navigator) are injected
//! - The `pyscript` module is frozen into the VM
//! - The `js` module does NOT exist — never has, never will
//!
//! In a full build with RustPython, this constructs the Interpreter with
//! Settings, injects globals as builtins, registers native modules, freezes
//! pyscript.py, and applies the import sandbox.

use discovery_error::{DiscoveryError, Origin, PythonError};
use crate::runtime::TabPythonRuntime;

/// Capability grants for a page VM — determines what the page can access.
#[derive(Debug, Clone)]
pub struct CapabilityGrant {
    /// Whether the page can use fetch() for same-origin requests.
    pub fetch_same_origin: bool,
    /// Whether the page can use fetch() for cross-origin requests (CORS).
    pub fetch_cross_origin: bool,
    /// Whether the page can access localStorage.
    pub local_storage: bool,
    /// Whether the page can modify the document title.
    pub set_title: bool,
    /// Whether the page can push history state.
    pub push_state: bool,
    /// Custom allowed import modules beyond the default set.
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

/// The frozen pyscript.py source code.
/// This is embedded into every VM at startup.
pub const PYSCRIPT_MODULE_SOURCE: &str = include_str!("builtins/pyscript.py");

/// Build a page VM for a given origin.
///
/// This is the most important function in Discovery.
///
/// In a full RustPython build, it would:
/// 1. Create `rpy::Interpreter` with production Settings
/// 2. Inject globals into builtins: document, window, console, location, history, navigator
/// 3. Register `_discovery_events` and `_discovery_fetch` native modules
/// 4. Freeze `pyscript` module from pyscript.py
/// 5. Apply import sandbox (deny all, allow only whitelisted modules)
///
/// The returned runtime is ready to execute page scripts.
pub fn build_page_vm(
    origin: &Origin,
    grants: &CapabilityGrant,
) -> Result<TabPythonRuntime, DiscoveryError> {
    tracing::info!("Building page VM for origin {}", origin);

    // ── Step 1: Create the runtime ──────────────────────────────────────────
    let mut runtime = TabPythonRuntime::new(origin.clone());

    // ── Step 2: Initialize (inject globals, freeze modules, apply sandbox) ──
    //
    // In a full build with RustPython, this step would:
    //
    // let mut settings = rpy::Settings::default();
    // settings.quiet = true;
    // settings.no_user_site = true;
    // settings.optimize = rpy::OptimizeLevel::Basic;
    //
    // let interpreter = rpy::Interpreter::with_init(settings, |vm| {
    //     let builtins = vm.builtins.dict();
    //
    //     // Inject PyScript globals — these are Rust #[pyclass] objects
    //     builtins.set_item("document",  document::make(vm, dom_root, ipc_tx));
    //     builtins.set_item("window",    window::make(vm, dom_root, ipc_tx));
    //     builtins.set_item("console",   console::make(vm, ipc_tx));
    //     builtins.set_item("location",  location::make(vm, origin, ipc_tx));
    //     builtins.set_item("history",   history::make(vm, ipc_tx));
    //     builtins.set_item("navigator", navigator::make(vm));
    //
    //     // Register native backing modules
    //     vm.add_native_module("_discovery_events", event_bindings::make_module);
    //     vm.add_native_module("_discovery_fetch",  fetch_binding::make_module);
    //
    //     // Freeze the pyscript module
    //     vm.add_frozen_module("pyscript", PYSCRIPT_MODULE_SOURCE);
    //
    //     // Apply import sandbox
    //     sandbox::apply_allowlist(vm, grants);
    // });

    runtime.initialize()?;

    tracing::info!(
        "Page VM ready for origin {} (grants: fetch_same={}, fetch_cross={}, storage={})",
        origin,
        grants.fetch_same_origin,
        grants.fetch_cross_origin,
        grants.local_storage,
    );

    Ok(runtime)
}

/// List of modules that are always available in the import sandbox.
pub const DEFAULT_IMPORT_ALLOWLIST: &[&str] = &[
    // Safe standard library modules
    "builtins",
    "math",
    "json",
    "re",
    "datetime",
    "decimal",
    "fractions",
    "collections",
    "itertools",
    "functools",
    "operator",
    "copy",
    "urllib.parse",
    "base64",
    "hashlib",
    "hmac",
    "uuid",
    "string",
    "textwrap",
    "enum",
    "dataclasses",
    "abc",
    "typing",
    // Discovery-provided modules
    "pyscript",
    "_discovery_events",
    "_discovery_fetch",
];

/// Modules that are EXPLICITLY denied with a clear error message.
pub const DENIED_MODULES: &[&str] = &[
    "os",
    "sys",
    "io",
    "subprocess",
    "socket",
    "ssl",
    "threading",
    "multiprocessing",
    "ctypes",
    "cffi",
    "importlib",
    "pathlib",
    "shutil",
    "glob",
    "tempfile",
    "signal",
    "resource",
    "grp",
    "pwd",
    "pty",
    "fcntl",
    "mmap",
    "select",
    "selectors",
    "asyncio",      // Managed by the runtime, not directly accessible
    "concurrent",
    "pickle",
    "shelve",
    "dbm",
    "sqlite3",      // Page code uses localStorage API instead
    "http",
    "xmlrpc",
    "ftplib",
    "smtplib",
    "poplib",
    "imaplib",
    "telnetlib",
    "webbrowser",
    "code",
    "codeop",
    "compile",
    "compileall",
    // THE CRITICAL ONE:
    "js",           // Does not exist. Never existed. Never will.
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_page_vm() {
        let origin = Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        };
        let grants = CapabilityGrant::default();
        let runtime = build_page_vm(&origin, &grants).unwrap();
        assert!(runtime.is_initialized());
        assert!(!runtime.is_destroyed());
    }

    #[test]
    fn test_pyscript_module_source_exists() {
        assert!(!PYSCRIPT_MODULE_SOURCE.is_empty());
        assert!(PYSCRIPT_MODULE_SOURCE.contains("def display"));
        assert!(PYSCRIPT_MODULE_SOURCE.contains("def when"));
        assert!(PYSCRIPT_MODULE_SOURCE.contains("class HTML"));
        assert!(PYSCRIPT_MODULE_SOURCE.contains("class Element"));
        assert!(!PYSCRIPT_MODULE_SOURCE.contains("from js import"));
        assert!(!PYSCRIPT_MODULE_SOURCE.contains("import js"));
    }

    #[test]
    fn test_js_module_is_denied() {
        assert!(DENIED_MODULES.contains(&"js"));
    }

    #[test]
    fn test_default_allowlist_includes_pyscript() {
        assert!(DEFAULT_IMPORT_ALLOWLIST.contains(&"pyscript"));
        assert!(DEFAULT_IMPORT_ALLOWLIST.contains(&"math"));
        assert!(DEFAULT_IMPORT_ALLOWLIST.contains(&"json"));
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
}
