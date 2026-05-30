# Discovery DevTools

> **DevTools for a JavaScript-free browser.** Everything you debug is Python.
> The console is a Python REPL. The script panel shows `.py` files.
> There is no JavaScript profiler. There is no JavaScript stack trace.
> There never will be.

---

## Opening DevTools

| Action | Shortcut |
|--------|----------|
| Open / close DevTools | **F12** |
| Open with Elements focused | **Ctrl+Shift+C** |
| Open with Console focused | **Ctrl+Shift+J** |
| Inspect element | Right-click → Inspect |
| Open from menu | View → Developer Tools |

DevTools opens as a split-panel below the page (horizontal split) or as a
detached window (drag the DevTools header out). The split ratio is persisted
across sessions in `~/.config/discovery/devtools.json`.

---

## Panel Overview

```
╔═══════════════════════════════════════════════════════════════════╗
║  ■ Elements  ■ Console  ■ Network  ■ Scripts  ■ Performance  ■ Storage ║
╠═══════════════════════════════════════════════════════════════════╣
║                                                                   ║
║                     [ Panel Content ]                             ║
║                                                                   ║
╠═══════════════════════════════════════════════════════════════════╣
║  Python Console  >>>                                              ║
╚═══════════════════════════════════════════════════════════════════╝
```

---

## Elements Panel

The Elements panel displays the live DOM tree as rendered by Servo's layout
engine. All DOM mutations recorded from Python scripts appear here in real-time.

### DOM Tree

- Nodes expand/collapse with **▶ / ▼**
- Click a node to select it; the right pane shows its styles and properties
- Hover a node to highlight it in the page viewport (WebRender outline)
- Double-click text nodes to edit them inline (changes propagate via IPC)

### Styles Pane

Shows computed CSS for the selected element. Discovery does not support
inline style injection from Python directly — styles come from:

1. `.css` stylesheets linked in `<link>` tags
2. `style=` attributes on HTML elements
3. The `document.style_sheet()` API from Python

### DOM Mutations Log

Every `DomMutationRecord` dispatched by a page script is timestamped and
displayed here. Mutations are batched per frame (16 ms) and show:

```
[12:34:56.789] SetTextContent  node=div#output  "Hello, Discovery!"
[12:34:56.790] AddClass        node=p#status    "active"
[12:34:56.791] SetStyle        node=div#output  color = "red"
```

---

## Console Panel

The Console is a **Python REPL** bound to the live page VM. It has access
to the same globals as page scripts: `document`, `window`, `console`,
`location`, `history`, `navigator`, and `pyscript`.

### Usage

```python
>>> document.title
'Discovery — New Tab'
>>> document.query_selector('#header').text_content
'Welcome to Discovery'
>>> window.scroll_to(0, 500)
>>> console.log("hello from devtools")
```

### Log Levels

| Level | Color | Python call |
|-------|-------|-------------|
| `log` | White | `console.log(...)` |
| `info` | Blue | `console.info(...)` |
| `warn` | Yellow | `console.warn(...)` |
| `error` | Red | `console.error(...)` |
| `debug` | Grey | `console.debug(...)` |

### Console Filters

Use the filter bar to show only specific log levels or search by text. All
console output is preserved in an in-memory ring buffer (10,000 entries max)
and can be exported as JSON via **Console → Export → JSON**.

### Multi-line Input

Press **Shift+Enter** for a newline without executing. Press **Enter** to
submit. Up/Down arrow keys navigate history.

### Import Sandbox Warning

The same import sandbox that applies to page scripts applies in DevTools:

```python
>>> import os          # SecurityError: Module 'os' is not allowed
>>> import js          # SecurityError: Module 'js' does not exist
>>> import math        # OK
>>> from pyscript import display   # OK
```

Elevated DevTools console sessions can be granted additional capabilities
(e.g., `os` access) via a confirmation dialog — this is the only way to
temporarily lift the sandbox for debugging.

---

## Network Panel

The Network panel shows every HTTP/HTTPS request made by the current tab,
routed through the Browser process network stack.

### Request Table Columns

| Column | Description |
|--------|-------------|
| **Method** | GET, POST, PUT, DELETE, … |
| **URL** | Full request URL |
| **Status** | HTTP status code (e.g., 200, 404, 502) |
| **Type** | MIME type of the response |
| **Initiator** | Python function that called `fetch()` |
| **Size** | Response body size (compressed / uncompressed) |
| **Time** | Total round-trip time in milliseconds |
| **Waterfall** | Visual timeline bar |

### CORS Mode Indicator

Each request shows its CORS mode (`SameOrigin`, `Cors`, `NoCors`). CORS
preflight requests (OPTIONS) are shown as child rows of the originating
request.

### Request Detail

Click any row to expand:

