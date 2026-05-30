# Discovery Runtime Model

## Overview

Discovery defines a **deterministic, cooperative runtime model** that replaces
the JavaScript event loop with a Python-native equivalent. There are no
concurrent JavaScript tasks, no callback queues filled by V8, and no
WeakRef finalizers silently scheduling work. The runtime is fully observable
and cancellable.

---

## Process Boundary

```
┌──────────────── Browser Process ────────────────────────────────────┐
│  Tokio async executor (multi-threaded)                               │
│  ┌──────────────────────────────────────────────────────────────┐   │
│  │  Network I/O   Storage I/O   Timer manager   Permission UI   │   │
│  └──────────────────────────────────────────────────────────────┘   │
│                         ↕ IPC (serde JSON)                          │
└─────────────────────────┬───────────────────────────────────────────┘
                          │
          ┌───────────────▼───────────────┐
          │  Content Process (per origin) │
          │  ┌─────────────────────────┐  │
          │  │  Discovery Scheduler    │  │
          │  │  ┌───────────────────┐  │  │
          │  │  │ Python Task Queue │  │  │
          │  │  │ Micro Queue       │  │  │
          │  │  │ Render Sync Point │  │  │
          │  │  └───────────────────┘  │  │
          │  │  RustPython Interpreter │  │
          │  └─────────────────────────┘  │
          │  Servo Layout + WebRender     │
          └───────────────────────────────┘
```

---

## Scheduler Architecture

The `DiscoveryScheduler` in the content process manages all task sequencing.
It is **single-threaded** — one Python interpreter, one scheduler, one
Servo layout pass at a time.

### Task Types (in priority order)

| Priority | Type | Description |
|---|---|---|
| 0 | **Input tasks** | User events: click, keydown, scroll |
| 1 | **Microtasks** | Coroutine continuations, `await` resume points |
| 2 | **Macro tasks** | `setTimeout`, `setInterval`, fetch callbacks |
| 3 | **Idle tasks** | Prefetch, analytics, background work |
| 4 | **Render tasks** | Layout pass, paint, composite |

### Scheduler Loop (pseudocode)

```
loop {
    // 1. Drain all input tasks first (input prioritised)
    while let Some(task) = input_queue.pop() {
        execute_task(task);
        flush_microtasks();   // After every macro task
    }

    // 2. One macro task per iteration
    if let Some(task) = macro_queue.pop() {
        execute_task(task);
        flush_microtasks();
    }

    // 3. Render if frame budget allows
    if frame_clock.should_render() {
        servo.layout();
        webrender.paint();
        flush_dom_mutations();
        frame_clock.mark_rendered();
    }

    // 4. Idle tasks fill remaining budget
    let deadline = frame_clock.next_vsync() - RENDER_MARGIN;
    while Instant::now() < deadline {
        if let Some(task) = idle_queue.pop() {
            execute_task(task);
        } else {
            break;
        }
    }

    // 5. Sleep until next input or timer
    wait_for_wake_signal();
}
```

---

## Microtask Model

