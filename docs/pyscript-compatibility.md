# PyScript Compatibility in Discovery

## Overview

Discovery implements the PyScript web programming model natively using RustPython. Page authors write `<script type="py">` or `<py-script>` tags exactly as they would with standard PyScript, with one critical difference: **there is no `js` module**.

In standard PyScript (running on Pyodide in a JavaScript browser), the `js` module provides access to the JavaScript global scope. In Discovery, all browser APIs are Rust objects exposed directly to Python — the `js` module does not exist and cannot be imported.

## Supported APIs

### `display(content, target=None, append=True)`
Renders content into a DOM element.

```python
from pyscript import display, HTML

display("Hello, World!")                    # Display text
display(HTML("<h1>Title</h1>"))            # Display HTML
display("Text", target="#output")          # Target specific element
display("More", target="#log", append=True) # Append to element
```

### `@when(event_type, selector=None)`
Event handler decorator — equivalent to `addEventListener`.

```python
from pyscript import when

@when("click", selector="#submit-btn")
def handle_click(event):
    print(f"Button clicked at ({event.clientX}, {event.clientY})")

@when("keydown", selector="#search")
def handle_key(event):
    if event.key == "Enter":
        do_search()
```

### `Element(selector)`
DOM element wrapper for reading/writing properties.

```python
from pyscript import Element

el = Element("#counter")
el.textContent = "42"
el.innerHTML = "<strong>Bold</strong>"
el.value = "input value"
```

### `HTML(content)`
Create HTML content for use with `display()`.

```python
from pyscript import HTML, display

display(HTML(f"<p class='result'>{result}</p>"), target="#output")
```

### `fetch(url, **options)` (async)
Network requests via the browser process IPC.

```python
from pyscript import fetch

async def load_data():
    response = await fetch("https://api.example.com/data")
    if response.ok:
        data = response.json()
        print(f"Got {len(data)} items")
```

## Global Objects

These are available without import in all page scripts:

| Global | Description | Key Properties/Methods |
|---|---|---|
| `document` | DOM root | `querySelector()`, `querySelectorAll()`, `title`, `readyState` |
| `window` | Browser window | `setTimeout()`, `setInterval()`, `alert()`, `scrollTo()` |
| `console` | DevTools console | `log()`, `info()`, `warn()`, `error()`, `debug()` |
| `location` | Page URL | `href`, `protocol`, `host`, `pathname`, `search`, `hash`, `assign()` |
| `history` | Navigation history | `back()`, `forward()`, `go()`, `pushState()`, `replaceState()` |
| `navigator` | Browser info | `userAgent`, `language`, `platform`, `onLine` |

## Migration from Standard PyScript

### What works identically
- `from pyscript import display, when, HTML, Element, fetch`
- `<script type="py">` and `<py-script>` tags
- All standard Python modules: `math`, `json`, `re`, `datetime`, `collections`, `random`, `hashlib`, etc.
- Event handling via `@when()`
- DOM manipulation via `Element()`
- Async/await with `fetch()`

### What is different

| Standard PyScript | Discovery |
|---|---|
| `from js import document` | `document` is a global (no import needed) |
| `from js import window` | `window` is a global (no import needed) |
| `from js import console` | `console` is a global (no import needed) |
| `from js import fetch` | `from pyscript import fetch` |
| `js.document.getElementById()` | `document.querySelector("#id")` |
| `js.XMLHttpRequest` | `await fetch(url)` |

### Migration checklist

1. Remove all `from js import ...` lines
2. Replace `js.document` with `document` (it's a global)
3. Replace `js.window` with `window`
4. Replace `js.console` with `console`
5. Replace `js.fetch()` with `from pyscript import fetch; await fetch()`
6. All other PyScript APIs work unchanged

### Example: Before (Standard PyScript)

```python
from js import document, window, console
from pyscript import when

@when("click", selector="#btn")
def handle(event):
    el = document.getElementById("output")
    el.innerHTML = "Clicked!"
    console.log("Button was clicked")
    window.alert("Hello!")
```

### Example: After (Discovery)

```python
from pyscript import when, Element

@when("click", selector="#btn")
def handle(event):
    el = Element("#output")
    el.innerHTML = "Clicked!"
    console.log("Button was clicked")
    window.alert("Hello!")
```

## Restricted Modules

The following modules are **not available** in page scripts (security sandbox):

`os`, `sys`, `io`, `subprocess`, `socket`, `ctypes`, `signal`, `threading`, `multiprocessing`, `importlib`, `shutil`, `pathlib`, `tempfile`, `glob`, `pickle`, `shelve`

These restrictions exist to prevent page scripts from accessing the filesystem, network (outside of `fetch()`), or spawning processes.
