# webpy/timer.py
#
# Timer utilities: after(), every(), cancel(), run()

import asyncio

_handles: dict = {}
_next_id: list = [1]


def _new_id() -> int:
    hid = _next_id[0]
    _next_id[0] += 1
    return hid


def after(delay_ms: int, fn) -> int:
    """
    Call fn once after delay_ms milliseconds.

    Returns a handle that can be passed to cancel().

    Usage:
        h = after(1000, lambda: document["msg"].text = "Done!")
        cancel(h)
    """
    hid = _new_id()

    async def _task():
        await asyncio.sleep(delay_ms / 1000.0)
        if hid in _handles:
            fn()
            _handles.pop(hid, None)

    task = asyncio.ensure_future(_task())
    _handles[hid] = task
    return hid


def every(interval_ms: int, fn) -> int:
    """
    Call fn repeatedly every interval_ms milliseconds.

    Returns a handle that can be passed to cancel().

    Usage:
        h = every(500, update_clock)
        cancel(h)
    """
    hid = _new_id()

    async def _task():
        while hid in _handles:
            await asyncio.sleep(interval_ms / 1000.0)
            if hid in _handles:
                fn()

    task = asyncio.ensure_future(_task())
    _handles[hid] = task
    return hid


def cancel(handle: int) -> None:
    """Cancel a timer created by after() or every()."""
    task = _handles.pop(handle, None)
    if task is not None:
        task.cancel()


def run(coro) -> None:
    """
    Launch a coroutine from synchronous context.

    Usage:
        async def load():
            resp = await fetch("/api/data")
            ...

        run(load())
    """
    asyncio.ensure_future(coro)
