# Discovery Python Web API

## Overview

Discovery replaces the JavaScript Web Platform with a **Python Web Platform**.
Page authors write Python instead of JavaScript. The API surface is designed
to be familiar to PyScript users, with zero dependency on any `js` module.

The globals (`document`, `window`, `console`, etc.) are **native Rust objects**
implemented as `#[pyclass]` types in RustPython. They are injected into every
page VM at startup by `vm_builder.rs`.

---

## Core Globals

The following are available in every page script without any import:

| Global | Type | Description |
|---|---|---|
| `document` | `PyDocument` | DOM access and manipulation |
| `window` | `PyWindow` | Viewport, storage, timers |
| `console` | `PyConsole` | DevTools logging |
| `location` | `PyLocation` | URL, navigation |
| `history` | `PyHistory` | Back/forward stack |
| `navigator` | `PyNavigator` | Browser metadata |

These are also re-exported by the `pyscript` module:
```python
from pyscript import document, window, console, location, history, navigator
```

---

## `document` API

```python
# Selector access
el = document.querySelector("#my-div")          # → PyElement or None
els = document.querySelectorAll(".item")        # → NodeList

# Element creation
div = document.createElement("div")
text = document.createTextNode("Hello")

# Attributes and content
el.innerHTML = "<strong>bold</strong>"
el.textContent = "plain text"
el.value = "input value"                         # For input elements
el.setAttribute("data-id", "42")
el.getAttribute("data-id")                       # → "42"
el.removeAttribute("data-id")

# Classes
el.classList.add("active")
el.classList.remove("hidden")
el.classList.toggle("visible")                   # → True/False
el.classList.contains("active")                  # → True/False

# Styles
el.style.color = "red"
el.style.display = "none"

# Tree manipulation
parent = document.querySelector("#container")
parent.appendChild(child_el)
parent.removeChild(child_el)
parent.insertBefore(new_el, reference_el)

# Document properties
document.title = "New Title"
document.body                                    # → <body> element
document.head                                    # → <head> element
document.documentElement                         # → <html> element
```

---

## `window` API

```python
# Dimensions
width  = window.innerWidth
height = window.innerHeight
dpr    = window.devicePixelRatio

# Scroll position
sx = window.scrollX
sy = window.scrollY
window.scrollTo(0, 500)
window.scrollBy(0, 100)

# localStorage (proxied through IPC to Browser process)
window.localStorage.setItem("key", "value")
val = window.localStorage.getItem("key")        # → "value" or None
window.localStorage.removeItem("key")
window.localStorage.clear()
length = window.localStorage.length

# Navigation
window.location.assign("https://example.com")
window.location.replace("https://example.com")  # No history entry
window.location.reload()
```

---

## `console` API

Console output appears in the Discovery DevTools panel (Python console tab).

```python
console.log("Hello, Discovery!")
console.info("Informational message")
console.warn("Something might be wrong")
console.error("This is an error")
console.debug("Verbose debug info")
```

All messages are also sent to the browser process via IPC as
`ContentToBrowser::ConsoleMessage` with timestamp and origin information.

---

## `location` API

```python
# Current URL information
print(location.href)      # "https://example.com/path?q=1#section"
print(location.origin)    # "https://example.com"
print(location.hostname)  # "example.com"
print(location.pathname)  # "/path"
print(location.search)    # "?q=1"
print(location.hash)      # "#section"
print(location.port)      # "443"
print(location.protocol)  # "https:"

# Navigation
location.assign("https://other.com")     # Navigate (adds history entry)
location.replace("https://other.com")    # Navigate (no history entry)
location.reload()                         # Reload current page

# Update without reload
location.href = "/new-path"              # Navigate
```

---

## `history` API

```python
history.back()                           # Go back one entry
history.forward()                        # Go forward one entry
history.go(-2)                           # Go back 2 entries
history.go(1)                            # Go forward 1 entry

history.length                           # Number of entries
history.state                            # Current state object

history.pushState({"id": 42}, "", "/new-path")    # Push new entry
history.replaceState({"id": 1}, "", "/other")     # Replace current entry
```

---

## `navigator` API

```python
print(navigator.userAgent)     # "Discovery/1.0.0-alpha (Rust; Servo; PyScript)"
print(navigator.language)      # "en-US"
print(navigator.languages)     # ["en-US", "en"]
print(navigator.platform)      # "Linux x86_64"
print(navigator.cookieEnabled) # True
print(navigator.onLine)        # True (checked via IPC)
```

