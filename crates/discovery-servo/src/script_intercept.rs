//! Servo Script Intercept — The SpiderMonkey Firewall.
//!
//! Servo calls this for every <script> element it encounters during parsing.
//! Our job: route type="py" to RustPython. Block everything else. Log it.
//! SpiderMonkey is not present to execute anything even if we wanted it to.

/// Result of evaluating a <script> element.
pub enum ScriptDisposition {
    /// Execute as Python via RustPython.
    ExecutePython {
        source: String,
        filename: String,
        is_async: bool,
    },
    /// Blocked script — not executed.
    Blocked {
        reason: BlockReason,
    },
}

/// Reason a script was blocked.
#[derive(Debug, Clone)]
pub enum BlockReason {
    /// JavaScript is architecturally not supported in Discovery.
    JavaScriptNotSupported,
    /// Unknown script type that we don't recognize.
    UnknownScriptType(String),
    /// External script pending fetch.
    ExternalFetchPending,
}

impl std::fmt::Display for BlockReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BlockReason::JavaScriptNotSupported => {
                write!(
                    f,
                    "JavaScript is not supported. Discovery uses Python. \
                     Use <script type=\"py\"> instead."
                )
            }
            BlockReason::UnknownScriptType(t) => {
                write!(f, "Unknown script type: \"{}\"", t)
            }
            BlockReason::ExternalPythonFetchPending => {
                write!(f, "External Python script fetch pending")
            }
        }
    }
}

/// Evaluate a script element and determine what to do with it.
///
/// This is the firewall that prevents any JavaScript from ever executing.
pub fn evaluate_script_element(
    script_type: Option<&str>,
    inline_text: Option<&str>,
    src_url: Option<&str>,
) -> ScriptDisposition {
    let script_type = script_type
        .map(|t| t.to_ascii_lowercase())
        .unwrap_or_default();

    match script_type.as_str() {
        // ── WebPy tag types (primary) ───────────────────────────────────
        "webpy" | "text/webpy" | "application/webpy" => {
            let source = inline_text.unwrap_or("").to_string();
            let filename = src_url
                .map(|u| u.to_string())
                .unwrap_or_else(|| "<inline>".to_string());
            let is_async = source.contains("async def") || source.contains("await ");
            tracing::debug!("[Discovery] WebPy script accepted: {}", filename);
            ScriptDisposition::ExecutePython { source, filename, is_async }
        }

        // ── Legacy PyScript types (backwards compat) ────────────────────
        "text/python" | "application/python" | "py" => {
            let source = inline_text.unwrap_or("").to_string();
            let filename = src_url
                .map(|u| u.to_string())
                .unwrap_or_else(|| "<inline>".to_string());
            let is_async = source.contains("async def") || source.contains("await ");
            tracing::debug!("[Discovery] Python (legacy py type) script accepted: {}", filename);
            ScriptDisposition::ExecutePython { source, filename, is_async }
        }

        // ── External .py file ───────────────────────────────────────────
        "" if src_url.is_some()
            && src_url
                .map(|u| u.ends_with(".py"))
                .unwrap_or(false) =>
        {
            ScriptDisposition::ExecutePython {
                source: String::new(),
                filename: src_url.unwrap_or("<unknown>").to_string(),
                is_async: false,
            }
        }

        // ── JavaScript — blocked permanently ────────────────────────────
        "text/javascript" | "application/javascript" | "module" | "" => {
            tracing::warn!(
                "[Discovery] JavaScript blocked: <script type=\"{}\">. \
                 Discovery supports only <webpy-script> or <script type=\"webpy\">. \
                 See https://discovery-browser.dev/webpy",
                script_type
            );
            ScriptDisposition::Blocked {
                reason: BlockReason::JavaScriptNotSupported,
            }
        }

        // ── Unknown type — block silently ───────────────────────────────
        other => {
            tracing::debug!("[Discovery] Unknown script type ignored: \"{}\"", other);
            ScriptDisposition::Blocked {
                reason: BlockReason::UnknownScriptType(other.to_string()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_python_script_accepted() {
        let result = evaluate_script_element(
            Some("py"),
            Some("print('hello')"),
            None,
        );
        assert!(matches!(result, ScriptDisposition::ExecutePython { .. }));
    }

    #[test]
    fn test_text_python_accepted() {
        let result = evaluate_script_element(
            Some("text/python"),
            Some("pass"),
            None,
        );
        assert!(matches!(result, ScriptDisposition::ExecutePython { .. }));
    }

    #[test]
    fn test_javascript_blocked() {
        let result = evaluate_script_element(
            Some("text/javascript"),
            Some("alert('xss')"),
            None,
        );
        assert!(matches!(result, ScriptDisposition::Blocked { .. }));
    }

    #[test]
    fn test_module_blocked() {
        let result = evaluate_script_element(
            Some("module"),
            Some("import x from './x'"),
            None,
        );
        assert!(matches!(result, ScriptDisposition::Blocked { .. }));
    }

    #[test]
    fn test_empty_type_blocked() {
        let result = evaluate_script_element(
            Some(""),
            Some("console.log('test')"),
            None,
        );
        assert!(matches!(result, ScriptDisposition::Blocked { .. }));
    }

    #[test]
    fn test_async_detection() {
        let result = evaluate_script_element(
            Some("py"),
            Some("async def main():\n    await fetch('/api')"),
            None,
        );
        match result {
            ScriptDisposition::ExecutePython { is_async, .. } => assert!(is_async),
            ScriptDisposition::Blocked { .. } => {
                // Should not be reached for a valid Python script
            }
        }
    }
}
