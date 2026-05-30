//! # Discovery Browser — Main Entry Point
//!
//! ```text
//! ╔══════════════════════════════════════════════════════╗
//! ║           DISCOVERY BROWSER v1.0.0-alpha             ║
//! ║   The First Production Browser Without JavaScript    ║
//! ║                                                      ║
//! ║   Engine:     Servo (SpiderMonkey excised)           ║
//! ║   Script VM:  RustPython (compiled-in, zero CPython) ║
//! ║   Web Model:  PyScript                               ║
//! ║   Core Lang:  Rust — 100%                            ║
//! ║   TLS:        rustls (no OpenSSL)                    ║
//! ║                                                      ║
//! ║   There is no JavaScript.                            ║
//! ║   There is no `js` module.                           ║
//! ║   There is no Pyodide.                               ║
//! ║   There is no CPython.                               ║
//! ║                                                      ║
//! ║   The globals are Rust objects.                      ║
//! ║   Always have been.                                  ║
//! ╚══════════════════════════════════════════════════════╝
//! ```
//!
//! ## winit 0.30 Event Model
//!
//! winit 0.30 replaced the closure-based `EventLoop::run` with the
//! `ApplicationHandler` trait. Discovery implements this trait on
//! `BrowserEventLoop`, which owns `BrowserApp` and the `wgpu` surface.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use clap::Parser;
use discovery_browser::app::BrowserApp;
use discovery_error::DiscoveryError;
use std::path::PathBuf;
use std::sync::Arc;

use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

// ── CLI ─────────────────────────────────────────────────────────────────────

/// Discovery Browser — The Python-First Browser
#[derive(Parser, Debug)]
#[command(
    name = "discovery",
    version,
    about = "Discovery Browser — The Python-First Browser"
)]
struct CliArgs {
    /// URL to open on startup.
    #[arg(short, long, default_value = "discovery://newtab")]
    url: String,

    /// Path to user data directory.
    #[arg(long)]
    data_dir: Option<PathBuf>,

    /// Enable verbose logging.
    #[arg(short, long)]
    verbose: bool,

    /// Run in headless mode (no window, exits after one tick).
    #[arg(long)]
    headless: bool,

    /// Disable GPU acceleration (use wgpu software backend).
    #[arg(long)]
    no_gpu: bool,
}

// ── Application handler (winit 0.30) ────────────────────────────────────────

/// The winit `ApplicationHandler` that drives the Discovery browser event loop.
///
/// winit 0.30 requires implementing this trait rather than passing a closure.
/// Discovery's handler owns `BrowserApp` (all subsystems) and the `wgpu` render
/// surface. The GPU surface is created lazily in `resumed()` because on some
/// platforms (Android, Wayland) a valid window handle is not available until
/// that callback fires.
struct BrowserEventLoop {
    /// The browser application — tabs, session, bookmarks, navigation.
    app: BrowserApp,
    /// The native window handle. `None` before `resumed()` fires.
    window: Option<Arc<Window>>,
    /// The wgpu rendering surface. `None` before `resumed()` fires.
    surface: Option<wgpu::Surface<'static>>,
    /// The wgpu device used for GPU rendering.
    device: Option<wgpu::Device>,
    /// The wgpu command queue.
    queue: Option<wgpu::Queue>,
    /// Surface configuration (format, size).
    surface_config: Option<wgpu::SurfaceConfiguration>,
    /// Whether to prefer software rendering.
    no_gpu: bool,
    /// Initial URL to navigate to after startup.
    initial_url: String,
}

impl BrowserEventLoop {
    fn new(app: BrowserApp, no_gpu: bool, initial_url: String) -> Self {
        Self {
            app,
            window: None,
            surface: None,
            device: None,
            queue: None,
            surface_config: None,
            no_gpu,
            initial_url,
        }
    }

