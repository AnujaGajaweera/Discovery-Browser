# webpy/fetch.py
#
# Pythonic async fetch API — routes through Rust network layer via IPC.
# Content processes have no direct socket access.

import _discovery_fetch as _fetch_bridge


class Response:
    """
    Async response object returned by fetch().

    Attributes:
        status    int     HTTP status code
        ok        bool    True if 200-299
        headers   dict    Response headers
        url       str     Final URL (after redirects)
        redirected bool   Whether a redirect occurred
    """

    def __init__(self, raw):
        self._raw = raw
        self.status: int = raw.get("status", 0)
        self.ok: bool = 200 <= self.status < 300
        self.headers: dict = dict(raw.get("headers", []))
        self.url: str = raw.get("url", "")
        self.redirected: bool = bool(raw.get("redirected", False))
        self._body: bytes = raw.get("body", b"")

    async def text(self) -> str:
        """Decode body as UTF-8 text."""
        return self._body.decode("utf-8", errors="replace")

    async def json(self):
        """Parse body as JSON."""
        import json
        return json.loads(self._body.decode("utf-8"))

    async def bytes(self) -> bytes:
        """Return raw body bytes."""
        return self._body

    def __repr__(self) -> str:
        return f"Response(status={self.status}, url={self.url!r})"


async def fetch(
    url: str,
    *,
    method: str = "GET",
    headers: dict = None,
    body=None,
) -> Response:
    """
    Async HTTP fetch — Pythonic API, routed through Browser process.

    Args:
        url:     Target URL (absolute or relative to page origin).
        method:  HTTP method. Default "GET".
        headers: Optional dict of request headers.
        body:    Optional body. Dict is JSON-serialised automatically.
                 str and bytes sent as-is.

    Returns:
        Response object.

    Raises:
        NetworkError on connection failure, TLS error, or CORS rejection.

    Examples:
        resp = await fetch("/api/users")
        users = await resp.json()

        resp = await fetch("/api/create",
            method="POST",
            headers={"Content-Type": "application/json"},
            body={"name": "Alice"},
        )
    """
    import json as _json

    # Serialise body
    raw_body = None
    req_headers = dict(headers or {})

    if body is not None:
        if isinstance(body, dict):
            raw_body = _json.dumps(body).encode("utf-8")
            req_headers.setdefault("Content-Type", "application/json")
        elif isinstance(body, str):
            raw_body = body.encode("utf-8")
        elif isinstance(body, bytes):
            raw_body = body
        else:
            raw_body = str(body).encode("utf-8")

    raw = await _fetch_bridge._fetch(
        url,
        method=method,
        headers=list(req_headers.items()),
        body=raw_body,
    )
    return Response(raw)