- **Headers** — request and response headers
- **Body** — request body (for POST/PUT)
- **Response** — raw response body (text / JSON / binary preview)
- **Timing** — DNS, TLS, TTFB, transfer breakdown
- **CSP** — whether this resource was allowed or blocked by CSP

### Filtering

Filter by method (`GET`), status (`2xx`, `4xx`, `5xx`), type (`text/python`,
`text/html`, `application/json`), or free-text URL search.

---

## Scripts Panel

Displays all Python scripts loaded in the current page:

- Inline `<script type="py">` — shown as `<inline-N>.py`
- Inline `<py-script>` — shown as `<py-element-N>.py`
- External `.py` files — shown by their URL

### Source View

Click a script to view its source with syntax highlighting. Line numbers
match those reported in runtime errors.

### Breakpoints *(planned — not yet implemented)*

Breakpoints will be implemented via RustPython's `sys.settrace()` hook.
When a breakpoint is hit, execution pauses and the DevTools panel activates
with the current local scope visible.

---

## Performance Panel

Profiles the Python execution within the content process.

### Flamegraph

Shows time spent in each Python function call across the profiling session.
Collected via RustPython's `sys.setprofile()` hook.

### Frame Timing

- **Script time** — total Python execution per frame (target: < 4 ms)
- **DOM mutations** — time spent applying mutations to Servo's DOM
- **Layout** — Servo layout pass time
- **Paint** — WebRender paint + composite time
- **Total frame time** — target 16.67 ms for 60 fps

### Memory

Python object counts and memory usage tracked via RustPython's GC statistics.
Reported in kilobytes, broken down by object type (dicts, lists, custom classes).

---

## Storage Panel

Inspect and edit per-origin storage managed by the Browser process.

### Sections

| Section | Description |
|---------|-------------|
| **localStorage** | Key-value pairs from the `pyscript.storage` API |
| **Cookies** | All cookies for the current origin (read/write/delete) |
| **History** | Full browsing history with FTS5 search |
| **Bookmarks** | Hierarchical bookmark tree |

### localStorage

```
Key                      Value                      Size
─────────────────────────────────────────────────────
user_theme               "dark"                     9 B
last_visit               "2026-05-14T06:00:00Z"    24 B
cart_items               [1, 2, 3]                 12 B
```

Click a value to edit it inline. Changes are immediately reflected in the
page's `pyscript.storage` object via IPC.

---

## Architecture: How DevTools Connects to the Content Process

```
┌─────────────────────────────────────────────────────────────────┐
│                        Browser Process                          │
│                                                                 │
│   DevToolsPanel ◄──── IPC ◄──── ContentToBrowser::ConsolMsg    │
│   NetworkLog    ◄──── IPC ◄──── ContentToBrowser::NetworkEvent  │
│   DomInspector  ◄──── IPC ◄──── ContentToBrowser::DomMutation   │
│                                                                 │
│   DevTools REPL ──── IPC ────► BrowserToContent::EvalPython    │
│                        │                                        │
└────────────────────────┼────────────────────────────────────────┘
                         │
┌────────────────────────┼────────────────────────────────────────┐
│                Content Process    (sandboxed)                   │
│                                                                 │
│   RustPython VM ──► console.log() ──► IPC ConsoleMsg           │
│   fetch() call  ──► IPC FetchRequest ──► Browser Process       │
│   DOM mutation  ──► DomBridge ──► Servo layout                 │
│                                                                 │
│   EvalPython ──► vm.execute_script() ──► result via IPC        │
└─────────────────────────────────────────────────────────────────┘
```

All DevTools traffic passes through the existing IPC channel — there is no
separate debugging protocol. The `EvalPython` message allows the DevTools
console to execute Python in the page VM without bypassing the import sandbox
(unless the user explicitly grants elevated access).

### Key IPC Messages for DevTools

| Message | Direction | Purpose |
|---------|-----------|---------|
| `ContentToBrowser::ConsoleMsg` | Content → Browser | Forward `console.log/warn/error` output |
| `ContentToBrowser::NetworkEvent` | Content → Browser | Request lifecycle events |
| `ContentToBrowser::DomMutation` | Content → Browser | DOM change notification |
| `BrowserToContent::EvalPython` | Browser → Content | Execute REPL input in page VM |
| `BrowserToContent::GetDomSnapshot` | Browser → Content | Request full DOM tree |
| `ContentToBrowser::DomSnapshot` | Content → Browser | Full DOM tree response |

---

## Tips

- **Python exceptions in the console show full tracebacks** — including the
  file name and line number within the `<script type="py">` block.
- **The `pyscript.display()` output appears in the Console** in addition to
  being rendered into the DOM.
- **`window.onerror`** is a Python callable — assign it to capture unhandled
  exceptions from page scripts before they reach the Console panel.
- **Network requests from `fetch()` automatically appear** in the Network
  panel — no setup required.
- **All storage reads/writes are logged** in the Storage panel's activity log.
