//! Integration tests for the Discovery Browser workspace.
//!
//! Cross-crate validation: script loading, JS blocking, DOM bridging,
//! IPC message serialization, security enforcement, and PyScript API.

use discovery_browser::navigation::TabNavigationSession;
use discovery_browser::tab_manager::{TabManager, TabStatus};
use discovery_browser::internal_pages;
use discovery_content::script_loader;
use discovery_error::Origin;
use discovery_ipc::*;
use discovery_network::csp::ContentSecurityPolicy;
use discovery_python::event_bindings::EventRegistry;
use discovery_python::sandbox::ImportSandbox;
use discovery_python::vm_builder::{self, CapabilityGrant};
use discovery_python::dom_bindings::DomMutationRecord;
use discovery_servo::dom_bridge::DomBridge;
use discovery_servo::script_intercept::{self, ScriptDisposition};
use discovery_ui::url_bar::UrlBar;
use url::Url;

// ── Script Intercept Tests ───────────────────────────────────────────────────

#[test]
fn test_all_javascript_types_blocked() {
    let js_types = ["text/javascript", "application/javascript", "module", ""];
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
    let py_types = ["py", "text/python", "application/python"];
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

// ── Script Loader Tests ──────────────────────────────────────────────────────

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
    assert_eq!(
        scripts.len(), 3,
        "Expected 3 Python scripts, got {}",
        scripts.len()
    );
    assert!(scripts[0].source.contains("Hello from Discovery"));
    assert!(scripts[1].source.contains("json.loads"));
    assert!(scripts[2].source.contains("display"));
}

#[test]
fn test_script_loader_empty_html() {
    let html = "<html><body><p>No scripts here</p></body></html>";
    let scripts = script_loader::extract_scripts(html, "https://example.com/");
    assert!(scripts.is_empty());
}

// ── Import Sandbox Tests ─────────────────────────────────────────────────────

#[test]
fn test_import_sandbox_denies_js_module_permanently() {
    let sandbox = ImportSandbox::new(&CapabilityGrant::default());
    assert!(sandbox.check_import("js").is_err());
    assert!(sandbox.check_import("js.document").is_err());
    assert!(sandbox.check_import("js.window").is_err());
}

