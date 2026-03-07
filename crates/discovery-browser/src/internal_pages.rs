//! Internal discovery:// pages — newtab, settings, history, error, about.

/// Known internal page URLs.
pub const INTERNAL_NEWTAB: &str = "discovery://newtab";
pub const INTERNAL_SETTINGS: &str = "discovery://settings";
pub const INTERNAL_HISTORY: &str = "discovery://history";
pub const INTERNAL_BOOKMARKS: &str = "discovery://bookmarks";
pub const INTERNAL_DOWNLOADS: &str = "discovery://downloads";
pub const INTERNAL_ERROR: &str = "discovery://error";
pub const INTERNAL_ABOUT: &str = "discovery://about";
pub const INTERNAL_VERSION: &str = "discovery://version";

/// Check if a URL is an internal discovery:// page.
pub fn is_internal_url(url: &str) -> bool {
    url.starts_with("discovery://")
}

/// Render an internal page as HTML.
pub fn render_internal_page(url: &str) -> String {
    match url {
        INTERNAL_NEWTAB => render_newtab(),
        INTERNAL_ABOUT => render_about(),
        INTERNAL_VERSION => render_version(),
        INTERNAL_ERROR => render_error_page(None),
        _ => render_404(url),
    }
}

fn render_newtab() -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <title>New Tab — Discovery</title>
    <style>
        body {{
            font-family: 'Inter', system-ui, sans-serif;
            background: linear-gradient(135deg, #1a1a2e 0%, #16213e 50%, #0f3460 100%);
            color: #e0e0e0;
            display: flex; flex-direction: column; align-items: center;
            justify-content: center; height: 100vh; margin: 0;
        }}
        h1 {{ font-size: 48px; font-weight: 300; margin-bottom: 8px; }}
        .subtitle {{ color: #94a3b8; font-size: 16px; margin-bottom: 40px; }}
        .search-box {{
            width: 600px; padding: 16px 24px; font-size: 18px;
            border: 1px solid #334155; border-radius: 12px;
            background: rgba(255,255,255,0.05); color: #f1f5f9;
            outline: none; transition: border-color 0.2s;
        }}
        .search-box:focus {{ border-color: #3b82f6; }}
    </style>
</head>
<body>
    <h1>Discovery</h1>
    <p class="subtitle">The Python-First Browser</p>
    <input class="search-box" placeholder="Search or enter URL" id="search-input" autofocus>
    <script type="py">
from pyscript import document, when

@when("keydown", selector="#search-input")
def handle_search(event):
    if event.key == "Enter":
        query = document.querySelector("#search-input").value
        if "." in query or "://" in query:
            location.assign(query)
        else:
            location.assign(f"https://duckduckgo.com/?q={{query}}")
    </script>
</body>
</html>"#
    )
}

fn render_about() -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head><meta charset="utf-8"><title>About Discovery</title>
<style>
    body {{ font-family: 'Inter', system-ui, sans-serif; max-width: 800px;
           margin: 0 auto; padding: 40px; background: #0f172a; color: #e2e8f0; }}
    h1 {{ color: #60a5fa; }}
    .version {{ color: #94a3b8; }}
    .stack {{ background: #1e293b; padding: 24px; border-radius: 8px; margin: 24px 0; }}
    .stack dt {{ color: #60a5fa; font-weight: bold; }}
    .stack dd {{ color: #cbd5e1; margin: 0 0 16px 0; }}
</style>
</head>
<body>
    <h1>Discovery Browser</h1>
    <p class="version">Version {version}</p>
    <p>The first production browser built without JavaScript.</p>
    <div class="stack">
        <dl>
            <dt>Rendering Engine</dt><dd>Servo (SpiderMonkey excised)</dd>
            <dt>Scripting VM</dt><dd>RustPython (compiled-in, no CPython)</dd>
            <dt>Web Programming Model</dt><dd>PyScript</dd>
            <dt>Core Language</dt><dd>Rust — 100%</dd>
            <dt>TLS</dt><dd>rustls (no OpenSSL)</dd>
            <dt>Process Model</dt><dd>Multi-process, origin-isolated</dd>
        </dl>
    </div>
</body>
</html>"#,
        version = env!("CARGO_PKG_VERSION")
    )
}

fn render_version() -> String {
    format!(
        r#"<!DOCTYPE html>
<html><head><title>Discovery Version</title></head>
<body><pre>Discovery/{}</pre></body></html>"#,
        env!("CARGO_PKG_VERSION")
    )
}

/// Render an error page (shown when a content process crashes).
pub fn render_error_page(error: Option<&str>) -> String {
    let error_text = error.unwrap_or("An unexpected error occurred.");
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head><meta charset="utf-8"><title>Error — Discovery</title>
<style>
    body {{ font-family: system-ui; max-width: 600px; margin: 80px auto;
           text-align: center; background: #1e1e2e; color: #cdd6f4; }}
    h1 {{ color: #f38ba8; font-size: 24px; }}
    .error {{ background: #313244; padding: 16px; border-radius: 8px;
              margin: 24px 0; font-family: monospace; text-align: left;
              color: #f5c2e7; }}
    button {{ background: #89b4fa; color: #1e1e2e; border: none;
              padding: 12px 24px; border-radius: 8px; cursor: pointer;
              font-size: 16px; }}
</style>
</head>
<body>
    <h1>Something went wrong</h1>
    <div class="error">{error_text}</div>
    <script type="py">
from pyscript import when

@when("click", selector="#reload-btn")
def reload(event):
    location.reload()
    </script>
    <button id="reload-btn">Reload Page</button>
</body>
</html>"#
    )
}

fn render_404(url: &str) -> String {
    format!(
        r#"<!DOCTYPE html>
<html><head><title>Not Found</title>
<style>body {{ font-family: system-ui; text-align: center; padding: 80px;
         background: #1e1e2e; color: #cdd6f4; }}</style>
</head><body>
<h1>Page Not Found</h1>
<p>No internal page exists at <code>{}</code></p>
</body></html>"#,
        url
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_internal_url() {
        assert!(is_internal_url("discovery://newtab"));
        assert!(is_internal_url("discovery://about"));
        assert!(!is_internal_url("https://example.com"));
    }

    #[test]
    fn test_render_newtab() {
        let html = render_internal_page(INTERNAL_NEWTAB);
        assert!(html.contains("Discovery"));
        assert!(html.contains("script type=\"py\""));
        assert!(!html.contains("text/javascript"));
    }

    #[test]
    fn test_render_about() {
        let html = render_internal_page(INTERNAL_ABOUT);
        assert!(html.contains("PyScript"));
        assert!(html.contains("RustPython"));
        assert!(html.contains("Servo"));
    }

    #[test]
    fn test_error_page() {
        let html = render_error_page(Some("Crash!"));
        assert!(html.contains("Crash!"));
        assert!(html.contains("script type=\"py\""));
    }
}