---

## PyScript Module

Import from `pyscript` for the standard PyScript API:

```python
from pyscript import (
    display,      # Render values to DOM elements
    when,         # @when() decorator for event handlers
    HTML,         # Wrapper for raw HTML strings
    Element,      # Pythonic DOM element wrapper
    fetch,        # Async HTTP requests
    # Global re-exports:
    document, window, console, location, history, navigator,
)
```

---

## `display()` — Rendering Values

```python
from pyscript import display, HTML

# Display plain text (auto-escaped)
display("Hello, World!", target="#output")

# Display HTML (explicit opt-in with HTML wrapper)
display(HTML("<strong>Bold!</strong>"), target="#output")

# Append vs replace
display("First", target="#box")                   # Append (default)
display("Second", target="#box", append=False)    # Replace

# Display multiple values
display("Count:", 42, "items", target="#stats")

# Works with any Python object
import json
data = {"key": "value"}
display(json.dumps(data, indent=2), target="#json-view")
```

---

## `@when()` — Event Handlers

```python
from pyscript import when

# Basic click handler
@when("click", selector="#submit-btn")
def on_submit(event):
    console.log("Clicked!")

# Async handler (can use await)
@when("click", selector="#fetch-btn")
async def on_fetch(event):
    response = await fetch("/api/data")
    data = response.json()
    display(data["message"], target="#result")

# Keyboard events
@when("keydown", selector="#search")
def on_key(event):
    if event.key == "Enter":
        search(document.querySelector("#search").value)

# Form submission
@when("submit", selector="form#login-form")
async def on_login(event):
    event.preventDefault()
    # handle form

# Load event (page ready)
@when("load", selector="body")
def on_load(event):
    console.log("Page ready!")

# Using Element instead of selector
from pyscript import Element
btn = Element("#my-btn")

@when("click", element=btn)
def handler(event): ...
```

### Supported Event Types

| Category | Events |
|---|---|
| Mouse | `click`, `dblclick`, `mousedown`, `mouseup`, `mousemove`, `mouseenter`, `mouseleave`, `mouseover`, `mouseout`, `contextmenu` |
| Keyboard | `keydown`, `keyup`, `keypress` |
| Form | `submit`, `input`, `change`, `focus`, `blur`, `reset` |
| Window | `load`, `unload`, `resize`, `scroll` |
| Touch | `touchstart`, `touchend`, `touchmove` |
| Drag | `dragstart`, `drag`, `dragend`, `drop` |
| Timer | `timer` (Discovery extension) |

---

## `fetch()` — HTTP Requests

```python
from pyscript import fetch

# GET request
async def load_data():
    response = await fetch("https://api.example.com/items")
    if response.ok:
        data = response.json()
        display(data, target="#list")
    else:
        console.error(f"HTTP {response.status}: {response.status_text}")

# POST request with JSON body
async def submit_form():
    import json
    response = await fetch("/api/submit", 
        method="POST",
        headers={"Content-Type": "application/json"},
        body=json.dumps({"name": "Alice", "score": 100})
    )
    result = response.json()
    display(result["message"], target="#status")

# Response object
response = await fetch("/api/data")
print(response.status)       # 200
print(response.status_text)  # "OK"
print(response.ok)           # True (status 200-299)
print(response.headers)      # dict of response headers

body = response.text()       # Raw text (sync, body pre-read)
body = response.json()       # Parsed JSON
body = response.bytes()      # Raw bytes
```

### CORS

All fetch requests route through the **Browser process** via IPC. The
browser process enforces CORS using the `origin_policy.rs` module:

- Same-origin requests: always allowed
- Cross-origin requests: CORS headers checked
- `no-cors` mode: response is opaque (status 0, empty body)

---

## `Element` Class

```python
from pyscript import Element

el = Element("#my-div")      # Find by CSS selector

# Properties
el.value          # input/textarea value
el.innerHTML      # HTML content
el.textContent    # Plain text content
el.id             # Element ID
el.className      # CSS class string

# Class manipulation
el.add_class("active")
el.remove_class("hidden")
el.toggle_class("visible")   # → True/False
el.has_class("active")       # → True/False

# Attributes
el.set_attribute("data-id", "42")
el.get_attribute("data-id")           # → "42"
el.remove_attribute("data-id")

# Events
el.add_event_listener("click", handler_fn)
el.remove_event_listener("click", handler_fn)
```

