# Contributing to Discovery Browser

## Prerequisites

- **Rust 1.75+** (install via [rustup](https://rustup.rs))
- **Linux** (primary development platform; macOS/Windows planned)
- **clang** (for Servo compilation)
- **Python 3.8+** (for Servo's build scripts — not used at runtime)

## Getting Started

```bash
# Clone the repository
git clone https://github.com/nicosalm/discovery
cd discovery

# Build the entire workspace
cargo build --workspace

# Run all tests
cargo test --workspace

# Run clippy lints (must pass with zero warnings)
cargo clippy --workspace -- -D warnings

# Format check
cargo fmt --all -- --check
```

## Project Structure

```
Discovery Browser/
├── Cargo.toml              # Workspace root
├── build.rs                # SpiderMonkey excision checks + platform detection
├── clippy.toml             # Enforce Result-based error handling
├── unsafe_registry.md      # All unsafe blocks documented here
├── crates/
│   ├── discovery-error/    # Unified DiscoveryError enum + Origin type
│   ├── discovery-ipc/      # Typed IPC message schema
│   ├── discovery-security/ # seccomp, Landlock, permissions, SOP
│   ├── discovery-network/  # HTTP fetcher, cache, cookies, TLS, CSP
│   ├── discovery-storage/  # History, bookmarks, preferences, localStorage
│   ├── discovery-python/   # RustPython VM, PyScript impl, globals, sandbox
│   ├── discovery-servo/    # Servo embedding, script intercept, DOM bridge
│   ├── discovery-content/  # Content process orchestration
│   ├── discovery-browser/  # Browser process, tab manager, internal pages
│   ├── discovery-ui/       # Native UI: tab bar, URL bar, toolbar, DevTools
│   └── discovery-main/     # Binary entry point
├── tests/
│   ├── integration_tests.rs
│   └── fixtures/sites/     # PyScript test HTML pages
└── docs/
    ├── architecture.md
    ├── security-model.md
    ├── pyscript-compatibility.md
    └── contributing.md      # This file
```

## Code Standards

### Error Handling
- All fallible operations return `Result<T, DiscoveryError>`
- `unwrap()` and `expect()` are **banned** in non-test code (enforced by clippy.toml)
- Use `?` operator for error propagation
- Create specific error variants in `discovery-error` for new failure modes

### Unsafe Code
- All `unsafe` blocks must be documented in `unsafe_registry.md`
- Each entry requires: location, justification, safety invariants, audit date
- Minimize `unsafe` — most crates use `#![forbid(unsafe_code)]`

### Testing
- Every public function should have at least one unit test
- Integration tests go in `tests/integration_tests.rs`
- Test fixture HTML pages go in `tests/fixtures/sites/`

### JavaScript
- **There is no JavaScript.** Do not add any.
- If you encounter a `js` module import in any code, it is a bug.
- The `script_intercept.rs` firewall must block all JS MIME types.
- CSP must permanently deny JavaScript.
- The import sandbox must deny the `js` module.

## Pull Request Guidelines

1. **Run the full test suite** before submitting
2. **Run clippy** with zero warnings
3. **Format** with `cargo fmt`
4. **Update unsafe_registry.md** if adding any `unsafe` code
5. **Add tests** for new functionality
6. **Update documentation** if changing APIs

## Architecture Decisions

Before making changes to the architecture, please read:
- `docs/architecture.md` — Overall system design
- `docs/security-model.md` — Security layers and threat model
- `docs/pyscript-compatibility.md` — PyScript API surface
