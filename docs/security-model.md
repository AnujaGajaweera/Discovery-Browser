# Discovery Browser Security Model

## Design Philosophy

Discovery's security model is based on **defense in depth** — multiple independent layers, each sufficient on its own, combined for maximum assurance.

**Core invariant: JavaScript does not exist within Discovery.**

## Security Layers

### Layer 1: Architectural Absence of JavaScript

This is not a filter, not a blocklist, not a CSP directive. SpiderMonkey (the JavaScript engine) is not compiled into the binary. There is no `JSRuntime`, no `JSContext`, no JIT compiler.

- **Build enforcement**: `SERVO_DISABLE_SPIDERMONKEY=1` excises SpiderMonkey from Servo at the build graph level
- **Script intercept**: `script_intercept.rs` routes `type="py"` to RustPython, blocks everything else
- **CSP engine**: Permanently denies all JavaScript MIME types (`application/javascript`, `text/javascript`, etc.)
- **Import sandbox**: The `js` module is explicitly denied with a clear error message

### Layer 2: Process Isolation

Each origin runs in a separate OS process with separate address space:

| Resource | Browser Process | Content Process |
|---|---|---|
| Network sockets | ✅ Full access | ❌ Zero access |
| Filesystem | ✅ Data directory | ❌ Zero access |
| Process spawn | ✅ Can spawn | ❌ Denied by seccomp |
| IPC | ✅ Routes messages | ✅ Send/receive typed messages only |
| Python VM | ❌ No VM in browser | ✅ One per origin |

### Layer 3: seccomp-bpf Syscall Filter

Applied immediately after content process spawn (Linux only):

**Allowed syscalls** (content process):
- `read`, `write`, `close` — basic I/O on inherited file descriptors
- `mmap`, `mprotect`, `munmap`, `brk` — memory management
- `rt_sigaction`, `rt_sigprocmask`, `rt_sigreturn` — signal handling
- `futex`, `clone` (thread creation only) — threading
- `exit`, `exit_group` — clean shutdown

**Denied syscalls** (non-exhaustive):
- `socket`, `connect`, `bind`, `listen`, `accept` — **no network access**
- `open`, `openat`, `creat` — **no filesystem access**
- `execve`, `fork`, `vfork` — **no process creation**
- `ptrace` — **no debugging other processes**

### Layer 4: Landlock Filesystem Restriction

For Linux 5.13+, applied after seccomp:

- Content processes receive a minimal Landlock ruleset
- Only the process's own temp directory (if any) is readable/writable
- All other filesystem paths are denied
- Graceful degradation on older kernels (seccomp still applies)

### Layer 5: Python Import Sandbox

RustPython VM has a custom import hook installed before any page script runs:

**Allowed modules** (safe for page scripts):
```
math, json, re, datetime, collections, itertools, functools,
string, random, hashlib, base64, urllib.parse, html, enum,
dataclasses, typing, decimal, fractions, statistics, copy,
textwrap, uuid, pyscript
```

**Explicitly denied modules**:
```
os, sys, io, subprocess, socket, ctypes, signal, threading,
multiprocessing, importlib, shutil, pathlib, tempfile, glob,
pickle, shelve, code, compile, exec, eval
```

**Permanently denied**:
```
js  ← "The js module does not exist. Discovery uses Rust objects.
       See pyscript.when(), pyscript.display(), pyscript.fetch()."
```

### Layer 6: Origin Isolation

- Each origin gets its own RustPython VM instance
- VMs do not share any state
- Navigation to a new origin destroys the old VM and creates a fresh one
- Same-origin policy is enforced for all network requests via `origin_policy.rs`
- CORS preflight checks for cross-origin requests

### Layer 7: TLS Configuration

- **rustls only** — no OpenSSL, no C code in the TLS path
- TLS 1.2 minimum, TLS 1.3 preferred
- HSTS preload list enforced
- HTTP → HTTPS auto-upgrade for known HSTS hosts
- Certificate transparency validation

## Crash Containment

```
Content process crash (Python exception, Servo panic, etc.)
  ↓
Panic hook captures message + backtrace
  ↓
CrashReport sent via IPC (best-effort)
  ↓
Browser process marks tab as crashed
  ↓
discovery://error rendered in that tab
  ↓
All other tabs continue unaffected
  ↓
User can click "Reload" to spawn fresh content process
```

## Threat Model

| Threat | Mitigation |
|---|---|
| XSS via JavaScript injection | JS does not exist — no engine to execute it |
| Malicious Python import | Import sandbox denies dangerous modules |
| Content process escape | seccomp + Landlock + process isolation |
| Cross-origin data theft | Origin-isolated VMs + SOP + CORS |
| Network MITM | rustls + HSTS preload + cert verification |
| Crash propagation | Multi-process — crash contained to one tab |
| Cookie theft | HttpOnly, Secure, SameSite, __Host- prefix validation |
| CSP bypass | CSP engine permanently blocks JS MIME types |
