//! `navigator` global — userAgent, language, platform, onLine.

/// The `navigator` global object exposed to page scripts.
#[derive(Debug, Clone)]
pub struct NavigatorGlobal {
    pub user_agent: String,
    pub language: String,
    pub languages: Vec<String>,
    pub platform: String,
    pub online: bool,
    pub cookie_enabled: bool,
    pub do_not_track: Option<String>,
}

impl NavigatorGlobal {
    pub fn new() -> Self {
        Self {
            user_agent: format!(
                "Discovery/{} (Rust; Servo; PyScript)",
                env!("CARGO_PKG_VERSION")
            ),
            language: "en-US".into(),
            languages: vec!["en-US".into(), "en".into()],
            platform: std::env::consts::OS.to_string(),
            online: true,
            cookie_enabled: true,
            do_not_track: Some("1".into()),
        }
    }
}

impl Default for NavigatorGlobal {
    fn default() -> Self {
        Self::new()
    }
}
