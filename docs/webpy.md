# WebPy Specification

> **"PyScript architecture. Brython-style Pythonic frontend experience."**

WebPy is a browser Python framework running on an embedded RustPython runtime. It takes PyScript's architecture — Python executing natively in the browser — and replaces its JavaScript-shaped APIs with Brython-style Pythonic conventions.

---

## The Core Distinction

```python
# PyScript — JavaScript-shaped
document.getElementById("app").innerHTML = "Hello"
button.addEventListener("click", handler)
el.classList.add("active")

# WebPy — Brython-style Python
document["app"].html = "Hello"
button.on("click", handler)
el.class_list += "active"
```

No camelCase. No `addEventListener`. No `innerHTML`. Browser APIs feel like Python.

---

## Architecture

```
┌─────────────────────────────────────────────────┐
│                  HTML Page                      │
│  <webpy-script> / <script type="webpy">         │
└──────────────────┬──────────────────────────────┘
                   │
┌──────────────────▼──────────────────────────────┐
│               WebPy Loader                      │
│  Initializes runtime · injects globals          │
│  Resolves packages · executes scripts           │
└──────────────────┬──────────────────────────────┘
                   │
┌──────────────────▼──────────────────────────────┐
│         Brython-style Framework Layer           │
│  webpy.dom      — Element, NodeList, document   │
│  webpy.events   — on(), trigger(), EventObject  │
│  webpy.fetch    — async fetch(), Response       │
│  webpy.storage  — local[], session[], cookies[] │
│  webpy.reactive — State, computed(), watch()    │
│  webpy.router   — route(), navigate()           │
│  webpy.ui       — Component base class          │
│  webpy.timer    — after(), every(), cancel()    │
└──────────────────┬──────────────────────────────┘
                   │
┌──────────────────▼──────────────────────────────┐
│          RustPython Runtime (Embedded)          │
│  Full Python 3.x stdlib · async/await           │
│  No CPython · no WASM · no JS interop needed    │
└─────────────────────────────────────────────────┘
```

---

## HTML Integration

```html
<!DOCTYPE html>
<html>
<head>
    <script src="/webpy.js"></script>
</head>
<body>
    <h1 id="title">Loading…</h1>
    <button id="btn">Click me</button>

    <webpy-script>
from webpy import document

document["title"].text = "Hello, WebPy!"

@document["btn"].on("click")
def handle(event):
    document["title"].text = "Clicked!"
    </webpy-script>

    <!-- External file -->
    <webpy-script src="/app.py"></webpy-script>

    <!-- Alternative form -->
    <script type="webpy" src="/utils.py"></script>
</body>
</html>
```

---

## DOM API

### Element Access

```python
from webpy import document

el   = document["my-id"]            # by id
el   = document.query("#my-id")     # CSS selector (first)
els  = document.query_all("li.item") # NodeList (all)
```

### Element Properties

```python
el.text  = "Hello"           # textContent
el.html  = "<b>Bold</b>"     # innerHTML
el["href"] = "https://…"     # setAttribute
href = el["href"]            # getAttribute
del el["hidden"]             # removeAttribute

el.class_list += "active"    # classList.add
el.class_list -= "inactive"  # classList.remove
el.class_list ^= "toggled"   # classList.toggle
"active" in el.class_list    # classList.contains

el.style["color"] = "red"
el.style["font-size"] = "16px"

# Geometry
el.width, el.height, el.x, el.y
```

### DOM Manipulation

```python
parent = document["list"]
item   = document.create("li")
item.text = "New item"

parent <= item     # append child  (Brython operator)
parent >= item     # prepend child
parent - item      # remove child

el.before(sibling)
el.after(sibling)
el.replace(new_el)
el.remove()
el.clear()         # remove all children
copy = el.clone(deep=True)
```

---

## Event System

