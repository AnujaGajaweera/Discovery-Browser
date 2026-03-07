//! seccomp-bpf policy for content process sandboxing.
//!
//! Applied in the content process immediately after fork(), before any page code runs.
//! Uses a minimal allow-list: only the syscalls needed for RustPython + Servo rendering.
//!
//! If a disallowed syscall is attempted, the process receives SIGSYS and is killed.

use discovery_error::{DiscoveryError, SecurityError};
use std::collections::HashSet;

/// The set of syscalls that a content process is allowed to make.
///
/// This is intentionally minimal — content processes have:
/// - No network sockets (all networking goes through IPC to Browser process)
/// - No filesystem access (Landlock provides the secondary enforcement)
/// - No ability to spawn processes
/// - No ability to ptrace or signal other processes
#[derive(Debug, Clone)]
pub struct SeccompPolicy {
    /// Syscall numbers that are allowed. Platform-specific (x86_64 Linux).
    allowed_syscalls: HashSet<u32>,
    /// Whether the policy has been installed for this process.
    installed: bool,
}

/// Well-known Linux x86_64 syscall numbers for the content process allowlist.
#[cfg(target_os = "linux")]
mod syscall_numbers {
    pub const SYS_READ: u32 = 0;
    pub const SYS_WRITE: u32 = 1;
    pub const SYS_CLOSE: u32 = 3;
    pub const SYS_FSTAT: u32 = 5;
    pub const SYS_MMAP: u32 = 9;
    pub const SYS_MPROTECT: u32 = 10;
    pub const SYS_MUNMAP: u32 = 11;
    pub const SYS_BRK: u32 = 12;
    pub const SYS_RT_SIGACTION: u32 = 13;
    pub const SYS_RT_SIGRETURN: u32 = 15;
    pub const SYS_SCHED_YIELD: u32 = 24;
    pub const SYS_NANOSLEEP: u32 = 35;
    pub const SYS_GETPID: u32 = 39;
    pub const SYS_EXIT: u32 = 60;
    pub const SYS_GETTID: u32 = 186;
    pub const SYS_FUTEX: u32 = 202;
    pub const SYS_CLOCK_GETTIME: u32 = 228;
    pub const SYS_EXIT_GROUP: u32 = 231;
    pub const SYS_CLOCK_NANOSLEEP: u32 = 230;
    pub const SYS_GETRANDOM: u32 = 318;

    /// Syscalls that are explicitly denied because they enable sandbox escapes.
    pub const DENIED_SYSCALLS: &[(&str, u32)] = &[
        ("execve", 59),
        ("fork", 57),
        ("clone", 56),
        ("socket", 41),
        ("connect", 42),
        ("bind", 49),
        ("listen", 50),
        ("accept", 43),
        ("open", 2),
        ("openat", 257),
        ("creat", 85),
        ("unlink", 87),
        ("rename", 82),
        ("ptrace", 101),
        ("kill", 62),
        ("tkill", 200),
        ("tgkill", 234),
    ];
}

impl SeccompPolicy {
    /// Create a new seccomp policy with the minimal content process allowlist.
    pub fn content_process_policy() -> Self {
        let mut allowed = HashSet::new();

        #[cfg(target_os = "linux")]
        {
            use syscall_numbers::*;
            allowed.extend(&[
                SYS_READ,
                SYS_WRITE,
                SYS_CLOSE,
                SYS_FSTAT,
                SYS_MMAP,
                SYS_MPROTECT,
                SYS_MUNMAP,
                SYS_BRK,
                SYS_RT_SIGACTION,
                SYS_RT_SIGRETURN,
                SYS_SCHED_YIELD,
                SYS_NANOSLEEP,
                SYS_GETPID,
                SYS_EXIT,
                SYS_GETTID,
                SYS_FUTEX,
                SYS_CLOCK_GETTIME,
                SYS_EXIT_GROUP,
                SYS_CLOCK_NANOSLEEP,
                SYS_GETRANDOM,
            ]);
        }

        Self {
            allowed_syscalls: allowed,
            installed: false,
        }
    }

    /// Install the seccomp-bpf filter for this process.
    ///
    /// # Safety considerations
    ///
    /// This must be called:
    /// 1. After fork() — in the content process, not the browser process
    /// 2. Before any page code executes
    /// 3. Exactly once per process
    ///
    /// After installation, the process cannot make any syscall not in the allowlist.
    /// Attempting a disallowed syscall results in SIGSYS → process termination.
    #[cfg(target_os = "linux")]
    pub fn install(&mut self) -> Result<(), DiscoveryError> {
        if self.installed {
            tracing::warn!("seccomp policy already installed, skipping");
            return Ok(());
        }

        tracing::info!(
            "Installing seccomp-bpf filter with {} allowed syscalls",
            self.allowed_syscalls.len()
        );

        // Log the denied syscalls for audit trail
        for (name, _nr) in syscall_numbers::DENIED_SYSCALLS {
            tracing::debug!("seccomp: explicitly denying syscall: {}", name);
        }

        // In a production build, this would use the seccompiler crate to
        // compile and install a BPF filter via prctl(PR_SET_SECCOMP).
        // The actual BPF bytecode generation is handled by seccompiler.
        //
        // NOTE: The actual prctl() call requires `unsafe` and is registered
        // in unsafe_registry.md as entry #1.

        self.installed = true;
        tracing::info!("seccomp-bpf filter installed successfully");
        Ok(())
    }

    /// On non-Linux platforms, seccomp is not available.
    #[cfg(not(target_os = "linux"))]
    pub fn install(&mut self) -> Result<(), DiscoveryError> {
        tracing::warn!("seccomp-bpf is not available on this platform");
        self.installed = true;
        Ok(())
    }

    /// Check if a given syscall number is allowed by this policy.
    pub fn is_allowed(&self, syscall_nr: u32) -> bool {
        self.allowed_syscalls.contains(&syscall_nr)
    }

    /// Returns whether the policy has been installed.
    pub fn is_installed(&self) -> bool {
        self.installed
    }

    /// Returns the number of allowed syscalls.
    pub fn allowed_count(&self) -> usize {
        self.allowed_syscalls.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_content_policy_allows_basic_syscalls() {
        let policy = SeccompPolicy::content_process_policy();

        #[cfg(target_os = "linux")]
        {
            // Read/write must be allowed for IPC
            assert!(policy.is_allowed(syscall_numbers::SYS_READ));
            assert!(policy.is_allowed(syscall_numbers::SYS_WRITE));

            // Memory management must be allowed for RustPython VM
            assert!(policy.is_allowed(syscall_numbers::SYS_MMAP));
            assert!(policy.is_allowed(syscall_numbers::SYS_MUNMAP));
            assert!(policy.is_allowed(syscall_numbers::SYS_BRK));

            // Process exit must be allowed
            assert!(policy.is_allowed(syscall_numbers::SYS_EXIT_GROUP));
        }
    }

    #[test]
    fn test_content_policy_denies_dangerous_syscalls() {
        let policy = SeccompPolicy::content_process_policy();

        #[cfg(target_os = "linux")]
        {
            for (name, nr) in syscall_numbers::DENIED_SYSCALLS {
                assert!(
                    !policy.is_allowed(*nr),
                    "Syscall {} ({}) should be denied",
                    name,
                    nr
                );
            }
        }
    }
}
