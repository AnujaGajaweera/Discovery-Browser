# webpy/storage.py
#
# Dict-like wrappers for localStorage, sessionStorage, and cookies.


class _LocalStorageProxy:
    """
    Dict-like interface to localStorage.

    storage.local["theme"] = "dark"
    theme = storage.local["theme"]
    del storage.local["old-key"]
    "theme" in storage.local
    """

    def __getitem__(self, key: str) -> str:
        import _discovery_storage as _s
        val = _s._local_get(key)
        if val is None:
            raise KeyError(key)
        return val

    def __setitem__(self, key: str, value: str) -> None:
        import _discovery_storage as _s
        _s._local_set(key, str(value))

    def __delitem__(self, key: str) -> None:
        import _discovery_storage as _s
        _s._local_remove(key)

    def __contains__(self, key: str) -> bool:
        import _discovery_storage as _s
        return _s._local_get(key) is not None

    def get(self, key: str, default=None):
        import _discovery_storage as _s
        val = _s._local_get(key)
        return val if val is not None else default

    def keys(self):
        import _discovery_storage as _s
        return _s._local_keys()

    def clear(self) -> None:
        import _discovery_storage as _s
        _s._local_clear()

    def __repr__(self) -> str:
        return "localStorage"


class _SessionStorageProxy:
    """Dict-like interface to sessionStorage."""

    def __getitem__(self, key: str) -> str:
        import _discovery_storage as _s
        val = _s._session_get(key)
        if val is None:
            raise KeyError(key)
        return val

    def __setitem__(self, key: str, value: str) -> None:
        import _discovery_storage as _s
        _s._session_set(key, str(value))

    def __delitem__(self, key: str) -> None:
        import _discovery_storage as _s
        _s._session_remove(key)

    def __contains__(self, key: str) -> bool:
        import _discovery_storage as _s
        return _s._session_get(key) is not None

    def __repr__(self) -> str:
        return "sessionStorage"


class _CookieProxy:
    """Dict-like access to cookies, with extended .set() for attributes."""

    def __getitem__(self, name: str) -> str:
        import _discovery_storage as _s
        val = _s._cookie_get(name)
        if val is None:
            raise KeyError(name)
        return val

    def __setitem__(self, name: str, value: str) -> None:
        self.set(name, value)

    def __delitem__(self, name: str) -> None:
        self.set(name, "", max_age=0)

    def __contains__(self, name: str) -> bool:
        import _discovery_storage as _s
        return _s._cookie_get(name) is not None

    def get(self, name: str, default=None):
        import _discovery_storage as _s
        val = _s._cookie_get(name)
        return val if val is not None else default

    def set(
        self,
        name: str,
        value: str,
        *,
        max_age: int = None,
        expires: str = None,
        path: str = "/",
        secure: bool = False,
        http_only: bool = False,
        same_site: str = "Lax",
    ) -> None:
        import _discovery_storage as _s
        _s._cookie_set(
            name, value,
            max_age=max_age,
            expires=expires,
            path=path,
            secure=secure,
            http_only=http_only,
            same_site=same_site,
        )

    def __repr__(self) -> str:
        return "cookies"


class _StorageNamespace:
    """Root storage namespace exposed as `storage` in webpy."""
    local   = _LocalStorageProxy()
    session = _SessionStorageProxy()
    cookies = _CookieProxy()


# Singleton exported as `from webpy import storage` or `from webpy.storage import storage`
storage = _StorageNamespace()
