# Discovery Process Model

## Philosophy

Discovery uses a **multi-process architecture** modeled after Chromium's
sandboxed renderer process design, but implemented entirely in Rust with
a substantially smaller trusted-code surface.

Every trust boundary is a process boundary. The content process that runs
page code is granted **zero ambient authority** — it cannot open sockets,
read files, spawn children, or signal other processes. All privileged
operations must be requested from the Browser process via typed IPC.

---

## Process Taxonomy

| Process | Count | Trust Level | Description |
|---|---|---|---|
| Browser process | 1 | **Trusted** | Owns all I/O, storage, UI, and tab management |
| Content process | 1 per origin | **Sandboxed** | Runs Servo + RustPython for one origin |

> **Why one content process per origin?**
> This is the same isolation model as Chrome's Site Isolation. An exploited
> content process at `evil.com` cannot read cookies or DOM state from
> `bank.com` because they live in separate processes with no shared memory.

---

## Browser Process

### Responsibilities

```
┌──────────────── Browser Process ─────────────────────────────────────┐
│                                                                       │
│   ┌──────────────┐  ┌──────────────┐  ┌──────────────┐              │
│   │  Tab Manager │  │  UI Layer    │  │  Session Mgr │              │
│   └──────────────┘  └──────────────┘  └──────────────┘              │
│                                                                       │
│   ┌──────────────┐  ┌──────────────┐  ┌──────────────┐              │
│   │  Fetcher     │  │  Cookie Jar  │  │  TLS (rustls)│              │
│   └──────────────┘  └──────────────┘  └──────────────┘              │
│                                                                       │
│   ┌──────────────┐  ┌──────────────┐  ┌──────────────┐              │
│   │  History DB  │  │  Bookmarks   │  │  Preferences │              │
│   └──────────────┘  └──────────────┘  └──────────────┘              │
│                                                                       │
│   ┌──────────────┐  ┌──────────────┐                                 │
│   │  Permission  │  │  Downloads   │                                 │
│   │  Manager     │  │  Manager     │                                 │
│   └──────────────┘  └──────────────┘                                 │
│                                                                       │
│   ┌───────────────────────────────────────────────────────────────┐  │
│   │  IPC Router — routes messages between content processes        │  │
│   └───────────────────────────────────────────────────────────────┘  │
└───────────────────────────────────────────────────────────────────────┘
```

The browser process runs a **Tokio multi-threaded async executor**. All
network I/O, disk I/O, and timer management runs as async tasks on this
executor. The executor is multi-threaded for throughput, but individual
operations are isolated by ownership, not by locking.

### What the Browser Process Owns

- All open TCP connections (no content process has a socket)
- All cookies and credentials
- The SQLite databases (history, bookmarks, preferences, localStorage)
- The TLS session cache
- All downloaded files
- The permission grant database
- The process list for all content processes

### What the Browser Process Does NOT Do

- Execute page Python scripts
- Run Servo layout
- Hold references to DOM nodes

---

## Content Process

### Responsibilities

```
┌──────────────── Content Process (origin: https://example.com) ──────┐
│                                                                       │
│   ┌─────────────────────────────────────────────────────────────┐    │
│   │  DiscoveryScheduler                                          │    │
│   │  (task queue, microtask queue, render sync)                  │    │
│   └─────────────────────────────────────────────────────────────┘    │
│                                                                       │
│   ┌──────────────────────────┐  ┌───────────────────────────────┐    │
│   │  TabPythonRuntime        │  │  DomBridge                    │    │
│   │  (RustPython Interpreter)│  │  (element registry, mutations)│    │
│   └──────────────────────────┘  └───────────────────────────────┘    │
│                                                                       │
│   ┌──────────────────────────────────────────────────────────────┐   │
│   │  Servo Embedding                                              │   │
│   │  (HTML parser, CSS, layout, WebRender, GPU compositing)      │   │
│   └──────────────────────────────────────────────────────────────┘   │
│                                                                       │
│   ┌──────────────────────────────────────────────────────────────┐   │
│   │  IPC Channel (to Browser process)                             │   │
│   │  All network / storage / permission requests go here          │   │
│   └──────────────────────────────────────────────────────────────┘   │
│                                                                       │
│   ┌─────────────────────────────┐                                     │
│   │  Sandbox: seccomp-bpf      │  ← Installed before any page code   │
│   │           + Landlock       │    No sockets. No exec. No files.   │
│   └─────────────────────────────┘                                     │
└───────────────────────────────────────────────────────────────────────┘
```

### Spawn Protocol

When a new tab is opened or navigation occurs to a different origin:

```
1. Browser process calls Command::new("discovery-content")
   with environment:
     DISCOVERY_IPC_FD=<fd number of pre-opened IPC pipe>
     DISCOVERY_ORIGIN=https://example.com
     DISCOVERY_TAB_ID=42

2. discovery-content binary starts:
   a. Reads DISCOVERY_IPC_FD → establishes IPC channel
   b. Installs Landlock filesystem restriction
   c. Installs seccomp-bpf syscall filter
   d. Initialises Servo embedding
   e. Builds TabPythonRuntime for the origin
   f. Sends ContentToBrowser::Ready to browser process

3. Browser process sends BrowserToContent::Navigate(url)

4. Content process fetches via IPC, parses HTML via Servo,
   executes <script type="py"> blocks, renders.
```