```python
# Direct registration
btn.on("click", handler)

# Decorator
@btn.on("click")
def handle(event):
    event.prevent_default()
    print(f"Clicked at ({event.x}, {event.y})")

# Multiple events
btn.on(["mouseenter", "mouseleave"], toggle_hover)

# Fire once, then auto-remove
btn.once("click", first_click_handler)

# Remove
btn.off("click", handler)
btn.off("click")        # remove all click handlers

# Custom events
document["app"].trigger("app:ready", detail={"v": "1.0"})

@document["app"].on("app:ready")
def on_ready(event):
    print(event.detail["v"])
```

### EventObject

```python
def handler(event):
    event.type             # "click", "keydown", …
    event.target           # element that fired it
    event.key              # keyboard key
    event.x, event.y       # mouse coords
    event.alt, event.ctrl, event.shift, event.meta
    event.prevent_default()
    event.stop_propagation()
```

---

## Async Model

```python
from webpy import fetch
from webpy.timer import run

async def load():
    resp = await fetch("/api/data")
    if resp.ok:
        data = await resp.json()
        render(data)
    else:
        document["err"].text = f"Error {resp.status}"

run(load())   # launch coroutine from sync context
```

### Async Event Handlers

```python
from webpy import async_handler

@document["btn"].on("click")
@async_handler
async def on_click(event):
    resp = await fetch("/api/submit", method="POST",
                       body={"x": 1})
    document["result"].text = (await resp.json())["msg"]
```

### Fetch API

```python
from webpy import fetch

resp = await fetch("/api/users")
users = await resp.json()

resp = await fetch("/api/create",
    method="POST",
    headers={"Content-Type": "application/json"},
    body={"name": "Alice"},
)

resp.status          # 200
resp.ok              # True if 2xx
resp.headers         # dict-like
await resp.text()
await resp.json()
await resp.bytes()
```

---

## Reactivity

```python
from webpy.reactive import State, computed, watch, bind

count = State(0)
name  = State("Alice")

# Read / write
print(count.value)
count.value = 5

# Computed (auto-tracks dependencies)
greeting = computed(lambda: f"Hello, {name.value}!")

# Watch (side-effects)
@watch(count)
def on_count(new_val, old_val):
    document["counter"].text = str(new_val)

# Two-way bind to input element
bind(document["name-input"], name)
```

---

## Components

```python
from webpy.ui import Component
from webpy.reactive import State, watch

class Counter(Component):
    def setup(self):
        self.count = State(0)

    def render(self) -> str:
        return f"""
        <div class="counter">
            <button id="{self.id}-dec">−</button>
            <span  id="{self.id}-val">{self.count.value}</span>
            <button id="{self.id}-inc">+</button>
        </div>
        """

    def mount(self):
        document[f"{self.id}-inc"].on("click",
            lambda e: setattr(self.count, "value",
                              self.count.value + 1))
        document[f"{self.id}-dec"].on("click",
            lambda e: setattr(self.count, "value",
                              self.count.value - 1))

        @watch(self.count)
        def update(val, _):
            document[f"{self.id}-val"].text = str(val)

# Usage
Counter(target="#app").mount_into(document["app"])
```

---

## Storage

```python
from webpy import storage

storage.local["theme"]  = "dark"
theme = storage.local["theme"]
del storage.local["old-key"]
"theme" in storage.local
list(storage.local.keys())

storage.session["temp"] = "value"

storage.cookies["lang"] = "en"
storage.cookies.set("lang", "en", max_age=3600, secure=True)
```

---

## Router

```python
from webpy.router import Router

router = Router()

@router.route("/")
def home(): document["app"].html = render_home()

@router.route("/about")
def about(): document["app"].html = render_about()

@router.route("/user/:id")
def user(id): document["app"].html = f"<h1>User {id}</h1>"

router.start()         # begin listening

router.go("/about")
router.go("/user/42")
router.back()
```

---

## Timer

```python
from webpy.timer import after, every, cancel

h = after(1000, lambda: document["msg"].text = "Done!")
h = every(500, update_clock)
cancel(h)
```

---

## Package System

```html
<webpy-config>
packages = ["requests", "pydantic"]
</webpy-config>
```

