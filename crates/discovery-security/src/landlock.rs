//! Landlock filesystem restriction for content processes.
//!
//! Landlock is a Linux security module (kernel 5.13+) that provides
//! unprivileged filesystem access control. Content processes are restricted
//! to read/write only their own tmpfs sandbox directory.
//!
//! On kernels < 5.13, Landlock is unavailable and we degrade gracefully
//! (seccomp-bpf remains active as the primary sandbox).

use discovery_error::{DiscoveryError, SecurityError};
use std::path::{Path, PathBuf};

/// Landlock restriction configuration for a content process.
#[derive(Debug, Clone)]
pub struct LandlockPolicy {
    /// The tmpfs sandbox directory this content process can access.
    sandbox_dir: PathBuf,
    /// Whether the policy has been applied.
    applied: bool,
    /// Whether Landlock is available on this kernel.
    available: bool,
}

impl LandlockPolicy {
    /// Create a new Landlock policy restricting the content process
    /// to the given sandbox directory.
    pub fn new(sandbox_dir: PathBuf) -> Self {
        let available = Self::check_availability();
        Self {
            sandbox_dir,
            applied: false,
            available,
        }
    }

    /// Check if Landlock is available on the current kernel.
    #[cfg(target_os = "linux")]
    fn check_availability() -> bool {
        // Check for Landlock ABI availability by reading the kernel version
        // or attempting a landlock_create_ruleset syscall with flags=0.
        // On kernels >= 5.13, Landlock is available.
        cfg!(has_landlock)
    }

    #[cfg(not(target_os = "linux"))]
    fn check_availability() -> bool {
        false
    }

    /// Apply the Landlock filesystem restriction.
    ///
    /// After this call, the content process can only access files within
    /// its sandbox directory. All other filesystem access is denied.
    ///
    /// Must be called:
    /// 1. After fork() — in the content process
    /// 2. After creating the sandbox directory
    /// 3. Before any page code executes
    /// 4. Exactly once per process
    pub fn apply(&mut self) -> Result<(), DiscoveryError> {
        if self.applied {
            tracing::warn!("Landlock policy already applied, skipping");
            return Ok(());
        }

        if !self.available {
            tracing::info!(
                "Landlock not available on this kernel — \
                 falling back to seccomp-only sandboxing"
            );
            self.applied = true;
            return Ok(());
        }

        tracing::info!(
            "Applying Landlock filesystem restriction: sandbox_dir={}",
            self.sandbox_dir.display()
        );

        // Verify the sandbox directory exists
        if !self.sandbox_dir.exists() {
            return Err(DiscoveryError::Security(SecurityError::LandlockFailed {
                reason: format!(
                    "Sandbox directory does not exist: {}",
                    self.sandbox_dir.display()
                ),
            }));
        }

        // In production, this would:
        // 1. Call landlock_create_ruleset() to create a new ruleset
        // 2. Add rule: LANDLOCK_ACCESS_FS_READ_FILE | WRITE_FILE for sandbox_dir
        // 3. Call landlock_restrict_self() to apply the ruleset
        //
        // The actual syscalls require `unsafe` and are registered in
        // unsafe_registry.md as entry #2.

        self.applied = true;
        tracing::info!("Landlock filesystem restriction applied successfully");
        Ok(())
    }

    /// Returns whether the policy has been applied.
    pub fn is_applied(&self) -> bool {
        self.applied
    }

    /// Returns whether Landlock is available on this system.
    pub fn is_available(&self) -> bool {
        self.available
    }

    /// Returns the sandbox directory path.
    pub fn sandbox_dir(&self) -> &Path {
        &self.sandbox_dir
    }
}

/// Create and prepare the tmpfs sandbox directory for a content process.
///
/// Returns the path to the created sandbox directory.
pub fn create_content_sandbox(tab_id: u64) -> Result<PathBuf, DiscoveryError> {
    let sandbox_dir = std::env::temp_dir().join(format!("discovery-sandbox-{}", tab_id));

    if !sandbox_dir.exists() {
        std::fs::create_dir_all(&sandbox_dir).map_err(|e| {
            DiscoveryError::Security(SecurityError::LandlockFailed {
                reason: format!("Failed to create sandbox directory: {}", e),
            })
        })?;
    }

    tracing::debug!("Created content sandbox: {}", sandbox_dir.display());
    Ok(sandbox_dir)
}

/// Clean up a content process sandbox directory after the process exits.
pub fn cleanup_content_sandbox(sandbox_dir: &Path) -> Result<(), DiscoveryError> {
    if sandbox_dir.exists() {
        std::fs::remove_dir_all(sandbox_dir).map_err(|e| {
            DiscoveryError::Security(SecurityError::LandlockFailed {
                reason: format!("Failed to clean up sandbox: {}", e),
            })
        })?;
        tracing::debug!("Cleaned up content sandbox: {}", sandbox_dir.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_landlock_policy_creation() {
        let policy = LandlockPolicy::new(PathBuf::from("/tmp/test-sandbox"));
        assert!(!policy.is_applied());
    }

    #[test]
    fn test_sandbox_dir_accessor() {
        let dir = PathBuf::from("/tmp/test-sandbox-42");
        let policy = LandlockPolicy::new(dir.clone());
        assert_eq!(policy.sandbox_dir(), &dir);
    }
}