### Isolation Guarantees

| Capability | Granted? | Mechanism |
|---|---|---|
| TCP sockets | ❌ No | seccomp denies `socket` syscall |
| Filesystem reads | ❌ No | Landlock restricts all paths |
| Filesystem writes | ❌ No | Landlock restricts all paths |
| Process spawn | ❌ No | seccomp denies `execve`, `fork`, `clone` |
| Signal other processes | ❌ No | seccomp denies `kill`, `tgkill` |
| ptrace | ❌ No | seccomp denies `ptrace` |
| GPU (WebRender) | ✅ Yes | Via pre-opened GPU device FD |
| IPC to browser | ✅ Yes | Via pre-opened pipe FD |
| Shared memory (GPU) | ✅ Yes | Via pre-opened shmem FD |

---

## IPC Channel

### Transport

Discovery uses the `ipc-channel` crate, which on Linux uses `sendmsg`/`recvmsg`
with a Unix domain socket. Messages are serialized with `serde_json`.

All messages are **typed and versioned**. There is no raw byte protocol.

### Message Flow

```
Browser Process                     Content Process
     │                                    │
     │  BrowserToContent::Navigate ──────▶│
     │                                    │  (fetch HTML via IPC)
     │◀────────── ContentToBrowser::NetworkRequest ─────│
     │  BrowserToContent::NetworkResponse ─────────────▶│
     │                                    │  (parse, render)
     │◀─── ContentToBrowser::PageReady ───│
     │◀─── ContentToBrowser::TitleChanged │
     │                                    │  (user clicks #btn)
     │◀─── ContentToBrowser::NetworkRequest (fetch /api)
     │  BrowserToContent::NetworkResponse ─────────────▶│
     │                                    │  (display result)
     │◀─── ContentToBrowser::DomMutation ─│
```

### Message Types

See [`crates/discovery-ipc/src/lib.rs`](../crates/discovery-ipc/src/lib.rs)
for the full, typed message schema.

**Browser → Content:**
- `Navigate` — load a URL
- `FireEvent` — dispatch a DOM event
- `NetworkResponse` — reply to a fetch request
- `TimerFired` — timer expired
- `StorageResponse` — reply to a storage read/write
- `PermissionGranted` / `PermissionDenied`
- `ViewportResized`
- `Shutdown`

**Content → Browser:**
- `PageReady` — initial load complete
- `TitleChanged`, `FaviconChanged`
- `DomMutation` — mutations for DevTools
- `NetworkRequest` — needs a network fetch
- `TimerRequest` — register a timer
- `StorageRequest` — read/write localStorage
- `ConsoleMessage` — Python `print()` output
- `PermissionRequest` — needs user permission
- `PythonError` — script error for DevTools
- `Crashed` — content process crash report
- `NavigationRequest` — page wants to navigate
- `DownloadRequest` — page triggered a download

---

## Crash Containment

If a content process crashes (SIGSEGV, assert, OOM, etc.):

1. The Browser process detects process exit via `waitpid`
2. It reads the crash report from the IPC buffer (best-effort)
3. It marks the tab as `TabStatus::Crashed`
4. It renders the `discovery://error` crash page in a new content process
5. The user can reload — this spawns a fresh content process

**No other tabs are affected.** Each origin is isolated.

---

## Origin Isolation Model

Two pages are in the **same content process** if and only if they have the
**same origin** (scheme + host + port). This is equivalent to Chrome's
`--site-per-process` mode.

```
Tab 1: https://example.com/a  ┐
Tab 2: https://example.com/b  ├──▶ Content Process A (origin: example.com:443)
Tab 3: https://example.com/c  ┘

Tab 4: https://evil.com/      ────▶ Content Process B (origin: evil.com:443)

Tab 5: http://localhost:3000/ ────▶ Content Process C (origin: localhost:3000)
```

Sharing a content process for same-origin tabs is an **optimisation** —
it avoids spawning a new VM per tab when the origin is already live. The
Python VMs within the process are still **per-tab** (one `TabPythonRuntime`
per tab, isolated by Rust ownership).

---

## Platform Support

| Platform | seccomp-bpf | Landlock | Equivalent |
|---|---|---|---|
| Linux 5.13+ | ✅ Full | ✅ Full | Best isolation |
| Linux &lt;5.13 | ✅ Full | ❌ No Landlock | seccomp only |
| macOS | ❌ N/A | ❌ N/A | Seatbelt (future) |
| Windows | ❌ N/A | ❌ N/A | AppContainer (future) |

On non-Linux platforms, the process isolation boundary still exists (separate
processes with no shared memory), but the in-process syscall filter is not
yet implemented.
