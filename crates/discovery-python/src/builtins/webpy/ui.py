# webpy/ui.py
#
# Component base class for reusable UI components.

import uuid
from webpy.reactive import State, watch


class Component:
    """
    Base class for reusable WebPy UI components.

    Subclass and override:
        setup()   — initialise State objects
        render()  — return HTML string for initial DOM
        mount()   — attach event listeners, set up watches

    Usage:
        class Counter(Component):
            def setup(self):
                self.count = State(0)

            def render(self) -> str:
                return f'''
                <div>
                    <button id="{self.id}-dec">−</button>
                    <span   id="{self.id}-val">{self.count.value}</span>
                    <button id="{self.id}-inc">+</button>
                </div>'''

            def mount(self):
                from webpy import document
                document[f"{self.id}-inc"].on("click",
                    lambda e: setattr(self.count, "value",
                                      self.count.value + 1))

                @watch(self.count)
                def update(val, _):
                    document[f"{self.id}-val"].text = str(val)

        Counter().mount_into(document["app"])
    """

    def __init__(self, *, target: str = None):
        """
        Args:
            target: Optional CSS selector string identifying the mount point.
                    Can also be provided via mount_into().
        """
        self.id: str = f"wp-{uuid.uuid4().hex[:8]}"
        self._target = target
        self._mounted = False
        self.setup()

    # ── Lifecycle hooks ──────────────────────────────────────────────────────

    def setup(self) -> None:
        """Override: initialise State objects and instance variables."""

    def render(self) -> str:
        """Override: return the HTML string for this component's root."""
        return f'<div id="{self.id}"></div>'

    def mount(self) -> None:
        """Override: attach events, set up reactive watches after render."""

    def unmount(self) -> None:
        """Override: teardown — called when component is removed from DOM."""

    # ── Public API ───────────────────────────────────────────────────────────

    def mount_into(self, parent) -> "Component":
        """
        Render and mount the component into a parent Element.

        Args:
            parent: A webpy.dom.Element (or raw node).
        """
        if self._mounted:
            return self

        html = self.render()
        parent.html = html

        self.mount()
        self._mounted = True
        return self

    def destroy(self) -> None:
        """Remove the component's root element from the DOM."""
        from webpy import document
        try:
            el = document[self.id]
            el.remove()
        except KeyError:
            pass
        self.unmount()
        self._mounted = False

    def update(self) -> None:
        """Re-render the component in place (non-reactive full re-render)."""
        from webpy import document
        try:
            root = document[self.id]
            root.html = self.render()
            self.mount()
        except KeyError:
            pass

    @property
    def mounted(self) -> bool:
        return self._mounted

    def __repr__(self) -> str:
        return f"{type(self).__name__}(id={self.id!r}, mounted={self._mounted})"
