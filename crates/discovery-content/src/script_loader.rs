//! Script loader — parses <script type="py"> and <py-script> tags from HTML.

use discovery_servo::script_intercept::{self, ScriptDisposition};

/// A discovered script in the page HTML.
#[derive(Debug, Clone)]
pub struct PageScript {
    pub source: String,
    pub filename: String,
    pub is_async: bool,
    pub line_number: usize,
}

/// Parse HTML content and extract all Python scripts.
///
/// Finds:
/// - `<script type="py">...</script>`
/// - `<script type="text/python">...</script>`
/// - `<script type="application/python">...</script>`
/// - `<py-script>...</py-script>` (custom element form)
///
/// Blocks and logs any JavaScript scripts.
pub fn extract_scripts(html: &str, page_url: &str) -> Vec<PageScript> {
    let mut scripts = Vec::new();
    let mut blocked_count = 0u32;

    // Simple tag-based extraction (in production, Servo's HTML parser
    // handles this — we provide the intercept callback)

    // Find <script type="py"> blocks
    let mut search_from = 0;
    while let Some(start) = html[search_from..].find("<script") {
        let abs_start = search_from + start;
        let tag_end = match html[abs_start..].find('>') {
            Some(pos) => abs_start + pos + 1,
            None => break,
        };

        let tag = &html[abs_start..tag_end];

        // Extract type attribute
        let script_type = extract_attribute(tag, "type");
        let src = extract_attribute(tag, "src");

        // Find closing </script>
        let close_tag = "</script>";
        let end = match html[tag_end..].find(close_tag) {
            Some(pos) => tag_end + pos,
            None => break,
        };

        let inline_text = &html[tag_end..end];
        let line_number = html[..abs_start].matches('\n').count() + 1;

        // Evaluate through the script intercept firewall
        let disposition = script_intercept::evaluate_script_element(
            script_type.as_deref(),
            Some(inline_text),
            src.as_deref(),
        );

        match disposition {
            ScriptDisposition::ExecutePython {
                source,
                filename,
                is_async,
            } => {
                let actual_source = if source.is_empty() {
                    inline_text.to_string()
                } else {
                    source
                };
                let actual_filename = if filename == "<inline>" {
                    format!("{}:line {}", page_url, line_number)
                } else {
                    filename
                };
                scripts.push(PageScript {
                    source: actual_source,
                    filename: actual_filename,
                    is_async,
                    line_number,
                });
            }
            ScriptDisposition::Blocked { reason } => {
                blocked_count += 1;
                tracing::warn!(
                    "Script blocked at line {}: {}",
                    line_number,
                    reason
                );
            }
        }

        search_from = end + close_tag.len();
    }

    // Also check for <webpy-script> elements (primary WebPy tag)
    let mut search_from = 0;
    while let Some(start) = html[search_from..].find("<webpy-script") {
        let abs_start = search_from + start;
        let tag_end = match html[abs_start..].find('>') {
            Some(pos) => abs_start + pos + 1,
            None => break,
        };

        let tag = &html[abs_start..tag_end];
        let src = extract_attribute(tag, "src");
        let close_tag = "</webpy-script>";
        let end = match html[tag_end..].find(close_tag) {
            Some(pos) => tag_end + pos,
            None => break,
        };

        let source = html[tag_end..end].to_string();
        let line_number = html[..abs_start].matches('\n').count() + 1;

        let (actual_source, actual_filename) = if source.trim().is_empty() {
            // External src= script
            let fname = src.unwrap_or_else(|| format!("{}:webpy:line {}", page_url, line_number));
            (String::new(), fname)
        } else {
            (source, format!("{}:webpy:line {}", page_url, line_number))
        };

        scripts.push(PageScript {
            source: actual_source,
            filename: actual_filename,
            is_async: false,
            line_number,
        });

        search_from = end + close_tag.len();
    }

    // Also check for <py-script> elements (legacy PyScript compat)
    let mut search_from = 0;
    while let Some(start) = html[search_from..].find("<py-script") {
        let abs_start = search_from + start;
        let tag_end = match html[abs_start..].find('>') {
            Some(pos) => abs_start + pos + 1,
            None => break,
        };

        let close_tag = "</py-script>";
        let end = match html[tag_end..].find(close_tag) {
            Some(pos) => tag_end + pos,
            None => break,
        };

        let source = html[tag_end..end].to_string();
        let line_number = html[..abs_start].matches('\n').count() + 1;

        scripts.push(PageScript {
            source,
            filename: format!("{}:pyscript:line {}", page_url, line_number),
            is_async: false,
            line_number,
        });

        search_from = end + close_tag.len();
    }

    if blocked_count > 0 {
        tracing::info!(
            "Script loader: {} Python scripts found, {} JavaScript scripts blocked",
            scripts.len(),
            blocked_count
        );
    }

    scripts
}

/// Extract an attribute value from an HTML tag string.
fn extract_attribute(tag: &str, attr: &str) -> Option<String> {
    let patterns = [
        format!("{}=\"", attr),
        format!("{}='", attr),
        format!("{}=", attr),
    ];

    for pattern in &patterns {
        if let Some(start) = tag.to_lowercase().find(&pattern.to_lowercase()) {
            let value_start = start + pattern.len();
            let quote = tag.as_bytes().get(value_start - 1).copied();

            let end = match quote {
                Some(b'"') => tag[value_start..].find('"'),
                Some(b'\'') => tag[value_start..].find('\''),
                _ => tag[value_start..].find(|c: char| c.is_whitespace() || c == '>'),
            };

            if let Some(end_pos) = end {
                return Some(tag[value_start..value_start + end_pos].to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_py_script() {
        let html = r#"<html><body>
<script type="py">
print("hello")
</script>
</body></html>"#;

        let scripts = extract_scripts(html, "https://example.com/");
        assert_eq!(scripts.len(), 1);
        assert!(scripts[0].source.contains("print"));
    }

    #[test]
    fn test_blocks_javascript() {
        let html = r#"<html><body>
<script type="text/javascript">alert('xss')</script>
<script type="py">print("safe")</script>
</body></html>"#;

        let scripts = extract_scripts(html, "https://example.com/");
        assert_eq!(scripts.len(), 1);
        assert!(scripts[0].source.contains("print"));
    }

    #[test]
    fn test_py_script_element() {
        let html = r#"<html><body>
<py-script>
x = 42
print(f"The answer is {x}")
</py-script>
</body></html>"#;

        let scripts = extract_scripts(html, "https://example.com/");
        assert_eq!(scripts.len(), 1);
        assert!(scripts[0].source.contains("x = 42"));
    }

    #[test]
    fn test_extract_attribute() {
        assert_eq!(
            extract_attribute(r#"<script type="py">"#, "type"),
            Some("py".into())
        );
        assert_eq!(
            extract_attribute(r#"<script type="text/python">"#, "type"),
            Some("text/python".into())
        );
    }
}
