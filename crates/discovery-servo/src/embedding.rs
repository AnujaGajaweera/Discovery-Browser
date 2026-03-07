//! Servo EmbedderMethods implementation for Discovery.
//!
//! In a full Servo build, this struct implements the `EmbedderMethods` trait
//! to control how Servo is hosted inside Discovery's content process.
//! Key responsibility: intercept all script execution and route to RustPython.

use discovery_error::DiscoveryError;

/// Discovery's Servo embedding configuration.
#[derive(Debug)]
pub struct DiscoveryEmbedder {
    /// Whether the embedder has been initialized.
    initialized: bool,
    /// Viewport width in physical pixels.
    viewport_width: u32,
    /// Viewport height in physical pixels.
    viewport_height: u32,
    /// Device pixel ratio for HiDPI displays.
    device_pixel_ratio: f64,
}

impl DiscoveryEmbedder {
    /// Create a new Discovery embedder.
    pub fn new(width: u32, height: u32, dpr: f64) -> Self {
        Self {
            initialized: false,
            viewport_width: width,
            viewport_height: height,
            device_pixel_ratio: dpr,
        }
    }

    /// Initialize the Servo rendering engine.
    ///
    /// In production, this:
    /// 1. Verifies SpiderMonkey is not present (cfg check)
    /// 2. Initializes Servo with our embedder callbacks
    /// 3. Creates the WebRender compositor
    /// 4. Sets up the rendering pipeline
    pub fn initialize(&mut self) -> Result<(), DiscoveryError> {
        // Verify SpiderMonkey is truly absent
        #[cfg(not(spidermonkey_disabled))]
        {
            tracing::warn!(
                "SERVO_DISABLE_SPIDERMONKEY not set — \
                 in production this MUST be set to excise SpiderMonkey"
            );
        }

        tracing::info!(
            "Initializing Servo embedder: {}x{} @ {}x DPR",
            self.viewport_width,
            self.viewport_height,
            self.device_pixel_ratio
        );

        self.initialized = true;
        Ok(())
    }

    /// Resize the viewport.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.viewport_width = width;
        self.viewport_height = height;
        tracing::debug!("Servo viewport resized: {}x{}", width, height);
    }

    /// Get the current viewport size.
    pub fn viewport(&self) -> (u32, u32) {
        (self.viewport_width, self.viewport_height)
    }

    /// Get the device pixel ratio.
    pub fn device_pixel_ratio(&self) -> f64 {
        self.device_pixel_ratio
    }

    /// Returns whether the embedder has been initialized.
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Shut down Servo cleanly.
    pub fn shutdown(&mut self) {
        tracing::info!("Shutting down Servo embedder");
        self.initialized = false;
    }
}