    /// Initialize wgpu for the given window. Called from `resumed()`.
    fn init_gpu(&mut self, window: Arc<Window>) {
        // wgpu instance — Vulkan / Metal / DX12 via the default backends
        let backends = if self.no_gpu {
            wgpu::Backends::GL // software fallback
        } else {
            wgpu::Backends::all()
        };

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            dx12_shader_compiler: Default::default(),
            flags: wgpu::InstanceFlags::default(),
            gles_minor_version: wgpu::Gles3MinorVersion::default(),
        });

        // SAFETY: The surface borrows from the window. We hold `Arc<Window>` so
        // the window outlives the surface. This is the idiomatic wgpu 22 pattern
        // with `Surface<'static>` + `Arc<Window>`.
        let surface = match instance.create_surface(Arc::clone(&window)) {
            Ok(s) => s,
            Err(e) => {
                tracing::error!("Failed to create wgpu surface: {}", e);
                return;
            }
        };

        // Request an adapter (GPU).
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: self.no_gpu,
            }));

        let adapter = match adapter {
            Some(a) => a,
            None => {
                tracing::error!("No wgpu adapter found — GPU rendering unavailable");
                return;
            }
        };

        // Request a device.
        let (device, queue) =
            match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("Discovery GPU Device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::default(),
            }, None))
            {
                Ok(dq) => dq,
                Err(e) => {
                    tracing::error!("Failed to acquire wgpu device: {}", e);
                    return;
                }
            };

        // Configure the surface.
        let size = window.inner_size();
        let surface_caps = surface.get_capabilities(&adapter);
        let format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        tracing::info!(
            "wgpu surface configured: {}×{} {:?} ({})",
            config.width,
            config.height,
            config.format,
            adapter.get_info().name
        );

        self.surface = Some(surface);
        self.device = Some(device);
        self.queue = Some(queue);
        self.surface_config = Some(config);
        self.window = Some(window);
    }

    /// Render one frame — clears the surface with Discovery's brand colour.
    fn render_frame(&self) {
        let (Some(surface), Some(device), Some(queue)) =
            (&self.surface, &self.device, &self.queue)
        else {
            return;
        };

        let output = match surface.get_current_texture() {
            Ok(t) => t,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                // Reconfigure on the next resize event.
                return;
            }
            Err(e) => {
                tracing::warn!("Surface error: {}", e);
                return;
            }
        };

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Discovery Frame Encoder"),
            });

        // Clear pass — Discovery deep-space indigo background.
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Discovery Clear Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.067,
                            g: 0.071,
                            b: 0.122,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
        }

        queue.submit(std::iter::once(encoder.finish()));
        output.present();
    }
}

impl ApplicationHandler for BrowserEventLoop {
    /// Called when the event loop resumes (app launch, or resume from background).
    ///
    /// This is where we create the native window and initialise wgpu, because on
    /// some platforms a valid surface handle doesn't exist until this point.
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return; // Already initialized — ignore duplicate resumed events.
        }

        let attrs = Window::default_attributes()
            .with_title("Discovery")
            .with_inner_size(winit::dpi::LogicalSize::new(1280_u32, 720_u32))
            .with_min_inner_size(winit::dpi::LogicalSize::new(640_u32, 480_u32));

        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                tracing::error!("Failed to create window: {}", e);
                event_loop.exit();
                return;
            }
        };

        self.init_gpu(Arc::clone(&window));

        // Navigate to the initial URL if one was provided.
        if self.initial_url != "discovery://newtab" {
            self.app.tabs.create_tab(&self.initial_url.clone());
        }

        tracing::info!("Discovery window created");
    }

    /// Called for every event on our window.
    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            // ── Close ────────────────────────────────────────────────────────
            WindowEvent::CloseRequested => {
                tracing::info!("Close requested — shutting down");
                self.app.shutdown();
                event_loop.exit();
            }

            // ── Resize ───────────────────────────────────────────────────────
            WindowEvent::Resized(new_size) => {
                if new_size.width == 0 || new_size.height == 0 {
                    return;
                }
                if let (Some(surface), Some(device), Some(cfg)) = (
                    &self.surface,
                    &self.device,
                    &mut self.surface_config,
                ) {
                    cfg.width = new_size.width;
                    cfg.height = new_size.height;
                    surface.configure(device, cfg);
                    tracing::debug!(
                        "Surface resized: {}×{}",
                        new_size.width,
                        new_size.height
                    );
                }
            }

            // ── Redraw ───────────────────────────────────────────────────────
            WindowEvent::RedrawRequested => {
                self.render_frame();
            }

            // ── Keyboard ─────────────────────────────────────────────────────
            WindowEvent::KeyboardInput { event: key_event, .. } => {
                use winit::keyboard::{KeyCode, PhysicalKey};
                if key_event.state == winit::event::ElementState::Pressed {
                    match key_event.physical_key {
                        PhysicalKey::Code(KeyCode::F12) => {
                            tracing::info!("F12 — DevTools toggled");
                        }
                        PhysicalKey::Code(KeyCode::F5) => {
                            tracing::info!("F5 — Reload");
                        }
                        PhysicalKey::Code(KeyCode::Escape) => {
                            tracing::debug!("Escape pressed");
                        }
                        _ => {}
                    }
                }
            }

            _ => {}
        }
    }

    /// Called once per event loop iteration after all pending events are processed.
    ///
    /// This drives the browser application tick (IPC dispatch, timer firing, etc.)
    /// and requests a redraw each frame.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        match self.app.tick() {
            Ok(true) => {
                // Still running — request the next frame.
                if let Some(ref w) = self.window {
                    w.request_redraw();
                }
            }
            Ok(false) => {
                // BrowserApp signalled shutdown.
                event_loop.exit();
            }
            Err(e) => {
                tracing::error!("BrowserApp tick error: {}", e);
                event_loop.exit();
            }
        }
    }
}