Discovery implements a microtask queue that mirrors the HTML specification's
[microtask checkpoint](https://html.spec.whatwg.org/#perform-a-microtask-checkpoint).

**Microtasks are:**
- Python coroutine resumptions (`await` continuations)
- DOM mutation observer callbacks
- Promise-like `asyncio.Future` resolutions (implemented natively)

**Microtasks are NOT:**
- `setTimeout(fn, 0)` — that is a macro task
- Network callbacks — those arrive as IPC messages → macro tasks

### Microtask Flush

After **every** macro task completes, the microtask queue is drained
completely before control returns to the macro task queue:

```python
# Page script
async def on_click(event):
    data = await fetch("/api/items")    # ← suspends here (macro task)
    items = data.json()                  # ← resumes here (microtask)
    display(items, target="#list")       # ← DOM mutation (microtask)
```

The `await fetch(...)` suspends the coroutine, sends a `NetworkRequest`
IPC message to the browser process, and yields control back to the
scheduler. When the browser process replies with a `NetworkResponse` IPC
message, the scheduler resumes the coroutine as a **microtask** in the
next scheduler tick.

---

## Python Coroutine Scheduling

RustPython coroutines are scheduled by the `DiscoveryScheduler`, not by
`asyncio`. Discovery replaces the asyncio event loop with its own.

### Coroutine Lifecycle

```
1. Page script defines:    @when("click", "#btn")
                           async def on_click(event): ...

2. User clicks #btn → Servo fires DOM event → IPC → Content process

3. Scheduler creates a new Task:
   Task { coro: on_click(event), priority: Input, handle: TaskHandle(42) }

4. Task is pushed to input_queue.

5. Scheduler pops task, creates Python generator frame,
   drives coroutine until first `await`.

6. At `await fetch(...)`:
   - Coro suspends, returns Pending
   - Scheduler records: WaitingFor::Network(RequestId(7), TaskHandle(42))
   - Sends NetworkRequest IPC to browser process

7. Browser process fetches, returns NetworkResponse IPC.

8. Scheduler receives IPC → looks up WaitingFor → resumes Task(42)
   as a microtask with the response value.

9. Coroutine runs to completion.
   DOM mutations are batched and sent to Servo.
```

### Cancellation

Every task has a `CancellationToken`. On navigation:
1. All pending tasks are cancelled
2. All `WaitingFor` entries are discarded
3. The Python VM is destroyed
4. Servo's layout tree is cleared
5. A new VM is constructed for the new origin

---

## Render Synchronization

Discovery uses a **frame scheduler** based on vsync signals from the OS.

### Frame Budget

```
Target: 60 fps → 16.67ms per frame

Frame budget allocation:
  Input processing:    2ms
  Python execution:    4ms  (watchdog kills runaway scripts)
  Layout (Servo):      5ms  (incremental)
  Paint (WebRender):   3ms
  Composite + vsync:   2ms
  Buffer:              0.67ms
```

### DOM Mutation Batching

Python scripts accumulate DOM mutations in a `DomMutationBatch`. The batch
is NOT applied to Servo immediately. Instead:

1. Python script runs and records mutations via `DomElement` methods
2. Mutations accumulate in `DomMutationBatch`
3. At the render sync point, the batch is flushed to Servo's DOM
4. Servo runs a layout pass on the mutated nodes
5. WebRender repaints affected tiles
6. GPU composites the result

This matches the browser spec: scripts see a consistent snapshot of the DOM
within a single task, and the visual update is deferred to the render step.

---

## Timer Model

Discovery's timer model replaces `setTimeout`/`setInterval` with Python-native
equivalents exposed via the `_discovery_events` native module.

All timers are managed by the **Browser process**, not the content process.
The content process requests a timer via IPC:

```
Content → Browser: TimerRequest { handle: TimerHandle(5), delay_ms: 1000, repeating: false }
Browser → Content: TimerFired(TimerHandle(5))   ← after 1000ms
```

This prevents sandbox-escaped timers — a compromised content process cannot
set arbitrary OS timers directly.

### Python API

```python
from pyscript import when

# One-shot timer (setTimeout equivalent)
@when("timer", delay_ms=1000)
def on_timer(event):
    display("1 second elapsed", target="#status")
```

---

## Navigation Teardown

When the user navigates away from a page:

```
1. ContentToBrowser::NavigationRequest(new_url) sent to browser
2. Browser sends BrowserToContent::Shutdown to content process
3. Content process:
   a. Cancels all pending tasks
   b. Drains and discards microtask queue
   c. Sends remaining console messages via IPC
   d. Calls TabPythonRuntime::destroy()
   e. Clears DomBridge
   f. Exits process
4. Browser spawns new content process for new_url origin
5. New content process:
   a. Receives BrowserToContent::Navigate(new_url)
   b. Fetches HTML via IPC
   c. Builds new TabPythonRuntime
   d. Runs <script type="py"> blocks
```

---

## Watchdog

Every Python script execution has a **16ms watchdog** (one frame budget).

If a script runs longer than 16ms without yielding:
1. Watchdog fires (via Tokio timeout on the content process side)
2. Script receives a `PythonError::ExecutionTimeout`
3. The error is sent to DevTools via `ContentToBrowser::PythonError`
4. The task is cancelled
5. The frame is rendered without the script's mutations

Async scripts (`async def`) are immune to the watchdog while suspended at
`await` — only the running (CPU) time counts.

---

## Memory Model

- **No shared memory** between Browser and Content processes
- All inter-process data crosses the IPC boundary as serialized JSON
- Python objects in RustPython are reference-counted within the VM
- When the VM is destroyed, all Python objects are freed
- Servo's DOM tree is owned by Servo — the bridge holds IDs, not pointers

---

## Determinism Guarantee

The runtime is designed to be **deterministic given the same inputs**:

- No concurrent task execution
- Timers are driven by IPC messages (controlled by browser process)
- Network responses arrive in a defined order (request ID sequence)
- DOM mutations are applied in a single batch per render frame
- No garbage collection pauses (RustPython uses ref-counting)

This makes Discovery's runtime suitable for automated testing:
stimulus → mutation → render → assert, with no race conditions.
