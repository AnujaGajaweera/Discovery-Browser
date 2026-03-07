//! Integration tests for the Discovery Browser workspace.
//!
//! These tests validate cross-crate interactions: script loading,
//! JS blocking, DOM bridging, IPC message serialization, and
//! security enforcement.

use discovery_servo::script_intercept::{self, ScriptDisposition, BlockReason};
use discovery_content::script_loader;
use discovery_python::vm_builder::{self, CapabilityGrant};
use discovery_python::sandbox::ImportSandbox;
use discovery_error::Origin;

/// ──── Script Intercept Tests ────────────────────────────────────────────

#[test]
fn test_all_javascript_types_blocked() {
    let js_types = vec![
        "text/javascript",
        "application/javascript",
        "module",
        "",  // empty type defaults to JS
    ];

    for script_type in js_types {
        let result = script_intercept::evaluate_script_element(
            Some(script_type),
            Some("alert('test')"),
            None,
        );
        assert!(
            matches!(result, ScriptDisposition::Blocked { .. }),
            "JavaScript type '{}' should be blocked",
            script_type
        );
    }
}

#[test]
fn test_all_python_types_accepted() {
    let py_types = vec!["py", "text/python", "application/python"];

    for script_type in py_types {
        let result = script_intercept::evaluate_script_element(
            Some(script_type),
            Some("print('hello')"),
            None,
        );
        assert!(
            matches!(result, ScriptDisposition::ExecutePython { .. }),
            "Python type '{}' should be accepted",
            script_type
        );
    }
}

/// ──── Script Loader Tests ───────────────────────────────────────────────

#[test]
fn test_script_loader_extracts_python_ignores_js() {
    let html = r#"
<!DOCTYPE html>
<html>
<head>
    <script type="text/javascript">alert('xss')</script>
    <script type="module">import x from './x'</script>
</head>
<body>
    <script type="py">
print("Hello from Discovery")
x = 42
    </script>
    <script type="text/python">
import json
data = json.loads('{}')
    </script>
    <py-script>
from pyscript import display
display("PyScript element works")
    </py-script>
</body>
</html>
    "#;

    let scripts = script_loader::extract_scripts(html, "https://example.com/test");
    // Should find exactly 3 Python scripts (2 <script type="py"> + 1 <py-script>)
    assert_eq!(
        scripts.len(), 3,
        "Expected 3 Python scripts, got {}",
        scripts.len()
    );

    // First script should contain "Hello from Discovery"
    assert!(scripts[0].source.contains("Hello from Discovery"));
    // Second should be text/python with json
    assert!(scripts[1].source.contains("json.loads"));
    // Third is py-script
    assert!(scripts[2].source.contains("display"));
}

#[test]
fn test_script_loader_empty_html() {
    let html = "<html><body><p>No scripts here</p></body></html>";
    let scripts = script_loader::extract_scripts(html, "https://example.com/");
    assert!(scripts.is_empty());
}

/// ──── Import Sandbox Tests ─────────────────────────────────────────────

#[test]
fn test_import_sandbox_denies_js_module_permanently() {
    let sandbox = ImportSandbox::new(&CapabilityGrant::default());

    // The `js` module must NEVER be importable — this is Discovery's core invariant
    assert!(sandbox.check_import("js").is_err());
    assert!(sandbox.check_import("js.document").is_err());
    assert!(sandbox.check_import("js.window").is_err());
}

#[test]
fn test_import_sandbox_denies_dangerous_modules() {
    let sandbox = ImportSandbox::new(&CapabilityGrant::default());

    let dangerous = vec![
        "os", "subprocess", "socket", "sys", "io",
        "ctypes", "signal", "multiprocessing", "threading",
        "importlib", "shutil", "pathlib",
    ];

    for module in dangerous {
        assert!(
            sandbox.check_import(module).is_err(),
            "Module '{}' should be denied in page scripts",
            module
        );
    }
}

#[test]
fn test_import_sandbox_allows_safe_modules() {
    let sandbox = ImportSandbox::new(&CapabilityGrant::default());

    let safe = vec![
        "math", "json", "re", "datetime", "collections",
        "itertools", "functools", "string", "random", "pyscript",
    ];

    for module in safe {
        assert!(
            sandbox.check_import(module).is_ok(),
            "Module '{}' should be allowed in page scripts",
            module
        );
    }
}

/// ──── VM Builder Tests ─────────────────────────────────────────────────