// ── Entry point ──────────────────────────────────────────────────────────────

fn main() {
    let args = CliArgs::parse();

    let log_level = if args.verbose {
        tracing::Level::DEBUG
    } else {
        tracing::Level::INFO
    };

    tracing_subscriber::fmt()
        .with_max_level(log_level)
        .with_target(false)
        .with_thread_ids(true)
        .init();

    tracing::info!("Discovery Browser v{}", env!("CARGO_PKG_VERSION"));
    tracing::info!("  Engine:   Servo (SpiderMonkey excised)");
    tracing::info!("  Script:   RustPython (compiled-in, zero CPython)");
    tracing::info!("  Web API:  PyScript");
    tracing::info!("  TLS:      rustls");

    let data_dir = args.data_dir.unwrap_or_else(|| {
        directories::ProjectDirs::from("dev", "discovery", "Discovery Browser")
            .map(|d| d.data_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".discovery"))
    });

    tracing::info!("Data directory: {}", data_dir.display());

    if let Err(e) = run(data_dir, &args) {
        tracing::error!("Fatal error: {}", e);
        std::process::exit(1);
    }

    tracing::info!("Discovery Browser exited cleanly");
}

fn run(data_dir: PathBuf, args: &CliArgs) -> Result<(), DiscoveryError> {
    let mut app = BrowserApp::new(data_dir)?;
    app.start()?;

    // ── Headless mode ────────────────────────────────────────────────────────
    if args.headless {
        tracing::info!("Headless mode — running one tick then exiting");
        if args.url != "discovery://newtab" {
            app.tabs.create_tab(&args.url);
        }
        app.tick()?;
        app.shutdown();
        return Ok(());
    }

    // ── Windowed mode — winit 0.30 ApplicationHandler event loop ────────────
    let event_loop = EventLoop::new().map_err(|e| {
        DiscoveryError::Ui(discovery_error::UiError::WindowCreation {
            reason: e.to_string(),
        })
    })?;

    // Poll rather than wait so `about_to_wait` fires continuously,
    // giving us a smooth render loop.
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut handler =
        BrowserEventLoop::new(app, args.no_gpu, args.url.clone());

    event_loop.run_app(&mut handler).map_err(|e| {
        DiscoveryError::Ui(discovery_error::UiError::WindowCreation {
            reason: e.to_string(),
        })
    })?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_parse() {
        let args = CliArgs::parse_from(&["discovery", "--url", "https://example.com"]);
        assert_eq!(args.url, "https://example.com");
    }

    #[test]
    fn test_cli_defaults() {
        let args = CliArgs::parse_from(&["discovery"]);
        assert_eq!(args.url, "discovery://newtab");
        assert!(!args.verbose);
        assert!(!args.headless);
    }
}
