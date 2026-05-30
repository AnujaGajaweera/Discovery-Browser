# webpy/events.py
#
# Brython-style event system.
# Backed by the Rust event bridge via _discovery_events IPC.


class EventObject:
    """
    Python-idiomatic event object.

    Wraps the raw Rust-dispatched event dict with Pythonic attributes.
    """

    def __init__(self, raw):
        self._raw = raw

    @property
    def type(self) -> str:
        return self._raw.get("type", "")

    @property
    def target(self):
        # Returns an Element wrapping the raw target node
        from webpy.dom import Element
        node = self._raw.get("target")
        return Element(node) if node else None

    @property
    def current_target(self):
        from webpy.dom import Element
        node = self._raw.get("currentTarget")
        return Element(node) if node else None

    @property
    def x(self) -> float:
        return float(self._raw.get("clientX", 0))

    @property
    def y(self) -> float:
        return float(self._raw.get("clientY", 0))

    @property
    def key(self) -> str:
        return self._raw.get("key", "")

    @property
    def code(self) -> str:
        return self._raw.get("code", "")

    @property
    def alt(self) -> bool:
        return bool(self._raw.get("altKey", False))

    @property
    def ctrl(self) -> bool:
        return bool(self._raw.get("ctrlKey", False))

    @property
    def shift(self) -> bool:
        return bool(self._raw.get("shiftKey", False))

    @property
    def meta(self) -> bool:
        return bool(self._raw.get("metaKey", False))

    @property
    def detail(self):
        return self._raw.get("detail", {})

    def prevent_default(self) -> None:
        if hasattr(self._raw, "preventDefault"):
            self._raw.preventDefault()

    def stop_propagation(self) -> None:
        if hasattr(self._raw, "stopPropagation"):
            self._raw.stopPropagation()

    def __repr__(self) -> str:
        return f"Event(type={self.type!r})"


class _HandlerRegistry:
    """Per-element event handler registry (backed by Rust via IPC)."""

    def __init__(self, node):
        self._node = node
        self._handlers = {}   # (event_type, handler_id) → callable

    def add(self, event_type: str, fn, once: bool = False) -> int:
        """Register fn for event_type. Returns handler id."""
        import _discovery_events as _ev

        def wrapper(raw_event):
            event = EventObject(raw_event)
            fn(event)
            if once:
                self.remove(event_type, handler_id)

        handler_id = _ev._register(event_type, self._node, wrapper)
        self._handlers[(event_type, handler_id)] = wrapper
        return handler_id

    def remove(self, event_type: str, handler_id: int) -> None:
        import _discovery_events as _ev
        _ev._unregister(handler_id)
        self._handlers.pop((event_type, handler_id), None)

    def remove_all(self, event_type: str) -> None:
        import _discovery_events as _ev
        to_remove = [
            (et, hid) for (et, hid) in list(self._handlers)
            if et == event_type
        ]
        for key in to_remove:
            _ev._unregister(key[1])
            del self._handlers[key]

    def trigger(self, event_type: str, detail=None) -> None:
        import _discovery_events as _ev
        _ev._trigger(self._node, event_type, detail or {})


class EventMixin:
    """
    Mixin that adds .on(), .off(), .once(), .trigger() to any DOM wrapper.
    """

    def __init__(self, node):
        self._ev = _HandlerRegistry(node)

    def on(self, event_type, handler=None):
        """
        Register an event handler.

        Two calling conventions:
            el.on("click", fn)          # direct
            @el.on("click")             # decorator
            el.on(["click","focus"], fn) # multiple events
        """
        if isinstance(event_type, list):
            for et in event_type:
                self.on(et, handler)
            return handler

        if handler is None:
            # Decorator form: @el.on("click")
            def decorator(fn):
                self._ev.add(event_type, fn)
                return fn
            return decorator

        self._ev.add(event_type, handler)
        return handler

    def off(self, event_type: str, handler_id: int = None) -> None:
        """Remove event handler(s). If handler_id omitted, remove all."""
        if handler_id is None:
            self._ev.remove_all(event_type)
        else:
            self._ev.remove(event_type, handler_id)

    def once(self, event_type: str, handler) -> int:
        """Register a handler that fires exactly once."""
        return self._ev.add(event_type, handler, once=True)

    def trigger(self, event_type: str, *, detail=None) -> None:
        """Fire a custom event on this element."""
        self._ev.trigger(event_type, detail)


def async_handler(fn):
    """
    Decorator that wraps an async def so it can be used as an event handler.

    Usage:
        @document["btn"].on("click")
        @async_handler
        async def on_click(event):
            data = await fetch("/api/data")
            ...
    """
    import asyncio

    def wrapper(event):
        asyncio.ensure_future(fn(event))

    wrapper.__name__ = fn.__name__
    wrapper.__wrapped__ = fn
    return wrapper
