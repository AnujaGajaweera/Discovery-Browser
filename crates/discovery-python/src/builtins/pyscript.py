# crates/discovery-python/src/builtins/pyscript.py
#
# This file is frozen into every RustPython VM at startup.
# It implements the real PyScript API surface.
# It has ZERO dependency on any `js` module.
# `document`, `console`, etc. are the Rust globals injected by vm_builder.rs.
# They are in scope here because they are in builtins — always present.


class HTML:
    """
    PyScript-standard HTML wrapper.
    Signals to display() that the value is raw HTML, not escaped text.
    """
    def __init__(self, content: str):
        self.content = str(content)

    def __str__(self) -> str:
        return self.content

    def __repr__(self) -> str:
        return f"HTML({self.content!r})"


def display(*values, target: str = None, append: bool = True):
    """
    PyScript-standard display().

    Renders one or more values into a DOM element identified by a CSS selector.
    HTML instances are inserted as raw HTML. All other values are wrapped in <span>.

    Args:
        *values:  One or more values to display. HTML instances render as raw HTML.
        target:   CSS selector string identifying the target element. Required.
        append:   If True (default), append to existing content. If False, replace.

    Raises:
        ValueError: if target is None or no element matches the selector.
    """
    if target is None:
        raise ValueError(
            "display() requires a target= CSS selector, "
            "e.g. display('Hello', target='#output')"
        )

    el = document.querySelector(target)
    if el is None:
        raise ValueError(
            f"display(): no element found matching selector '{target}'"
        )

    parts = []
    for v in values:
        if isinstance(v, HTML):
            parts.append(v.content)
        else:
            escaped = (
                str(v)
                .replace("&", "&amp;")
                .replace("<", "&lt;")
                .replace(">", "&gt;")
            )
            parts.append(f"<span>{escaped}</span>")

    html_str = "".join(parts)

    if append:
        el.innerHTML = (el.innerHTML or "") + html_str
    else:
        el.innerHTML = html_str


def when(event_type: str, selector: str = None, element=None):
    """
    PyScript-standard @when decorator.

    Registers a Python callable as a DOM event handler.
    Backed by the Rust event bridge — no JS involved.

    Usage:
        @when("click", selector="#my-btn")
        def handler(event): ...

        @when("load", selector="body")
        async def on_load(event): ...

    Args:
        event_type:  DOM event name: "click", "load", "keydown", "submit", etc.
        selector:    CSS selector string identifying the target element(s).
        element:     Alternative to selector: pass an Element instance directly.
    """
    if selector is None and element is None:
        raise ValueError("when() requires either selector= or element=")

    def decorator(fn):
        _discovery_events._register(event_type, selector, element, fn)
        return fn

    return decorator


class Element:
    """
    PyScript-standard Element.

    Wraps a DOM element by CSS selector. Provides a Pythonic interface
    for reading and mutating DOM state.

    Backed by Rust ServoNodeRef — no JS proxy involved.
    """
    def __init__(self, selector: str):
        node = document.querySelector(selector)
        if node is None:
            raise ValueError(
                f"Element: no element found matching '{selector}'"
            )
        self._node = node
        self.selector = selector

    @property
    def value(self) -> str:
        return self._node.value

    @value.setter
    def value(self, v: str):
        self._node.value = str(v)

    @property
    def innerHTML(self) -> str:
        return self._node.innerHTML

    @innerHTML.setter
    def innerHTML(self, v: str):
        self._node.innerHTML = str(v)

    @property
    def textContent(self) -> str:
        return self._node.textContent

    @textContent.setter
    def textContent(self, v: str):
        self._node.textContent = str(v)

    @property
    def id(self) -> str:
        return self._node.id

    @property
    def className(self) -> str:
        return self._node.className

    def add_class(self, cls: str) -> None:
        self._node.classList.add(cls)

    def remove_class(self, cls: str) -> None:
        self._node.classList.remove(cls)

    def toggle_class(self, cls: str) -> bool:
        return self._node.classList.toggle(cls)

    def has_class(self, cls: str) -> bool:
        return self._node.classList.contains(cls)

    def set_attribute(self, name: str, value: str) -> None:
        self._node.setAttribute(name, str(value))

    def get_attribute(self, name: str):
        return self._node.getAttribute(name)

    def remove_attribute(self, name: str) -> None:
        self._node.removeAttribute(name)

    def add_event_listener(self, event_type: str, handler) -> None:
        self._node.addEventListener(event_type, handler)

    def remove_event_listener(self, event_type: str, handler) -> None:
        self._node.removeEventListener(event_type, handler)

    def __repr__(self) -> str:
        return f"Element({self.selector!r})"


async def fetch(url: str, **options):
    """
    PyScript-standard fetch().

    Performs an async HTTP request. Routes through the Rust network layer
    in the Browser process via IPC. Content processes have no direct socket
    access.

    Args:
        url:      The URL to request.
        **options: method, headers (dict), body (str|bytes)

    Returns:
        A Response object with .json(), .text(), .status, .ok, .headers

    Raises:
        NetworkError: on connection failure, TLS error, or CORS rejection.
    """
    return await _discovery_fetch._fetch(url, options)


# ── Re-export globals for `from pyscript import document` pattern ────────
#
# vm_builder.rs injects these into builtins under their plain names.
# We retrieve them here so they are also accessible as pyscript module
# attributes, supporting `from pyscript import document`.
#
import builtins as _builtins

document  = _builtins.document
window    = _builtins.window
console   = _builtins.console
location  = _builtins.location
history   = _builtins.history
navigator = _builtins.navigator