#[test]
fn test_vm_builder_creates_runtime() {
    let origin = Origin {
        scheme: "https".into(),
        host: "example.com".into(),
        port: 443,
    };
    let grants = CapabilityGrant::default();
    let runtime = vm_builder::build_page_vm(&origin, &grants);
    assert!(runtime.is_ok(), "VM builder should create a runtime successfully");
}

#[test]
fn test_vm_builder_different_origins() {
    let origins = vec![
        Origin { scheme: "https".into(), host: "a.com".into(), port: 443 },
        Origin { scheme: "https".into(), host: "b.com".into(), port: 443 },
        Origin { scheme: "http".into(), host: "localhost".into(), port: 8080 },
    ];

    for origin in origins {
        let grants = CapabilityGrant::default();
        let result = vm_builder::build_page_vm(&origin, &grants);
        assert!(result.is_ok(), "VM should build for origin {}", origin);
    }
}

/// ──── IPC Serialization Tests ──────────────────────────────────────────

#[test]
fn test_ipc_roundtrip_all_messages() {
    use discovery_ipc::*;
    use url::Url;

    let messages: Vec<BrowserToContent> = vec![
        BrowserToContent::Navigate(NavigateMsg {
            url: Url::parse("https://example.com").unwrap(),
            referrer: None,
            is_reload: false,
        }),
        BrowserToContent::Shutdown,
        BrowserToContent::ViewportResized(ViewportSize {
            width: 1920,
            height: 1080,
            device_pixel_ratio: 2.0,
        }),
        BrowserToContent::TimerFired(TimerHandle(42)),
    ];

    for msg in &messages {
        let json = serde_json::to_string(msg).unwrap();
        let _: BrowserToContent = serde_json::from_str(&json).unwrap();
    }
}

/// ──── Origin / Security Tests ──────────────────────────────────────────

#[test]
fn test_origin_isolation() {
    let a = Origin {
        scheme: "https".into(),
        host: "example.com".into(),
        port: 443,
    };
    let b = Origin {
        scheme: "https".into(),
        host: "evil.com".into(),
        port: 443,
    };
    let a2 = Origin {
        scheme: "http".into(),
        host: "example.com".into(),
        port: 80,
    };

    assert!(a.same_origin(&a.clone()));
    assert!(!a.same_origin(&b));
    assert!(!a.same_origin(&a2)); // Different scheme = different origin
}

/// ──── DOM Bridge Tests ─────────────────────────────────────────────────

#[test]
fn test_dom_bridge_mutation_batch() {
    use discovery_servo::dom_bridge::DomBridge;
    use discovery_python::dom_bindings::DomMutationRecord;

    let mut bridge = DomBridge::new();
    let div_id = bridge.register_element("div");
    let p_id = bridge.register_element("p");

    // Record mutations
    bridge.record_mutation(DomMutationRecord::SetTextContent {
        node_id: div_id,
        text: "Hello".into(),
    });
    bridge.record_mutation(DomMutationRecord::AddClass {
        node_id: p_id,
        class: "active".into(),
    });
    bridge.record_mutation(DomMutationRecord::SetStyle {
        node_id: div_id,
        property: "color".into(),
        value: "red".into(),
    });

    // Apply all mutations in one batch
    let applied = bridge.apply_mutations();
    assert_eq!(applied.len(), 3);

    // Verify the DOM state
    assert_eq!(bridge.get_element(div_id).unwrap().text_content, "Hello");
    assert!(bridge.get_element(p_id).unwrap().class_list_contains("active"));
    assert_eq!(
        bridge.get_element(div_id).unwrap().get_style("color"),
        Some("red")
    );
}

/// ──── Event Registry Tests ─────────────────────────────────────────────

#[test]
fn test_event_registry_lifecycle() {
    use discovery_python::event_bindings::EventRegistry;

    let mut registry = EventRegistry::new();

    // Register multiple handlers
    let h1 = registry.register("click", Some("#btn"), "handle_click");
    let h2 = registry.register("click", Some("#btn"), "handle_click_2");
    let h3 = registry.register("keydown", None, "handle_keydown");

    assert_eq!(registry.count(), 3);

    // Find handlers for specific event + selector
    let click_handlers = registry.find_handlers("click", "#btn");
    assert_eq!(click_handlers.len(), 2);

    // Unregister one
    registry.unregister(h1);
    assert_eq!(registry.count(), 2);

    // Clear all (navigation)
    registry.clear();
    assert_eq!(registry.count(), 0);
}

/// ──── Tab Manager Tests ────────────────────────────────────────────────

