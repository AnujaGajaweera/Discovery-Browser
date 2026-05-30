//! `navigator` global — browser/platform identification and capabilities.

/// The `navigator` global object exposed to page scripts.
#[derive(Debug, Clone)]
pub struct NavigatorGlobal {
    /// Whether the browser is online (always true in production).
    pub online: bool,
    /// Whether cookies are enabled (always true in Discovery).
    pub cookie_enabled: bool,
    /// Number of logical CPU cores.
    pub hardware_concurrency: u32,
    /// Approximate device memory in GB.
    pub device_memory: f64,
}

impl NavigatorGlobal {
    pub fn new() -> Self {
        Self {
            online: true,
            cookie_enabled: true,
            hardware_concurrency: num_cpus(),
            device_memory: 4.0,
        }
    }

    /// `navigator.userAgent`
    pub fn user_agent(&self) -> &'static str {
        concat!(
            "Mozilla/5.0 (Discovery/",
            env!("CARGO_PKG_VERSION"),
            "; Servo; PyScript) Discovery/",
            env!("CARGO_PKG_VERSION"),
        )
    }

    /// `navigator.language` — system locale (BCP 47).
    pub fn language(&self) -> &'static str {
        "en-US"
    }

    /// `navigator.languages` — ordered list of preferred languages.
    pub fn languages(&self) -> Vec<&'static str> {
        vec!["en-US", "en"]
    }

    /// `navigator.platform` — OS platform string.
    pub fn platform(&self) -> &'static str {
        if cfg!(target_os = "windows") {
            "Win64"
        } else if cfg!(target_os = "macos") {
            "MacIntel"
        } else {
            "Linux x86_64"
        }
    }

    /// `navigator.vendor` — browser vendor string.
    pub fn vendor(&self) -> &'static str {
        "Discovery Browser Project"
    }

    /// `navigator.product` — always "Gecko" for compatibility.
    pub fn product(&self) -> &'static str {
        "Gecko"
    }

    /// `navigator.onLine` — network connectivity.
    pub fn on_line(&self) -> bool {
        self.online
    }

    /// `navigator.cookieEnabled`
    pub fn cookie_enabled(&self) -> bool {
        self.cookie_enabled
    }

    /// `navigator.doNotTrack` — always "1" (Discovery respects DNT).
    pub fn do_not_track(&self) -> &'static str {
        "1"
    }

    /// `navigator.javaEnabled()` → false (no Java in Discovery)
    pub fn java_enabled(&self) -> bool {
        false
    }

    /// `navigator.hardwareConcurrency` — CPU thread count.
    pub fn hardware_concurrency(&self) -> u32 {
        self.hardware_concurrency
    }

    /// `navigator.deviceMemory` — approximate RAM in GB.
    pub fn device_memory(&self) -> f64 {
        self.device_memory
    }

    /// `navigator.permissions.query({ name })` — simplified permission check.
    pub fn permissions_query(&self, permission_name: &str) -> &'static str {
        match permission_name {
            "notifications" | "push" | "geolocation" | "camera" | "microphone" => "prompt",
            "clipboard-read" | "clipboard-write" => "prompt",
            _ => "denied",
        }
    }
}

impl Default for NavigatorGlobal {
    fn default() -> Self {
        Self::new()
    }
}

/// Get the number of logical CPUs on the current system.
fn num_cpus() -> u32 {
    // std::thread::available_parallelism() is stable since Rust 1.59
    std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_user_agent_contains_discovery() {
        let nav = NavigatorGlobal::new();
        assert!(nav.user_agent().contains("Discovery"));
        assert!(nav.user_agent().contains("PyScript"));
        assert!(nav.user_agent().contains("Servo"));
    }

    #[test]
    fn test_java_disabled() {
        let nav = NavigatorGlobal::new();
        assert!(!nav.java_enabled(), "Java must be disabled in Discovery");
    }

    #[test]
    fn test_dnt_enabled() {
        let nav = NavigatorGlobal::new();
        assert_eq!(nav.do_not_track(), "1");
    }

    #[test]
    fn test_hardware_concurrency() {
        let nav = NavigatorGlobal::new();
        assert!(nav.hardware_concurrency() >= 1);
    }
}