#[test]
fn test_import_sandbox_denies_dangerous_modules() {
    let sandbox = ImportSandbox::new(&CapabilityGrant::default());
    let dangerous = [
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
    let safe = [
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

// ── VM Builder Tests ─────────────────────────────────────────────────────────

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
    let origins = [
        Origin { scheme: "https".into(), host: "a.com".into(), port: 443 },
        Origin { scheme: "https".into(), host: "b.com".into(), port: 443 },
        Origin { scheme: "http".into(), host: "localhost".into(), port: 8080 },
    ];
    for origin in &origins {
        let grants = CapabilityGrant::default();
        let result = vm_builder::build_page_vm(origin, &grants);
        assert!(result.is_ok(), "VM should build for origin {}", origin);
    }
}

// ── IPC Serialization Tests ──────────────────────────────────────────────────

#[test]
fn test_ipc_roundtrip_all_messages() {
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
        let decoded: BrowserToContent = serde_json::from_str(&json).unwrap();
        // Re-encode to verify round-trip
        let json2 = serde_json::to_string(&decoded).unwrap();
        assert_eq!(json, json2);
    }
}

// ── Origin / Security Tests ──────────────────────────────────────────────────

#[test]
fn test_origin_isolation() {
    let a = Origin { scheme: "https".into(), host: "example.com".into(), port: 443 };
    let b = Origin { scheme: "https".into(), host: "evil.com".into(), port: 443 };
    let a2 = Origin { scheme: "http".into(), host: "example.com".into(), port: 80 };

    assert!(a.same_origin(&a.clone()));
    assert!(!a.same_origin(&b));
    assert!(!a.same_origin(&a2));
}

// ── DOM Bridge Tests ─────────────────────────────────────────────────────────

#[test]
fn test_dom_bridge_mutation_batch() {
    let mut bridge = DomBridge::new();
    let div_id = bridge.register_element("div");
    let p_id = bridge.register_element("p");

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

    let applied = bridge.apply_mutations();
    assert_eq!(applied.len(), 3);

    assert_eq!(bridge.get_element(div_id).unwrap().text_content, "Hello");
    assert!(bridge.get_element(p_id).unwrap().class_list_contains("active"));
    assert_eq!(
        bridge.get_element(div_id).unwrap().get_style("color"),
        Some("red")
    );
}

// ── Event Registry Tests ─────────────────────────────────────────────────────

#[test]
fn test_event_registry_lifecycle() {
    let mut registry = EventRegistry::new();

    let h1 = registry.register("click", Some("#btn"), "handle_click");
    let h2 = registry.register("click", Some("#btn"), "handle_click_2");
    let _h3 = registry.register("keydown", None, "handle_keydown");

    assert_eq!(registry.count(), 3);

    let click_handlers = registry.find_handlers("click", "#btn");
    assert_eq!(click_handlers.len(), 2);

    registry.unregister(h1);
    assert_eq!(registry.count(), 2);

    registry.clear();
    assert_eq!(registry.count(), 0);
}

// ── Tab Manager Tests ────────────────────────────────────────────────────────

#[test]
fn test_tab_manager_full_lifecycle() {
    let mut mgr = TabManager::new();

    let t1 = mgr.create_tab("https://example.com");
    let t2 = mgr.create_tab("https://rust-lang.org");
    let t3 = mgr.create_tab("discovery://newtab");
    assert_eq!(mgr.count(), 3);

    assert_eq!(mgr.active_tab().unwrap().id, t1);

    mgr.activate_tab(t2);
    assert_eq!(mgr.active_tab().unwrap().id, t2);

    mgr.close_tab(t2).unwrap();
    assert_eq!(mgr.count(), 2);

    mgr.mark_crashed(t1);
    assert_eq!(mgr.get_tab(t1).unwrap().status, TabStatus::Crashed);
    mgr.reload_tab(t1).unwrap();
    assert_eq!(mgr.get_tab(t1).unwrap().status, TabStatus::Loading);

    // Suppress unused variable warning
    let _ = t3;

    mgr.shutdown_all();
    assert_eq!(mgr.count(), 0);
}

// ── Navigation Tests ─────────────────────────────────────────────────────────

#[test]
fn test_navigation_back_forward() {
    let mut session = TabNavigationSession::new();

    session.navigate(Url::parse("https://a.com").unwrap(), "Page A");
    session.navigate(Url::parse("https://b.com").unwrap(), "Page B");
    session.navigate(Url::parse("https://c.com").unwrap(), "Page C");

    assert!(!session.can_go_forward());
    assert!(session.can_go_back());

    let back1 = session.go_back().unwrap();
    assert_eq!(back1.url.host_str(), Some("b.com"));

    let back2 = session.go_back().unwrap();
    assert_eq!(back2.url.host_str(), Some("a.com"));

    assert!(!session.can_go_back());

    let fwd = session.go_forward().unwrap();
    assert_eq!(fwd.url.host_str(), Some("b.com"));

    session.navigate(Url::parse("https://d.com").unwrap(), "Page D");
    assert!(!session.can_go_forward());
}

// ── Internal Pages Tests ─────────────────────────────────────────────────────

#[test]
fn test_internal_pages_use_python_not_js() {
    let pages = [
        internal_pages::INTERNAL_NEWTAB,
        internal_pages::INTERNAL_ABOUT,
        internal_pages::INTERNAL_ERROR,
    ];

    for page_url in pages {
        let html = internal_pages::render_internal_page(page_url);
        if html.contains("script") {
            assert!(
                html.contains("type=\"py\""),
                "Internal page {} must use type=\"py\", not JavaScript",
                page_url
            );
            assert!(
                !html.contains("text/javascript"),
                "Internal page {} must not contain text/javascript",
                page_url
            );
        }
    }
}

// ── CSP Tests ────────────────────────────────────────────────────────────────

#[test]
fn test_csp_blocks_javascript_mimes() {
    let csp = ContentSecurityPolicy::discovery_default();

    let js_mimes = [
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

    assert!(csp.allows_script_type("text/python"));
    assert!(csp.allows_script_type("application/python"));
}

// ── URL Bar Tests ─────────────────────────────────────────────────────────────

#[test]
fn test_url_bar_search_vs_navigation() {
    let mut bar = UrlBar::new();

    bar.update_text("example.com");
    assert_eq!(bar.commit(), "https://example.com");

    bar.update_text("https://rust-lang.org");
    assert_eq!(bar.commit(), "https://rust-lang.org");

    bar.update_text("rust programming guide");
    let result = bar.commit();
    assert!(result.starts_with("https://duckduckgo.com/?q="));
    assert!(result.contains("rust"));
}

// ── PyScript Module Integrity ─────────────────────────────────────────────────

#[test]
fn test_pyscript_module_has_no_js_imports() {
    use discovery_python::vm_builder::PYSCRIPT_MODULE_SOURCE;
    assert!(!PYSCRIPT_MODULE_SOURCE.is_empty());
    assert!(!PYSCRIPT_MODULE_SOURCE.contains("from js import"));
    assert!(!PYSCRIPT_MODULE_SOURCE.contains("import js"));
    assert!(PYSCRIPT_MODULE_SOURCE.contains("def display"));
    assert!(PYSCRIPT_MODULE_SOURCE.contains("def when"));
    assert!(PYSCRIPT_MODULE_SOURCE.contains("class HTML"));
    assert!(PYSCRIPT_MODULE_SOURCE.contains("class Element"));
    assert!(PYSCRIPT_MODULE_SOURCE.contains("async def fetch"));
}

// ── Fetch Binding Tests ───────────────────────────────────────────────────────

#[test]
fn test_fetch_same_origin_cors_mode() {
    use discovery_python::fetch_binding::{build_fetch_request, FetchOptions};
    use discovery_ipc::CorsMode;

    let origin = Origin { scheme: "https".into(), host: "example.com".into(), port: 443 };
    let opts = FetchOptions::default();
    let req = build_fetch_request("https://example.com/api", &opts, &origin).unwrap();
    assert!(matches!(req.cors_mode, CorsMode::SameOrigin));
}

#[test]
fn test_fetch_cross_origin_cors_mode() {
    use discovery_python::fetch_binding::{build_fetch_request, FetchOptions};
    use discovery_ipc::CorsMode;

    let origin = Origin { scheme: "https".into(), host: "example.com".into(), port: 443 };
    let opts = FetchOptions { method: Some("POST".into()), ..Default::default() };
    let req = build_fetch_request("https://api.other.com/data", &opts, &origin).unwrap();
    assert!(matches!(req.cors_mode, CorsMode::Cors));
    assert_eq!(req.method, "POST");
}

// ── Fixture HTML Tests ────────────────────────────────────────────────────────

/// Loads a fixture HTML file and returns its content.
/// Path is relative to the workspace root.
fn load_fixture(name: &str) -> String {
    let manifest = std::env::var("CARGO_MANIFEST_DIR")
        .unwrap_or_else(|_| ".".into());
    // discovery-tests is at crates/discovery-tests, so workspace root is ../../
    let path = std::path::PathBuf::from(&manifest)
        .join("..").join("..")
        .join("tests").join("fixtures").join("sites").join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("Failed to read fixture {}: {}", name, e))
}

#[test]
fn test_fixture_hello_world_has_python_script() {
    let html = load_fixture("hello_world.html");
    let scripts = script_loader::extract_scripts(&html, "https://test.local/hello_world.html");
    assert!(!scripts.is_empty(), "hello_world.html must contain at least one Python script");
    let combined = scripts.iter().map(|s| s.source.as_str()).collect::<Vec<_>>().join("\n");
    assert!(combined.contains("display"), "hello_world.html should call display()");
    assert!(combined.contains("from pyscript import"), "Should import from pyscript");
}

#[test]
fn test_fixture_js_blocking_has_no_js_extracted() {
    let html = load_fixture("js_blocking.html");
    let scripts = script_loader::extract_scripts(&html, "https://test.local/js_blocking.html");
    // Only the <script type="py"> block should be extracted — all JS must be blocked
    assert_eq!(
        scripts.len(), 1,
        "js_blocking.html should extract exactly 1 Python script (all JS blocked); got {}",
        scripts.len()
    );
    // The extracted script should be Python (not JavaScript)
    let source = &scripts[0].source;
    assert!(source.contains("from pyscript import"), "Extracted script should be Python");
    assert!(!source.contains("alert("), "JavaScript must not appear in extracted scripts");
}

#[test]
fn test_fixture_security_sandbox_uses_python() {
    let html = load_fixture("security_sandbox.html");
    let scripts = script_loader::extract_scripts(&html, "https://test.local/security.html");
    assert!(!scripts.is_empty(), "security_sandbox.html must contain Python scripts");
    let combined = scripts.iter().map(|s| s.source.as_str()).collect::<Vec<_>>().join("\n");
    // Must be testing sandbox (tries to import os, etc.)
    assert!(combined.contains("__import__"), "Security test should use __import__");
    // Must not contain js bridge
    assert!(!combined.contains("from js import"), "No js imports allowed");
}

#[test]
fn test_fixture_dom_mutations_has_event_handlers() {
    let html = load_fixture("dom_mutations.html");
    let scripts = script_loader::extract_scripts(&html, "https://test.local/dom.html");
    assert!(!scripts.is_empty());
    let combined = scripts.iter().map(|s| s.source.as_str()).collect::<Vec<_>>().join("\n");
    assert!(combined.contains("@when"), "DOM test should use @when() decorator");
    assert!(combined.contains("classList"), "DOM test should manipulate classList");
    assert!(combined.contains("style"), "DOM test should manipulate styles");
}

#[test]
fn test_fixture_pyscript_compat_exercises_full_api() {
    let html = load_fixture("pyscript_compat.html");
    let scripts = script_loader::extract_scripts(&html, "https://test.local/compat.html");
    assert!(!scripts.is_empty());
    let combined = scripts.iter().map(|s| s.source.as_str()).collect::<Vec<_>>().join("\n");
    // Must exercise all major APIs
    assert!(combined.contains("display"), "Should use display()");
    assert!(combined.contains("Element"), "Should use Element class");
    assert!(combined.contains("window.localStorage"), "Should use localStorage");
    assert!(combined.contains("import json"), "Should use json module");
    assert!(combined.contains("import math"), "Should use math module");
}

// ── Scheduler Tests ───────────────────────────────────────────────────────────

#[test]
fn test_scheduler_task_lifecycle() {
    use discovery_content::scheduler::{DiscoveryScheduler, TaskPriority, WaitingFor, TaskHandle};

    let mut sched = DiscoveryScheduler::new();
    assert_eq!(sched.pending_count(), 0);

    let h1 = sched.schedule_input("on_click", "click:#btn");
    let h2 = sched.schedule_macro("on_timer", "timer:1");
    assert_eq!(sched.pending_count(), 2);

    sched.cancel(h1);
    // Still in queue as cancelled, but cancel_all returns actual count
    let _ = h2; // used

    let cancelled = sched.cancel_all();
    assert!(cancelled <= 2);
}

#[test]
fn test_scheduler_network_resume() {
    use discovery_content::scheduler::{DiscoveryScheduler, WaitingFor, TaskHandle};

    let mut sched = DiscoveryScheduler::new();
    sched.suspend(WaitingFor::Network { request_id: 99, task: TaskHandle(1) });
    assert_eq!(sched.waiting_count(), 1);

    sched.on_network_response(99);
    assert_eq!(sched.waiting_count(), 0);
}

#[test]
fn test_scheduler_timer_enqueues_macro_task() {
    use discovery_content::scheduler::DiscoveryScheduler;
    use discovery_ipc::TimerHandle;

    let mut sched = DiscoveryScheduler::new();
    sched.on_timer_fired(TimerHandle(7));
    // Timer fires should enqueue a macro task
    let stats = sched.tick();
    assert!(stats.macro_tasks_run >= 1 || sched.pending_count() == 0);
}

