# webpy/reactive.py
#
# Reactive state system: State, computed(), watch(), bind()


class _Watcher:
    """Internal dependency tracker."""
    _current = None    # currently-executing computed/watch context

    @classmethod
    def track(cls, state_obj):
        if cls._current is not None:
            cls._current._deps.add(state_obj)


_watchers: dict = {}      # State id → list of watcher callbacks
_computed_cache: dict = {}


class State:
    """
    Reactive state container.

    Usage:
        count = State(0)
        count.value = 5
        print(count.value)   # 5
    """

    def __init__(self, initial):
        self._value = initial
        self._id = id(self)
        _watchers[self._id] = []

    @property
    def value(self):
        _Watcher.track(self)
        return self._value

    @value.setter
    def value(self, new_val):
        old_val = self._value
        if new_val != old_val:
            self._value = new_val
            self._notify(new_val, old_val)

    def _notify(self, new_val, old_val):
        for cb in list(_watchers.get(self._id, [])):
            cb(new_val, old_val)

    def _add_watcher(self, cb):
        _watchers.setdefault(self._id, []).append(cb)

    def _remove_watcher(self, cb):
        watchers = _watchers.get(self._id, [])
        if cb in watchers:
            watchers.remove(cb)

    def __repr__(self) -> str:
        return f"State({self._value!r})"


class _Computed:
    """
    Auto-tracking computed value.

    Re-evaluates fn() whenever any State it read during the last
    evaluation changes.
    """

    def __init__(self, fn):
        self._fn = fn
        self._deps: set = set()
        self._value = self._evaluate()

    def _evaluate(self):
        prev = _Watcher._current
        _Watcher._current = self
        try:
            return self._fn()
        finally:
            _Watcher._current = prev

    def _recompute(self, *_):
        old = self._value
        new = self._evaluate()
        self._value = new

    @property
    def value(self):
        return self._value

    def __repr__(self) -> str:
        return f"Computed({self._value!r})"


def computed(fn) -> _Computed:
    """
    Create an auto-tracking computed value.

    Usage:
        name  = State("Alice")
        greet = computed(lambda: f"Hello, {name.value}!")
        print(greet.value)   # "Hello, Alice!"
    """
    c = _Computed(fn)
    # Subscribe to all deps discovered during first evaluation
    for dep in c._deps:
        dep._add_watcher(c._recompute)
    return c


def watch(state_obj: State):
    """
    Decorator factory — call callback when state_obj changes.

    Usage:
        @watch(count)
        def on_count(new_val, old_val):
            document["counter"].text = str(new_val)
    """
    def decorator(fn):
        state_obj._add_watcher(fn)
        return fn
    return decorator


def effect(fn):
    """
    Run fn() immediately, auto-tracking every State it reads.
    Re-runs fn() whenever any of those States change.

    Usage:
        count = State(0)
        name  = State("Alice")

        @effect
        def _():
            document["greeting"].text = f"Hello {name.value}, count={count.value}"
        # Runs immediately, then again whenever name or count changes.
    """
    tracker = _Computed(fn)
    for dep in tracker._deps:
        dep._add_watcher(lambda *_: fn())
    return fn


def bind(element, state_obj: State) -> None:
    """
    Two-way bind a form element to a State.

    - When state changes, element value updates.
    - When user edits the element, state updates.

    Usage:
        bind(document["name-input"], name)
    """
    # State → element
    @watch(state_obj)
    def _update_element(new_val, _):
        element.value = str(new_val)

    # Element → state (on input event)
    @element.on("input")
    def _update_state(event):
        state_obj.value = event.target.value

    # Initialise element with current state value
    element.value = str(state_obj.value)