---

## `HTML` Class

```python
from pyscript import HTML, display

# Raw HTML string (not escaped by display())
table = HTML("""
<table>
  <tr><th>Name</th><th>Score</th></tr>
  <tr><td>Alice</td><td>95</td></tr>
</table>
""")

display(table, target="#results")
```

**Security note:** `HTML()` bypasses HTML escaping. Never pass untrusted
user input to `HTML()` — this is an XSS risk. Always escape untrusted
content before wrapping it in `HTML()`.

---

## Import Allowlist

Page scripts can import from this set of standard library modules:

```python
# Safe imports
import math, json, re, datetime, decimal, fractions
import collections, itertools, functools, operator
import copy, urllib.parse, base64, hashlib, hmac
import uuid, string, textwrap, enum, dataclasses
import abc, typing, random, statistics, numbers
import cmath, struct

# PyScript APIs
from pyscript import display, when, HTML, Element, fetch
from pyscript import document, window, console, location, history, navigator
```

**Permanently denied** (raise `ImportError` with a clear message):

```python
import os          # ImportError: 'os' is not available in Discovery page scripts
import sys         # ImportError: 'sys' is not available in Discovery page scripts
import subprocess  # ImportError: 'subprocess' is not available...
import socket      # ImportError: 'socket' is not available...
import js          # ImportError: 'js' does not exist in Discovery.
                   # Discovery uses native Python globals, not a JS bridge.
```

---

## Full Example Page

```html
<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>Discovery Demo — Todo List</title>
  <style>
    body { font-family: system-ui; max-width: 600px; margin: 40px auto; }
    .todo-item { display: flex; align-items: center; gap: 12px; padding: 8px 0; }
    .done { text-decoration: line-through; opacity: 0.5; }
  </style>
</head>
<body>
  <h1>My Todo List</h1>
  <input type="text" id="new-todo" placeholder="Add a task...">
  <button id="add-btn">Add</button>
  <ul id="todo-list"></ul>
  <p id="status"></p>

  <script type="py">
from pyscript import document, when, display, HTML

todos = []

@when("click", selector="#add-btn")
def add_todo(event):
    input_el = document.querySelector("#new-todo")
    text = input_el.value.strip()
    if not text:
        return
    todos.append({"text": text, "done": False})
    input_el.value = ""
    render_todos()

@when("keydown", selector="#new-todo")
def on_enter(event):
    if event.key == "Enter":
        add_todo(event)

def render_todos():
    list_el = document.querySelector("#todo-list")
    list_el.innerHTML = ""
    for i, todo in enumerate(todos):
        done_class = "done" if todo["done"] else ""
        list_el.innerHTML += f"""
        <li class="todo-item">
          <input type="checkbox" id="todo-{i}" {'checked' if todo['done'] else ''}>
          <label for="todo-{i}" class="{done_class}">{todo['text']}</label>
        </li>
        """
    display(f"{len([t for t in todos if not t['done']])} remaining",
            target="#status", append=False)

# Load initial state from localStorage
@when("load", selector="body")
async def on_load(event):
    import json
    saved = window.localStorage.getItem("todos")
    if saved:
        todos.extend(json.loads(saved))
        render_todos()
  </script>
</body>
</html>
```

This page uses **zero JavaScript**. No `<script type="text/javascript">`.
No CDN links. No transpiler. Pure Python, running on RustPython, backed
by Servo.

---

## Migration from JavaScript

| JavaScript | Python (Discovery) |
|---|---|
| `document.getElementById('x')` | `document.querySelector('#x')` |
| `el.addEventListener('click', fn)` | `@when("click", selector="#x")` |
| `fetch('/api').then(r => r.json())` | `data = (await fetch('/api')).json()` |
| `localStorage.setItem('k', 'v')` | `window.localStorage.setItem('k', 'v')` |
| `console.log('hello')` | `console.log('hello')` |
| `history.pushState({}, '', '/new')` | `history.pushState({}, "", "/new")` |
| `setTimeout(fn, 1000)` | `@when("timer", delay_ms=1000)` |
| `el.classList.add('x')` | `el.classList.add('x')` |
| `import { x } from './module'` | `from my_module import x` (standard Python) |
| `JSON.parse(str)` | `import json; json.loads(str)` |
| `Array.from(nodeList)` | `list(node_list)` |

See [docs/pyscript-compatibility.md](pyscript-compatibility.md) for the
complete migration guide.