```python
# Imported normally after resolution
import requests
from pydantic import BaseModel
```

---

## Developer Tooling

### Hot Reload

```html
<script src="/webpy.js" data-dev="true"></script>
```

Watches `.py` files via WebSocket. On save: re-fetches module → re-executes → preserves reactive state → reports errors inline.

### Inline Error Overlay

```
┌──────────────────────────────────────────────┐
│  WebPy Error  app.py:14                      │
│                                              │
│  NameError: name 'documnet' is not defined   │
│                                              │
│  13 │  value = document["input"].value       │
│  14 │  documnet["output"].text = value  ←    │
│                                              │
│  Did you mean: document?                     │
└──────────────────────────────────────────────┘
```

### DevTools Panel

| Tab | Purpose |
|-----|---------|
| Console | Python REPL in page VM |
| State | Live reactive State tree |
| Components | Component tree + lifecycle |
| Network | All fetch() calls |
| Performance | Python flamegraph per frame |

---

## Runtime Lifecycle

```
Page Load
  │
  ├─ webpy.js parses page
  ├─ RustPython runtime init
  ├─ webpy.* injected as stdlib
  ├─ <webpy-config> parsed → packages resolved
  ├─ Scripts collected and executed in DOM order
  ├─ Components mounted
  ├─ Router started
  └─ Page interactive ✓
        │
        ├─ Event loop: DOM events → Python handlers
        ├─ Async tasks scheduled via asyncio
        ├─ State watchers fire on mutation
        └─ Hot-reload listener active (dev only)
```

---

## PyScript → WebPy Migration

| PyScript | WebPy |
|----------|-------|
| `document.getElementById("x")` | `document["x"]` |
| `el.textContent = "hi"` | `el.text = "hi"` |
| `el.innerHTML = "<b>hi</b>"` | `el.html = "<b>hi</b>"` |
| `el.addEventListener("click", fn)` | `el.on("click", fn)` |
| `el.classList.add("a")` | `el.class_list += "a"` |
| `el.setAttribute("x","y")` | `el["x"] = "y"` |
| `from pyodide.http import pyfetch` | `from webpy import fetch` |
| `parent.appendChild(child)` | `parent <= child` |
| `display("hi", target="#out")` | `document["out"].text = "hi"` |

### Tag replacement

```diff
- <script type="py">
+ <webpy-script>
```

---

## PyScript vs WebPy — Full Comparison

| Aspect | PyScript | WebPy |
|--------|----------|-------|
| API style | JavaScript-shaped | Brython Pythonic |
| Naming | camelCase | snake_case |
| Runtime | Pyodide (CPython/WASM) | RustPython (compiled-in) |
| Startup | 2–5 s (WASM download) | <200 ms |
| JS interop | Required for DOM | None required |
| Reactivity | Manual | `State` / `computed` / `watch` |
| Components | None built-in | `Component` class |
| Hot reload | No | Yes (dev mode) |
| Error overlay | Console only | Inline page overlay |

---

## Advantages & Tradeoffs

**Advantages**
- Zero JS mental model leakage — APIs read like Python throughout
- Sub-200ms startup — runtime is compiled in, not downloaded
- Natural Python ergonomics — operators, indexing, decorators
- Reactive system built-in — no external state manager needed

**Tradeoffs**
- Smaller package ecosystem than PyPI-over-WASM
- Minimal JS interop by design — not suited for gradual JS migration
- Requires browser with embedded RustPython
- Python compatibility tied to RustPython release cadence

---

## Roadmap

| Version | Focus |
|---------|-------|
| **v0.1** | DOM, events, fetch, `<webpy-script>` loader |
| **v0.2** | Reactivity: `State`, `computed`, `watch`, `bind` |
| **v0.3** | Components, template rendering, lifecycle hooks |
| **v0.4** | Hot reload, DevTools panel, inline error overlay |
| **v0.5** | Router, storage, URL binding |
| **v1.0** | Package registry, SSR/hydration, a11y tooling |
