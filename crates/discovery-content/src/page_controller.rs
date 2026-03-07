//! Page controller — orchestrates Servo + RustPython for one page.

use discovery_error::{DiscoveryError, Origin, PythonError};
use discovery_ipc::{BrowserToContent, ContentToBrowser, PageMetadata, TabId};
use discovery_python::runtime::TabPythonRuntime;
use discovery_python::vm_builder::{self, CapabilityGrant};
use discovery_servo::dom_bridge::DomBridge;
use discovery_servo::embedding::DiscoveryEmbedder;
use discovery_servo::pipeline::RenderPipeline;

/// Orchestrates the Servo rendering engine and RustPython VM for a single page.
pub struct PageController {
    /// Tab ID this controller manages.
    tab_id: TabId,
    /// The origin of the current page.
    origin: Origin,
    /// Python runtime for executing page scripts.
    python: Option<TabPythonRuntime>,
    /// Servo embedder for rendering.
    embedder: DiscoveryEmbedder,
    /// DOM bridge between Servo and RustPython.
    dom_bridge: DomBridge,
    /// Rendering pipeline.
    pipeline: RenderPipeline,
    /// Whether the page has finished initial load.
    loaded: bool,
    /// Current page URL.
    current_url: url::Url,
}

impl PageController {
    /// Create a new page controller for the given tab and origin.
    pub fn new(
        tab_id: TabId,
        origin: Origin,
        url: url::Url,
        viewport_width: u32,
        viewport_height: u32,
    ) -> Self {
        Self {
            tab_id,
            origin,
            python: None,
            embedder: DiscoveryEmbedder::new(viewport_width, viewport_height, 1.0),
            dom_bridge: DomBridge::new(),
            pipeline: RenderPipeline::new(viewport_width, viewport_height),
            loaded: false,
            current_url: url,
        }
    }

    /// Initialize the page controller: start Servo and RustPython VM.
    pub fn initialize(&mut self) -> Result<(), DiscoveryError> {
        tracing::info!(
            "PageController: initializing for tab {} at {}",
            self.tab_id.0,
            self.current_url
        );

        // Initialize Servo embedder
        self.embedder.initialize()?;

        // Initialize render pipeline
        self.pipeline.initialize();

        // Build the RustPython VM for this origin
        let grants = CapabilityGrant::default();
        let runtime = vm_builder::build_page_vm(&self.origin, &grants)?;
        self.python = Some(runtime);

        Ok(())
    }

    /// Execute a Python script from the page (inline or external).
    pub fn execute_script(
        &mut self,
        source: &str,
        filename: &str,
    ) -> Result<(), DiscoveryError> {
        let python = self.python.as_mut().ok_or_else(|| {
            DiscoveryError::Python(PythonError::VmInitFailed {
                reason: "VM not initialized".into(),
            })
        })?;

        python.execute_script(source, filename)?;

        // Apply any DOM mutations from script execution
        let mutations = self.dom_bridge.apply_mutations();
        if !mutations.is_empty() {
            self.pipeline.invalidate();
        }

        Ok(())
    }

    /// Handle a message from the Browser process.
    pub fn handle_message(
        &mut self,
        msg: BrowserToContent,
    ) -> Result<Option<ContentToBrowser>, DiscoveryError> {
        match msg {
            BrowserToContent::Navigate(nav) => {
                tracing::info!("PageController: navigating to {}", nav.url);
                self.navigate(nav.url)?;
                Ok(Some(ContentToBrowser::PageReady(PageMetadata {
                    url: self.current_url.clone(),
                    title: String::new(),
                    origin: self.origin.clone(),
                    content_type: "text/html".into(),
                    has_python_scripts: false,
                })))
            }
            BrowserToContent::FireEvent(event) => {
                tracing::debug!(
                    "PageController: dispatching {}",
                    event.event_type
                );
                if let Some(ref mut python) = self.python {
                    let selector = event.target_selector.as_deref().unwrap_or("*");
                    let _handlers = python.dispatch_event(&event.event_type, selector)?;
                }
                Ok(None)
            }
            BrowserToContent::ViewportResized(size) => {
                self.embedder.resize(size.width, size.height);
                self.pipeline.resize(size.width, size.height);
                Ok(None)
            }
            BrowserToContent::Shutdown => {
                self.shutdown();
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    /// Navigate to a new URL, destroying the old VM.
    fn navigate(&mut self, url: url::Url) -> Result<(), DiscoveryError> {
        // Destroy old VM
        if let Some(ref mut python) = self.python {
            python.destroy();
        }

        // Clear DOM bridge
        self.dom_bridge.clear();

        // Update state
        let new_origin = Origin::from_url(&url)?;
        self.current_url = url;
        self.origin = new_origin;
        self.loaded = false;

        // Build new VM for the new origin
        let grants = CapabilityGrant::default();
        let runtime = vm_builder::build_page_vm(&self.origin, &grants)?;
        self.python = Some(runtime);

        Ok(())
    }

    /// Mark the page as loaded.
    pub fn mark_loaded(&mut self) {
        self.loaded = true;
    }

    /// Shut down the page controller.
    pub fn shutdown(&mut self) {
        if let Some(ref mut python) = self.python {
            python.destroy();
        }
        self.python = None;
        self.dom_bridge.clear();
        self.pipeline.shutdown();
        self.embedder.shutdown();
        tracing::info!("PageController: shutdown for tab {}", self.tab_id.0);
    }

    /// Returns the current page URL.
    pub fn current_url(&self) -> &url::Url {
        &self.current_url
    }

    /// Returns the tab ID.
    pub fn tab_id(&self) -> TabId {
        self.tab_id
    }
}

impl Drop for PageController {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_page_controller_lifecycle() {
        let origin = Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        };
        let url = url::Url::parse("https://example.com/").unwrap();
        let mut ctrl = PageController::new(TabId(1), origin, url, 1280, 720);
        ctrl.initialize().unwrap();
        ctrl.shutdown();
    }
}
