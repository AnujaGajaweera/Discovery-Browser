//! Python import sandbox — deny by default, allowlist only.
//!
//! Installed as a custom import hook in the RustPython VM before any page script runs.
//! Every import is checked against the allowlist. Modules not on the list raise ImportError.
//! The `js` module is explicitly denied with a clear error message.

use discovery_error::{DiscoveryError, PythonError};
use crate::vm_builder::{CapabilityGrant, DEFAULT_IMPORT_ALLOWLIST, DENIED_MODULES};
use std::collections::HashSet;

/// Import sandbox enforcer.
#[derive(Debug, Clone)]
pub struct ImportSandbox {
    /// Modules that are allowed to be imported.
    allowed: HashSet<String>,
    /// Modules that have been explicitly denied (for clear error messages).
    denied: HashSet<String>,
}

impl ImportSandbox {
    /// Create a new import sandbox with the default allowlist.
    pub fn new(grants: &CapabilityGrant) -> Self {
        let mut allowed: HashSet<String> = DEFAULT_IMPORT_ALLOWLIST
            .iter()
            .map(|s| s.to_string())
            .collect();

        // Add any extra granted imports
        for module in &grants.extra_imports {
            allowed.insert(module.clone());
        }

        let denied: HashSet<String> = DENIED_MODULES
            .iter()
            .map(|s| s.to_string())
            .collect();

        Self { allowed, denied }
    }

    /// Check if a module import is allowed.
    ///
    /// Returns Ok(()) if the import is allowed, or Err with a clear error message.
    pub fn check_import(&self, module_name: &str) -> Result<(), DiscoveryError> {
        let top_level = module_name.split('.').next().unwrap_or(module_name);

        // Special case: the `js` module
        if top_level == "js" {
            return Err(DiscoveryError::Python(PythonError::ImportDenied {
                module: "js".into(),
            }));
        }

        // Check explicit deny list first (for clear error messages)
        if self.denied.contains(top_level) {
            tracing::warn!(
                "Import denied: '{}' — module is restricted in page scripts",
                module_name
            );
            return Err(DiscoveryError::Python(PythonError::ImportDenied {
                module: module_name.into(),
            }));
        }

        // Check allowlist
        if self.allowed.contains(top_level) || self.allowed.contains(module_name) {
            return Ok(());
        }

        // Default deny — module not on allowlist
        tracing::warn!(
            "Import denied: '{}' — not in the import allowlist",
            module_name
        );
        Err(DiscoveryError::Python(PythonError::ImportDenied {
            module: module_name.into(),
        }))
    }

    /// Check if a module is on the allowed list (without raising an error).
    pub fn is_allowed(&self, module_name: &str) -> bool {
        let top_level = module_name.split('.').next().unwrap_or(module_name);
        self.allowed.contains(top_level) || self.allowed.contains(module_name)
    }

    /// Add a module to the allowlist at runtime.
    pub fn allow(&mut self, module_name: &str) {
        self.allowed.insert(module_name.to_string());
    }

    /// Returns the number of allowed modules.
    pub fn allowed_count(&self) -> usize {
        self.allowed.len()
    }

    /// Returns the number of explicitly denied modules.
    pub fn denied_count(&self) -> usize {
        self.denied.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allowed_modules() {
        let sandbox = ImportSandbox::new(&CapabilityGrant::default());
        assert!(sandbox.check_import("math").is_ok());
        assert!(sandbox.check_import("json").is_ok());
        assert!(sandbox.check_import("pyscript").is_ok());
        assert!(sandbox.check_import("re").is_ok());
        assert!(sandbox.check_import("collections").is_ok());
    }

    #[test]
    fn test_denied_modules() {
        let sandbox = ImportSandbox::new(&CapabilityGrant::default());
        assert!(sandbox.check_import("os").is_err());
        assert!(sandbox.check_import("subprocess").is_err());
        assert!(sandbox.check_import("socket").is_err());
        assert!(sandbox.check_import("sys").is_err());
        assert!(sandbox.check_import("io").is_err());
    }

    #[test]
    fn test_js_module_permanently_denied() {
        let sandbox = ImportSandbox::new(&CapabilityGrant::default());
        let result = sandbox.check_import("js");
        assert!(result.is_err());

        // Even via submodule
        let result2 = sandbox.check_import("js.document");
        assert!(result2.is_err());
    }

    #[test]
    fn test_unknown_module_denied() {
        let sandbox = ImportSandbox::new(&CapabilityGrant::default());
        assert!(sandbox.check_import("unknown_module").is_err());
    }

    #[test]
    fn test_extra_grants() {
        let grants = CapabilityGrant {
            extra_imports: vec!["custom_module".into()],
            ..Default::default()
        };
        let sandbox = ImportSandbox::new(&grants);
        assert!(sandbox.check_import("custom_module").is_ok());
    }

    #[test]
    fn test_submodule_allowed() {
        let sandbox = ImportSandbox::new(&CapabilityGrant::default());
        // urllib.parse should be allowed because urllib.parse is in the allowlist
        // and the top-level check should handle this
        assert!(sandbox.check_import("urllib.parse").is_ok());
    }
}