#[test]
fn test_tab_manager_full_lifecycle() {
    use discovery_browser::tab_manager::{TabManager, TabStatus};

    let mut mgr = TabManager::new();

    // Create tabs
    let t1 = mgr.create_tab("https://example.com");
    let t2 = mgr.create_tab("https://rust-lang.org");
    let t3 = mgr.create_tab("discovery://newtab");
    assert_eq!(mgr.count(), 3);

    // First tab should be active by default
    assert_eq!(mgr.active_tab().unwrap().id, t1);

    // Switch active tab
    mgr.activate_tab(t2);
    assert_eq!(mgr.active_tab().unwrap().id, t2);

    // Close active tab — should switch to latest
    mgr.close_tab(t2).unwrap();
    assert_eq!(mgr.count(), 2);

    // Crash and recover
    mgr.mark_crashed(t1);
    assert_eq!(mgr.get_tab(t1).unwrap().status, TabStatus::Crashed);
    mgr.reload_tab(t1).unwrap();
    assert_eq!(mgr.get_tab(t1).unwrap().status, TabStatus::Loading);

    // Shutdown all
    mgr.shutdown_all();
    assert_eq!(mgr.count(), 0);
}

/// ──── Navigation Tests ─────────────────────────────────────────────────

#[test]
fn test_navigation_back_forward() {
    use discovery_browser::navigation::TabNavigationSession;
    use url::Url;

    let mut session = TabNavigationSession::new();

    session.navigate(Url::parse("https://a.com").unwrap(), "Page A");
    session.navigate(Url::parse("https://b.com").unwrap(), "Page B");
    session.navigate(Url::parse("https://c.com").unwrap(), "Page C");

    assert!(!session.can_go_forward());
    assert!(session.can_go_back());

    // Go back twice
    let back1 = session.go_back().unwrap();
    assert_eq!(back1.url.host_str(), Some("b.com"));

    let back2 = session.go_back().unwrap();
    assert_eq!(back2.url.host_str(), Some("a.com"));

    assert!(!session.can_go_back()); // At the start

    // Go forward
    let fwd = session.go_forward().unwrap();
    assert_eq!(fwd.url.host_str(), Some("b.com"));

    // Navigate to new page — forward history should be truncated
    session.navigate(Url::parse("https://d.com").unwrap(), "Page D");
    assert!(!session.can_go_forward());
}

/// ──── Internal Pages Tests ─────────────────────────────────────────────

#[test]
fn test_internal_pages_use_python_not_js() {
    use discovery_browser::internal_pages;

    let pages = vec![
        internal_pages::INTERNAL_NEWTAB,
        internal_pages::INTERNAL_ABOUT,
        internal_pages::INTERNAL_ERROR,
    ];

    for page_url in pages {
        let html = internal_pages::render_internal_page(page_url);

        // Must contain Python script tags
        if html.contains("script") {
            assert!(
                html.contains("type=\"py\""),
                "Internal page {} must use type=\"py\", not JavaScript",
                page_url
            );
            // Must NOT contain JavaScript script tags
            assert!(
                !html.contains("text/javascript"),
                "Internal page {} must not contain text/javascript",
                page_url
            );
        }
    }
}

/// ──── CSP Tests ────────────────────────────────────────────────────────

#[test]
fn test_csp_blocks_javascript_mimes() {
    use discovery_network::csp::ContentSecurityPolicy;

    let csp = ContentSecurityPolicy::discovery_default();

    // JavaScript MIME types must be blocked
    let js_mimes = vec![
        "application/javascript",
        "text/javascript",
        "application/x-javascript",
        "text/ecmascript",
    ];

    for mime in js_mimes {
        assert!(
            !csp.allows_script_type(mime),
            "CSP should block JavaScript MIME type: {}",
            mime
        );
    }

    // Python MIME types must be allowed
    assert!(csp.allows_script_type("text/python"));
    assert!(csp.allows_script_type("application/python"));
}

/// ──── URL Bar Tests ────────────────────────────────────────────────────

#[test]
fn test_url_bar_search_vs_navigation() {
    use discovery_ui::url_bar::UrlBar;

    let mut bar = UrlBar::new();

    // Direct URL
    bar.update_text("example.com");
    assert_eq!(bar.commit(), "https://example.com");

    // Full URL
    bar.update_text("https://rust-lang.org");
    assert_eq!(bar.commit(), "https://rust-lang.org");

    // Search query
    bar.update_text("rust programming guide");
    let result = bar.commit();
    assert!(result.starts_with("https://duckduckgo.com/?q="));
    assert!(result.contains("rust"));
}
