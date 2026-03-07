//! Per-page WebRender surface and rendering pipeline management.

/// Manages the per-page WebRender rendering surface.
pub struct RenderPipeline {
    /// Web page viewport width.
    width: u32,
    /// Web page viewport height.
    height: u32,
    /// Whether the pipeline is active.
    active: bool,
    /// Number of frames rendered.
    frame_count: u64,
}

impl RenderPipeline {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            active: false,
            frame_count: 0,
        }
    }

    /// Initialize the rendering pipeline.
    pub fn initialize(&mut self) {
        self.active = true;
        tracing::info!(
            "Render pipeline initialized: {}x{}", self.width, self.height
        );
    }

    /// Request a repaint after DOM mutations.
    pub fn invalidate(&mut self) {
        if self.active {
            tracing::debug!("Render pipeline: layout invalidated, repaint queued");
        }
    }

    /// Resize the rendering surface.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        if self.active {
            self.invalidate();
        }
    }

    /// Composite one frame.
    pub fn composite_frame(&mut self) {
        if self.active {
            self.frame_count += 1;
        }
    }

    /// Shut down the pipeline.
    pub fn shutdown(&mut self) {
        self.active = false;
        tracing::info!(
            "Render pipeline shutdown after {} frames",
            self.frame_count
        );
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }
}
