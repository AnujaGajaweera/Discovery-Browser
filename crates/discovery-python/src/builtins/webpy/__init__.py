# webpy/__init__.py
#
# WebPy — Discovery Browser's Python-first web programming framework.
# "PyScript architecture. Brython-style Pythonic frontend experience."
#
# Primary import patterns:
#   from webpy import document, fetch, async_handler, HTML, display
#   from webpy import State, computed, watch, bind
#   from webpy import after, every, cancel, run
#   from webpy.reactive import State, computed, watch, bind
#   from webpy.router import Router
#   from webpy.ui import Component

from webpy.dom import DocumentProxy, Element, NodeList
from webpy.events import async_handler
from webpy.fetch import fetch, Response
from webpy.reactive import State, computed, watch, bind, effect
from webpy.router import Router
from webpy import storage
from webpy.timer import after, every, cancel, run

import builtins as _builtins

# ── Browser globals — wrapped with Pythonic proxies ───────────────────────────
#
# The Rust vm_builder injects raw `document`, `window`, etc. into builtins.
# We wrap `document` in a DocumentProxy so `document["id"]` syntax works.

document  = DocumentProxy(_builtins.document)
window    = _builtins.window
console   = _builtins.console
location  = _builtins.location
history   = _builtins.history
navigator = _builtins.navigator


# ── HTML marker ───────────────────────────────────────────────────────────────

class HTML:
    """
    Marks a string as raw HTML.

    Used anywhere WebPy accepts content — display(), Component.render(), etc.
    Values wrapped in HTML() are inserted as-is, without HTML-escaping.

    Usage:
        document["out"].html = HTML("<b>bold</b>").content
        # or more commonly, just assign directly:
        document["out"].html = "<b>bold</b>"
    """
    def __init__(self, content: str):
        self.content = str(content)

    def __str__(self) -> str:
        return self.content

    def __repr__(self) -> str:
        return f"HTML({self.content!r})"


# ── display() — render values into the DOM ────────────────────────────────────

def display(*values, target: str = None, append: bool = True):
    """
    Render Python values into a DOM element identified by a CSS selector.

    HTML() instances are inserted as raw markup. All other values are
    HTML-escaped and wrapped in <span>.

    Args:
        *values:  One or more values to render.
        target:   Required CSS selector, e.g. ``target="#output"``.
        append:   Append to existing content (True, default) or replace (False).

    Raises:
        ValueError: if target is None or no element matches the selector.

    Usage:
        display("Hello!", target="#out")
        display(HTML("<b>Bold</b>"), target="#out", append=False)
    """
    if target is None:
        raise ValueError(
            "display() requires target=, e.g. display('Hi', target='#out')"
        )
    el = _builtins.document.querySelector(target)
    if el is None:
        raise ValueError(f"display(): no element matches selector '{target}'")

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
    # DOM
    "document", "window", "console", "location", "history", "navigator",
    "Element", "NodeList",
    # Content
    "HTML", "display",
    # Network
    "fetch", "Response", "async_handler",
    # Reactivity
    "State", "computed", "watch", "bind", "effect",
    # Sub-modules (importable as namespaces)
    "storage", "Router",
    # Timer
    "after", "every", "cancel", "run",
]
