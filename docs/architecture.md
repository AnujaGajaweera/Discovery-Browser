# Discovery Browser Architecture

## Overview

Discovery is a multi-process desktop web browser built entirely in Rust. Its defining feature: **JavaScript does not exist**. Python, via PyScript + RustPython, is the sole page scripting language.

## Process Model

```
┌─────────────────────────────────────────────────────┐
│                  Browser Process                     │
│  (Trusted, Privileged, Singleton)                    │
│                                                     │
│  ┌──────────┐ ┌──────────┐ ┌──────────┐            │
│  │ Network  │ │ Storage  │ │ Security │            │
│  │ Layer    │ │ Layer    │ │ Layer    │            │
│  └──────────┘ └──────────┘ └──────────┘            │
│  ┌──────────┐ ┌──────────┐ ┌──────────┐            │
│  │ Tab Mgr  │ │ Session  │ │ UI Shell │            │
│  └──────────┘ └──────────┘ └──────────┘            │
└──────────────┬────────────┬────────────┬────────────┘
               │  IPC       │   IPC      │   IPC
        ┌──────▼──────┐ ┌──▼──────┐ ┌───▼─────┐
        │  Content #1 │ │Content#2│ │Content#3│
        │  (origin A) │ │(orig B) │ │(orig C) │
        │             │ │         │ │         │
        │ Servo+Py VM │ │Servo+Py │ │Servo+Py │
        │             │ │  VM     │ │  VM     │
        └─────────────┘ └─────────┘ └─────────┘
          Sandboxed       Sandboxed    Sandboxed
```

### Browser Process
- **Owns all I/O**: Network sockets, filesystem, SQLite databases
- **Manages tabs**: Spawn, monitor, kill, recover content processes
- **Renders UI**: Tab bar, URL bar, toolbar, DevTools via wgpu/winit
- **Routes IPC**: All content process requests for network/storage go through here
- **Survives crashes**: Any content process death shows an error page; others are unaffected

### Content Processes
- **One per origin**: `https://a.com` and `https://b.com` run in separate processes
- **Zero I/O**: No socket access, no filesystem access (seccomp + Landlock enforced)
- **Runs Servo**: Renders HTML/CSS into a WebRender surface
- **Runs RustPython**: Executes `<script type="py">` and `<py-script>` tags
- **Communicates only via IPC**: Typed messages (`BrowserToContent` / `ContentToBrowser`)

## Crate Dependency Graph

```
discovery-main
├── discovery-browser
│   ├── discovery-network
│   │   ├── discovery-error
│   │   └── discovery-ipc
│   ├── discovery-storage
│   │   └── discovery-error
│   ├── discovery-security
│   │   ├── discovery-error
│   │   └── discovery-ipc
│   └── discovery-ipc
├── discovery-ui
│   └── discovery-browser
└── (spawns)
    └── discovery-content
        ├── discovery-python
        │   ├── discovery-error
        │   └── discovery-ipc
        ├── discovery-servo
        │   ├── discovery-python
        │   └── discovery-ipc
        └── discovery-security
```

## Script Lifecycle

```
1. User navigates to https://example.com
2. Browser process fetches HTML via discovery-network
3. Browser process spawns content process for origin https://example.com
4. Content process receives HTML via IPC
5. Servo parses HTML, encounters <script type="py">
6. script_intercept.rs confirms type="py" → route to RustPython
7. vm_builder creates origin-isolated RustPython VM
8. Frozen pyscript module is injected (display, when, fetch, HTML, Element)
9. Globals are injected (document, window, console, location, history, navigator)
10. Python script executes in the sandboxed VM
11. DOM mutations are batched and applied to Servo
12. Servo triggers WebRender repaint
13. Pixels appear on screen
```

## Data Flow for `fetch()`

```
Python: await fetch("https://api.example.com/data")
  ↓ (discovery-python/fetch_binding.rs)
IPC: ContentToBrowser::NetworkRequest(...)
  ↓ (process boundary)
Browser: discovery-network/fetcher.rs → reqwest → network
  ↓ (response arrives)
IPC: BrowserToContent::NetworkResponse(...)
  ↓ (process boundary)
Python: response.json() → dict
```

## Technology Stack

| Layer | Technology | Purpose |
|---|---|---|
| Language | Rust 100% | Memory safety, performance |
| Rendering | Servo (no SpiderMonkey) | HTML/CSS parsing + layout |
| Scripting | RustPython | Python VM compiled into binary |
| Web API | PyScript | display(), @when(), fetch(), etc. |
| TLS | rustls | No OpenSSL dependency |
| HTTP | reqwest | HTTP/1.1 + HTTP/2 |
| Storage | rusqlite | SQLite with WAL + FTS5 |
| Config | TOML | Preferences persistence |
| Windowing | winit | Cross-platform window management |
| GPU | wgpu | UI rendering |
| IPC | ipc-channel | Typed cross-process messaging |
| Sandbox | seccomp-bpf + Landlock | Syscall + filesystem restriction |
