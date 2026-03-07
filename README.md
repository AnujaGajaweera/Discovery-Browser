<div align="center">

# 🧭 Discovery Browser

### The First Production Browser Built Without JavaScript

**Rust · Servo · RustPython · PyScript**

[![Rust](https://img.shields.io/badge/Rust-100%25-orange?logo=rust)](https://rust-lang.org)
[![License](https://img.shields.io/badge/License-Apache--2.0%20%2F%20MIT-blue)](LICENSE-APACHE)
[![Python](https://img.shields.io/badge/Scripting-Python%20via%20PyScript-3776AB?logo=python)](https://pyscript.net)

</div>

---

## What is Discovery?

Discovery is a desktop web browser that **permanently replaces JavaScript with Python** at the architecture level. It is not a JavaScript blocker, not a browser extension, and not a transpiler. SpiderMonkey (the JavaScript engine) is **not compiled into the binary**.

Instead, web pages use [PyScript](https://pyscript.net) — the community-standard Python web programming model — running on [RustPython](https://rustpython.github.io), compiled directly into the browser.

```html
<!-- This is how web pages work in Discovery -->
<script type="py">
from pyscript import display, when, fetch

@when("click", selector="#search-btn")
async def search(event):
    response = await fetch("/api/search?q=rust")
    data = response.json()
    display(f"Found {len(data)} results", target="#results")
</script>
```

## Architecture

```
┌──────────────── Browser Process (Trusted) ────────────────┐
│  Network · Storage · Security · UI · Tab Management       │
└────────────────┬──────────────┬──────────────┬────────────┘
                 │ IPC          │ IPC          │ IPC
          ┌──────▼──────┐ ┌────▼────┐ ┌───────▼──────┐
          │ Content #1  │ │Content#2│ │  Content #3  │
          │ Servo + Py  │ │Servo+Py│ │  Servo + Py  │
          └─────────────┘ └─────────┘ └──────────────┘
           (sandboxed)    (sandboxed)   (sandboxed)
```

| Component | Technology | Role |
|---|---|---|
| Core language | **Rust 100%** | No C, no C++, no Go |
| Rendering engine | **Servo** | SpiderMonkey permanently excised |
| Python VM | **RustPython** | Compiled in — zero CPython |
| Web scripting API | **PyScript** | display(), @when(), fetch() |
| TLS | **rustls** | No OpenSSL |
| Sandbox | **seccomp-bpf + Landlock** | Zero I/O for content processes |

## Quick Start

```bash
# Build
cargo build --workspace

# Run
cargo run -p discovery-main -- --url "discovery://newtab"

# Run with verbose logging
cargo run -p discovery-main -- --verbose

# Run tests
cargo test --workspace

# Lint
cargo clippy --workspace -- -D warnings
```

## Project Structure

```
crates/
├── discovery-error     # Unified DiscoveryError + Origin type
├── discovery-ipc       # Typed IPC: BrowserToContent / ContentToBrowser
├── discovery-security  # seccomp, Landlock, permissions, CORS
├── discovery-network   # HTTP fetcher, cache, cookies, TLS, CSP
├── discovery-storage   # History (FTS5), bookmarks, preferences, localStorage
├── discovery-python    # RustPython VM, PyScript, globals, import sandbox
├── discovery-servo     # Servo embedding, JS firewall, DOM bridge
├── discovery-content   # Content process: page controller, script loader
├── discovery-browser   # Browser process: tabs, navigation, session, downloads
├── discovery-ui        # Native UI: tab bar, URL bar, toolbar, DevTools
└── discovery-main      # Binary entry point with CLI
```

## Security Model

Discovery implements **7 layers of defense**:

1. **Architectural absence** — JavaScript engine not compiled in
2. **Process isolation** — One process per origin
3. **seccomp-bpf** — Syscall filter denying socket/exec/open
4. **Landlock** — Filesystem restriction on Linux 5.13+
5. **Import sandbox** — Python module allowlist/denylist
6. **Origin isolation** — Separate VM per origin, SOP + CORS
7. **TLS enforcement** — rustls + HSTS preload

See [docs/security-model.md](docs/security-model.md) for the complete threat model.

## PyScript Compatibility

Page authors write standard PyScript with one difference: **no `js` module**.

```python
# Standard PyScript (Pyodide)     # Discovery
from js import document            # (not needed — document is a global)
from js import window              # (not needed — window is a global)

# Everything else is the same:
from pyscript import display, when, fetch, HTML, Element
```

See [docs/pyscript-compatibility.md](docs/pyscript-compatibility.md) for the full migration guide.

## Documentation

| Document | Description |
|---|---|
| [Architecture](docs/architecture.md) | Process model, crate graph, data flows |
| [Security Model](docs/security-model.md) | 7 defense layers, threat model |
| [PyScript Compatibility](docs/pyscript-compatibility.md) | API surface, migration guide |
| [Contributing](docs/contributing.md) | Build instructions, code standards |

## License

Dual-licensed under [Apache License 2.0](LICENSE-APACHE) and [MIT License](LICENSE-MIT).

---

<div align="center">

**There is no JavaScript. There is no `js` module. There is no Pyodide. There is no CPython.**

**The globals are Rust objects. Always have been.**

</div>
