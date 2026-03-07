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
//! ║   The globals are Rust objects.                       ║
//! ║   Always have been.                                  ║
//! ╚══════════════════════════════════════════════════════╝
//! ```

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use clap::Parser;
use discovery_browser::app::BrowserApp;
use discovery_error::DiscoveryError;
use std::path::PathBuf;

/// Discovery Browser — The Python-First Browser
#[derive(Parser, Debug)]
#[command(name = "discovery", version, about = "Discovery Browser — The Python-First Browser")]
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

    /// Run in headless mode (no window).
    #[arg(long)]
    headless: bool,

    /// Disable GPU acceleration.
    #[arg(long)]
    no_gpu: bool,
}

fn main() {
    // Parse CLI arguments
    let args = CliArgs::parse();

    // Initialize tracing/logging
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
    tracing::info!("  Script:   RustPython (compiled-in)");
    tracing::info!("  Web API:  PyScript");
    tracing::info!("  TLS:      rustls");

    // Determine data directory
    let data_dir = args.data_dir.unwrap_or_else(|| {
        directories::ProjectDirs::from("dev", "discovery", "Discovery Browser")
            .map(|dirs| dirs.data_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".discovery"))
    });

    tracing::info!("Data directory: {}", data_dir.display());

    // Create data directory if needed
    if let Err(e) = std::fs::create_dir_all(&data_dir) {
        tracing::error!("Failed to create data directory: {}", e);
        std::process::exit(1);
    }

    // Build and start the browser application
    match run_browser(data_dir, &args) {
        Ok(()) => {
            tracing::info!("Discovery Browser exited cleanly");
        }
        Err(e) => {
            tracing::error!("Discovery Browser fatal error: {}", e);
            std::process::exit(1);
        }
    }
}

fn run_browser(data_dir: PathBuf, args: &CliArgs) -> Result<(), DiscoveryError> {
    // Create browser application
    let mut app = BrowserApp::new(data_dir)?;

    // Start the browser
    app.start()?;

    // If a specific URL was requested, navigate to it
    if args.url != "discovery://newtab" {
        app.tabs.create_tab(&args.url);
    }

    if args.headless {
        tracing::info!("Running in headless mode — no window will be created");
        // In headless mode, just process one tick and exit
        app.tick()?;
        app.shutdown();
        return Ok(());
    }

    // ── Main Event Loop ─────────────────────────────────────────────────
    //
    // In production with winit + wgpu:
    //
    // let event_loop = winit::event_loop::EventLoop::new();
    // let window = winit::window::WindowBuilder::new()
    //     .with_title("Discovery")
    //     .with_inner_size(winit::dpi::LogicalSize::new(1280, 720))
    //     .build(&event_loop)?;
    //
    // event_loop.run(move |event, _, control_flow| {
    //     match event {
    //         Event::WindowEvent { event, .. } => {
    //             ui.handle_event(&event);
    //             app.tick().ok();
    //         }
    //         Event::MainEventsCleared => {
    //             window.request_redraw();
    //         }
    //         Event::RedrawRequested(_) => {
    //             ui.render(&mut app);
    //         }
    //         _ => {}
    //     }
    // });

    tracing::info!("Event loop placeholder — install winit/wgpu for full UI");

    // Placeholder: run a brief loop
    for _ in 0..10 {
        if !app.tick()? {
            break;
        }
    }

    app.shutdown();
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
