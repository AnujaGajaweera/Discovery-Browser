//! Toolbar — back, forward, reload, home buttons, and bookmarks bar.

/// Toolbar button state.
#[derive(Debug, Clone, Copy)]
pub enum ToolbarButton {
    Back,
    Forward,
    Reload,
    Stop,
    Home,
    Bookmarks,
    Downloads,
    Settings,
    DevTools,
}

/// Toolbar widget state.
pub struct Toolbar {
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_loading: bool,
    pub show_bookmarks_bar: bool,
}

impl Toolbar {
    pub fn new() -> Self {
        Self {
            can_go_back: false,
            can_go_forward: false,
            is_loading: false,
            show_bookmarks_bar: true,
        }
    }

    /// Update toolbar state based on current navigation.
    pub fn update_navigation(&mut self, can_back: bool, can_fwd: bool, loading: bool) {
        self.can_go_back = can_back;
        self.can_go_forward = can_fwd;
        self.is_loading = loading;
    }

    /// Handle a toolbar button click.
    pub fn handle_click(&self, button: ToolbarButton) -> ToolbarAction {
        match button {
            ToolbarButton::Back if self.can_go_back => ToolbarAction::GoBack,
            ToolbarButton::Forward if self.can_go_forward => ToolbarAction::GoForward,
            ToolbarButton::Reload if !self.is_loading => ToolbarAction::Reload,
            ToolbarButton::Stop if self.is_loading => ToolbarAction::Stop,
            ToolbarButton::Home => ToolbarAction::Navigate("discovery://newtab".into()),
            ToolbarButton::DevTools => ToolbarAction::ToggleDevTools,
            ToolbarButton::Settings => ToolbarAction::Navigate("discovery://settings".into()),
            ToolbarButton::Downloads => ToolbarAction::Navigate("discovery://downloads".into()),
            ToolbarButton::Bookmarks => ToolbarAction::ToggleBookmarksBar,
            _ => ToolbarAction::None,
        }
    }
}

impl Default for Toolbar {
    fn default() -> Self {
        Self::new()
    }
}

/// Action to take after a toolbar click.
#[derive(Debug, Clone)]
pub enum ToolbarAction {
    None,
    GoBack,
    GoForward,
    Reload,
    Stop,
    Navigate(String),
    ToggleDevTools,
    ToggleBookmarksBar,
}
