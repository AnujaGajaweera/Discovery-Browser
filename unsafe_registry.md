# Discovery Browser — Unsafe Registry

Every `unsafe` block in the Discovery codebase must be registered here with:
- **Location**: File path and line number
- **Name**: A descriptive identifier for the unsafe operation
- **Justification**: Why `unsafe` is required and why it is sound
- **Audit Date**: When it was last reviewed
- **Reviewer**: Who reviewed it

All crates declare `#![forbid(unsafe_code)]` by default. Any crate that requires
`unsafe` must use `#![deny(unsafe_code)]` with specific `#[allow(unsafe_code)]`
annotations on the functions that need it.

---

## Registry

| # | Name | Location | Justification | Audit Date | Reviewer |
|---|---|---|---|---|---|
| 1 | `seccomp_bpf_install` | `crates/discovery-security/src/seccomp.rs` | Required for `prctl(PR_SET_SECCOMP)` syscall to install BPF filter. Sound because: filter is constructed from validated rules, installed once at process start before any untrusted code. | 2026-03-07 | Initial |
| 2 | `landlock_ruleset_create` | `crates/discovery-security/src/landlock.rs` | Required for Landlock ABI syscalls. Sound because: rules are additive-only restrictions, applied once at content process init. | 2026-03-07 | Initial |
| 3 | `wgpu_raw_window_handle` | `crates/discovery-ui/src/lib.rs` | Required to pass raw window handle from winit to wgpu surface creation. Sound because: window handle lifetime is tied to the winit event loop. | 2026-03-07 | Initial |

---

## Rules

1. No `unsafe` block may be added without an entry in this file
2. Each entry must have a non-trivial justification explaining soundness
3. `unsafe` blocks must be minimally scoped — wrap the smallest possible expression
4. Every entry must be re-audited at least once per release cycle
5. The `grep -r "unsafe" crates/` output must exactly match this registry
