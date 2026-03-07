//! URL bar — address input with autocomplete, security indicators, and search.

/// URL bar state.
pub struct UrlBar {
    pub text: String,
    pub is_editing: bool,
    pub selection_start: usize,
    pub selection_end: usize,
    pub is_secure: bool,
    pub is_internal: bool,
    pub autocomplete_suggestions: Vec<AutocompleteSuggestion>,
    pub show_autocomplete: bool,
}

/// An autocomplete suggestion for the URL bar.
#[derive(Debug, Clone)]
pub struct AutocompleteSuggestion {
    pub text: String,
    pub url: String,
    pub source: SuggestionSource,
}

#[derive(Debug, Clone, Copy)]
pub enum SuggestionSource {
    History,
    Bookmark,
    SearchEngine,
}

impl UrlBar {
    pub fn new() -> Self {
        Self {
            text: String::new(),
            is_editing: false,
            selection_start: 0,
            selection_end: 0,
            is_secure: false,
            is_internal: false,
            autocomplete_suggestions: Vec::new(),
            show_autocomplete: false,
        }
    }

    /// Set the URL bar content (called on navigation).
    pub fn set_url(&mut self, url: &str) {
        self.text = url.to_string();
        self.is_secure = url.starts_with("https://");
        self.is_internal = url.starts_with("discovery://");
        self.is_editing = false;
        self.show_autocomplete = false;
    }

    /// Begin editing the URL bar.
    pub fn begin_edit(&mut self) {
        self.is_editing = true;
        self.selection_start = 0;
        self.selection_end = self.text.len();
    }

    /// Commit the current text (user pressed Enter).
    pub fn commit(&mut self) -> String {
        self.is_editing = false;
        self.show_autocomplete = false;

        let input = self.text.trim().to_string();

        // If it looks like a URL, use it directly
        if input.contains("://") || input.contains('.') {
            if input.contains("://") {
                input
            } else {
                format!("https://{}", input)
            }
        } else {
            // It's a search query
            format!("https://duckduckgo.com/?q={}", urlencoding_simple(&input))
        }
    }

    /// Update text (called on each keystroke).
    pub fn update_text(&mut self, text: &str) {
        self.text = text.to_string();
        self.show_autocomplete = !text.is_empty();
    }
}

impl Default for UrlBar {
    fn default() -> Self {
        Self::new()
    }
}

/// Simple percent-encoding for search queries.
fn urlencoding_simple(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.' | '~' => c.to_string(),
            ' ' => "+".to_string(),
            _ => format!("%{:02X}", c as u32),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_url_commit_search() {
        let mut bar = UrlBar::new();
        bar.update_text("rust programming");
        let url = bar.commit();
        assert!(url.starts_with("https://duckduckgo.com/?q="));
    }

    #[test]
    fn test_url_commit_direct() {
        let mut bar = UrlBar::new();
        bar.update_text("example.com");
        let url = bar.commit();
        assert_eq!(url, "https://example.com");
    }

    #[test]
    fn test_url_commit_full() {
        let mut bar = UrlBar::new();
        bar.update_text("https://example.com/path");
        let url = bar.commit();
        assert_eq!(url, "https://example.com/path");
    }

    #[test]
    fn test_set_url_security() {
        let mut bar = UrlBar::new();
        bar.set_url("https://secure.example.com");
        assert!(bar.is_secure);
        bar.set_url("http://insecure.example.com");
        assert!(!bar.is_secure);
    }
}
