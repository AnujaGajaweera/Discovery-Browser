# webpy/router.py
#
# Client-side router supporting hash and history API navigation.


class Router:
    """
    Declarative client-side router.

    Usage:
        router = Router()

        @router.route("/")
        def home(): document["app"].html = render_home()

        @router.route("/user/:id")
        def user(id): ...

        router.start()
        router.go("/user/42")
    """

    def __init__(self, mode: str = "history"):
        """
        Args:
            mode: "history" (HTML5 pushState) or "hash" (#/path).
        """
        self._routes: list = []   # [(pattern, handler)]
        self._mode = mode
        self._started = False
        self._current: str = ""

    def route(self, pattern: str):
        """Decorator: register a handler for a URL pattern."""
        def decorator(fn):
            self._routes.append((_compile_pattern(pattern), fn, pattern))
            return fn
        return decorator

    def start(self) -> None:
        """Begin listening for navigation events."""
        if self._started:
            return
        self._started = True

        import builtins as _b
        win = _b.window

        if self._mode == "history":
            win.addEventListener("popstate", self._on_popstate)
            self._dispatch(win.location.pathname)
        else:
            win.addEventListener("hashchange", self._on_hashchange)
            self._dispatch(win.location.hash.lstrip("#") or "/")

    def go(self, path: str) -> None:
        """Navigate to a path programmatically."""
        import builtins as _b
        win = _b.window

        if self._mode == "history":
            win.history.pushState(None, "", path)
            self._dispatch(path)
        else:
            win.location.hash = path

    def back(self) -> None:
        import builtins as _b
        _b.window.history.back()

    def forward(self) -> None:
        import builtins as _b
        _b.window.history.forward()

    # ── Internal ─────────────────────────────────────────────────────────────

    def _on_popstate(self, event):
        import builtins as _b
        self._dispatch(_b.window.location.pathname)

    def _on_hashchange(self, event):
        import builtins as _b
        self._dispatch(_b.window.location.hash.lstrip("#") or "/")

    def _dispatch(self, path: str) -> None:
        self._current = path
        for (regex, param_names), handler, _ in self._routes:
            import re
            m = re.fullmatch(regex, path)
            if m:
                params = dict(zip(param_names, m.groups()))
                handler(**params)
                return
        # No route matched — call 404 handler if registered
        for (regex, param_names), handler, pattern in self._routes:
            if pattern == "*" or pattern == "404":
                handler()
                return


def _compile_pattern(pattern: str):
    """Convert '/user/:id/post/:pid' → (regex_str, ["id", "pid"])."""
    import re
    param_names = []
    def replace_param(m):
        param_names.append(m.group(1))
        return r"([^/]+)"
    regex = re.sub(r":([A-Za-z_][A-Za-z0-9_]*)", replace_param, pattern)
    return regex, param_names
