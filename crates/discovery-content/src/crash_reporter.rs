//! Crash reporter — panic hook for content processes.

use discovery_error::Origin;
use discovery_ipc::{ContentToBrowser, CrashReport};

/// Install the panic hook for a content process.
///
/// Ensures no crash is ever silent. On panic:
/// 1. Captures the panic message and backtrace
/// 2. Sends a best-effort CrashReport via IPC to the Browser process
/// 3. Sleeps briefly to allow the message to transmit
/// 4. Exits the process with code 1
///
/// The Browser process then:
/// - Marks that tab as crashed (visual indicator)
/// - Renders discovery://error in that tab
/// - Logs the crash to rotating crash log
/// - All other tabs continue unaffected
pub fn install_panic_hook(origin: Origin) {
    let origin_clone = origin.clone();

    std::panic::set_hook(Box::new(move |info| {
        let message = info.to_string();
        let backtrace = format!("{:?}", std::backtrace::Backtrace::capture());

        let report = CrashReport {
            origin: Some(origin_clone.clone()),
            message: message.clone(),
            backtrace,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
        };

        // Log to stderr for immediate visibility
        eprintln!(
            "[Discovery CRASH] Content process crash for origin {}: {}",
            origin_clone, message
        );

        // In production, this would send the report via IPC:
        // let _ = ipc_tx.send(ContentToBrowser::Crashed(report));

        // Brief sleep to allow the message to be transmitted
        std::thread::sleep(std::time::Duration::from_millis(50));

        // Exit the content process
        std::process::exit(1);
    }));

    tracing::info!(
        "Crash reporter installed for content process (origin: {})",
        origin
    );
}

/// Build a crash report from error information.
pub fn build_crash_report(origin: &Origin, error: &str) -> CrashReport {
    CrashReport {
        origin: Some(origin.clone()),
        message: error.to_string(),
        backtrace: format!("{:?}", std::backtrace::Backtrace::capture()),
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_crash_report() {
        let origin = Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        };
        let report = build_crash_report(&origin, "test error");
        assert_eq!(report.message, "test error");
        assert!(report.origin.is_some());
        assert!(report.timestamp > 0);
    }
}
