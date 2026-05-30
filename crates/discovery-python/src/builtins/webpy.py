# crates/discovery-python/src/builtins/webpy.py
#
# WebPy — Discovery Browser's Python-first web programming framework.
#
# Frozen into every RustPython VM at startup. Re-exports all sub-modules
# so page authors can write:
#
#   from webpy import display, when, Element, fetch, HTML, State, Router
#
# All globals (document, window, console, location, history, navigator)
# are Rust objects injected into builtins by vm_builder.rs.
# There is ZERO dependency on `js`. There never will be.

from webpy.dom import Element, DocumentProxy
from webpy.events import EventMixin, when
from webpy.fetch import fetch, Response
from webpy.reactive import State, computed, effect
from webpy.router import Router, route
from webpy.storage import LocalStorage, SessionStorage
from webpy.timer import Timer, interval, timeout, cancel_timer
from webpy.ui import Component, render

import builtins as _builtins

# ── Top-level globals (also accessible via sub-modules) ───────────────────────
document  = _builtins.document
window    = _builtins.window
console   = _builtins.console
location  = _builtins.location
history   = _builtins.history
navigator = _builtins.navigator


class HTML:
    """
    Marks a string as raw HTML for display().
    Values wrapped in HTML() are inserted as-is, not escaped.
    """
    def __init__(self, content: str):
        self.content = str(content)

    def __str__(self) -> str:
        return self.content

    def __repr__(self) -> str:
        return f"HTML({self.content!r})"


def display(*values, target: str = None, append: bool = True):
    """
    Render one or more Python values into a DOM element.

    Args:
        *values:  Values to render. HTML instances are raw; everything else is
                  HTML-escaped and wrapped in <span>.
        target:   Required CSS selector identifying the element to write into.
        append:   If True (default) append to existing content. If False, replace.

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


__version__ = "1.0.0"
__all__ = [
    "HTML", "display", "when", "fetch", "Response",
    "Element", "DocumentProxy",
    "State", "computed", "effect",
    "Router", "route",
    "LocalStorage", "SessionStorage",
    "Timer", "interval", "timeout", "cancel_timer",
    "Component", "render",
    "document", "window", "console", "location", "history", "navigator",
]
