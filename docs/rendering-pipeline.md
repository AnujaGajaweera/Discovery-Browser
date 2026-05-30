# Discovery Rendering Pipeline

## Overview

Discovery's rendering pipeline is built on **Servo** (layout + style) and
**WebRender** (GPU compositing). SpiderMonkey has been permanently excised —
there is no JavaScript engine in the binary. The scripting layer is
RustPython, and the DOM mutation path runs Rust-to-Rust.

---

## Pipeline Stages

```
┌──────────────────────────────────────────────────────────────────────┐
│                     RENDERING PIPELINE                               │
│                                                                      │
│  HTML bytes                                                          │
│      │                                                               │
│      ▼                                                               │
│  ┌──────────────────────┐                                            │
│  │  HTML5 Parser        │  html5ever / Servo parser                 │
│  │  (html5ever)         │  Produces DOM tree                        │
│  └──────────────────────┘                                            │
│      │                                                               │
│      ▼                                                               │
│  ┌──────────────────────┐                                            │
│  │  CSS Parser          │  cssparser / style crate                  │
│  │  (cssparser)         │  Produces StyleSheet                      │
│  └──────────────────────┘                                            │
│      │                                                               │
│      ▼                                                               │
│  ┌──────────────────────┐                                            │
│  │  Style Resolution    │  Selector matching, cascade, inheritance  │
│  │  (style crate)       │  Produces ComputedStyle per node         │
│  └──────────────────────┘                                            │
│      │                                                               │
│      ▼                                                               │
│  ┌──────────────────────┐    Python scripts run here.               │
│  │  Script Intercept    │    <script type="py"> → RustPython        │
│  │  (discovery-servo)   │    <script type="text/javascript"> → BLOCK│
│  └──────────────────────┘                                            │
│      │                                                               │
│      ▼                                                               │
│  ┌──────────────────────┐                                            │
│  │  Layout Engine       │  Block/inline/flex/grid layout            │
│  │  (Servo layout)      │  Produces LayoutBox tree                 │
│  └──────────────────────┘                                            │
│      │                                                               │
│      ▼                                                               │
│  ┌──────────────────────┐                                            │
│  │  Display List Build  │  Converts layout boxes to display items  │
│  │  (WebRender API)     │  Produces DisplayListBuilder              │
│  └──────────────────────┘                                            │
│      │                                                               │
│      ▼                                                               │
│  ┌──────────────────────┐                                            │
│  │  GPU Composition     │  WebRender + wgpu backend                 │
│  │  (WebRender + wgpu)  │  Vulkan / Metal / D3D12                   │
│  └──────────────────────┘                                            │
│      │                                                               │
│      ▼                                                               │
│  Screen pixels (vsync-synchronized)                                  │
└──────────────────────────────────────────────────────────────────────┘
```

---

## HTML Parsing

Discovery uses Servo's `html5ever` parser, which conforms to the
[WHATWG HTML5 parsing specification](https://html.spec.whatwg.org/multipage/parsing.html).

Key properties:
- **Streaming parser** — begins constructing the DOM before the full
  document arrives
- **Error recovery** — handles malformed HTML per the spec
- **Character encoding** — UTF-8 native; BOM detection; `<meta charset>` support
- **Script interception** — every `<script>` element is routed through
  `discovery-servo/src/script_intercept.rs` before any execution

### Script Intercept

```rust
// discovery-servo/src/script_intercept.rs
pub fn evaluate_script_element(
    script_type: Option<&str>,
    inline_text: Option<&str>,
    src_url: Option<&str>,
) -> ScriptDisposition {
    match script_type {
        "py" | "text/python" | "application/python" => ExecutePython { .. }
        "text/javascript" | "module" | "" => Blocked { reason: JavaScript }
        other => Blocked { reason: UnknownType(other) }
    }
}
```

**JavaScript is blocked at parse time**, not at runtime. There is no path
from `<script type="text/javascript">` to any executor. The JS engine
is simply not compiled into the binary.

---

## CSS & Style

Discovery uses Servo's style crate, which implements:
- **Selector matching** — full CSS Selectors Level 4
- **Cascade** — author, user, user-agent origins
- **Inheritance** — per CSS specification
- **Custom properties** (CSS variables)
- **Media queries** — responsive design support
- **Animations & transitions** — via WebRender animation infrastructure

Stylesheets are processed in parallel using Servo's parallel style resolution.

---

## Layout Engine

Servo's layout engine produces a **box tree** from the styled DOM.

Supported layout modes:
- Block layout (normal flow)
- Inline layout
- Flexbox (`display: flex`)
- Grid (`display: grid`) — partial support
- Positioned layout (`position: absolute/fixed/sticky`)
- Float layout

### Incremental Layout

Discovery uses **incremental layout** — when Python scripts mutate the DOM,
only the **dirty subtrees** are re-laid-out. Unaffected subtrees reuse
cached layout results. This is critical for performance when scripts update
a small portion of a large page.

Dirty tracking:
1. Python DOM mutation → `DomMutationRecord` recorded in `DomMutationBatch`
2. At render sync point, batch is flushed to Servo
3. Servo marks affected nodes as dirty
4. Layout re-runs on dirty subtrees only
5. Clean subtrees serve cached results

---

## WebRender Integration

WebRender is a GPU-based compositor developed by Mozilla for Firefox.

Discovery uses WebRender via the `wgpu` backend, providing:
- **Vulkan** on Linux (primary)
- **Metal** on macOS
- **DirectX 12** on Windows
- **Software fallback** (SwANGLE) for systems without GPU support

### Render Frame Sequence

```
1. Layout produces LayoutBox tree
2. Display list builder walks LayoutBox tree:
   - Produces DrawRect, DrawText, DrawImage, ClipRect commands
   - Groups items by stacking context (z-index, opacity, transform)
3. DisplayList sent to WebRender transaction
4. WebRender builds command buffer for GPU:
   - Texture atlas for glyphs
   - Texture cache for images
   - Tile-based invalidation
5. GPU executes command buffer
6. Swap buffers at vsync
```

### GPU Compositing

WebRender uses a tile-based compositing model:
- The page is divided into **tiles** (typically 256×256 pixels)
- Only **dirty tiles** are re-rasterized per frame
- Clean tiles are composited from the texture cache
- Transforms, opacity, and filters run on the GPU (no software fallback
  for these operations)

### vsync

Discovery targets **60 fps** (16.67ms frame budget). The frame scheduler
queries the system vsync signal:

```rust
// discovery-ui/src/lib.rs (planned)
fn vsync_loop(frame_fn: impl Fn()) {
    loop {
        let next_vsync = DisplayLink::next_vsync();
        sleep_until(next_vsync - RENDER_PREPARE_TIME);
        frame_fn(); // layout + paint + composite
        sleep_until(next_vsync);
        swap_buffers();
    }
}
```

### GPU Crash Recovery

If WebRender's GPU context is lost (driver crash, TDR, sleep/resume):

1. `wgpu` reports `DeviceLost` error
2. Discovery re-creates the GPU device and swap chain
3. WebRender re-uploads all texture data
4. Page is re-rendered from the existing layout tree (no reload needed)
5. User sees a brief blank frame, then the page restores

---

## Text Rendering

Discovery uses Servo's font system:
- **Font loading** — system fonts via platform APIs (`fontconfig` on Linux,
  CoreText on macOS, DirectWrite on Windows)
- **Font fallback** — Unicode character → best available font
- **Subpixel rendering** — LCD antialiasing where supported
- **Glyph cache** — WebRender texture atlas, LRU eviction

---

## Image Decoding

Images are decoded **asynchronously** to avoid blocking the render pipeline:

1. Servo encounters `<img src="photo.jpg">`
2. Content process requests image via IPC → browser process fetches
3. Browser process fetches image bytes, decodes in background thread
4. Decoded RGBA pixels sent back via IPC
5. Content process uploads to WebRender texture
6. Next frame renders the image

Supported formats: JPEG, PNG, WebP, GIF (first frame), SVG, AVIF (planned).

---

## Scrolling

Discovery implements **threaded scrolling** — scroll events bypass the
Python scheduler and are handled directly by WebRender's compositor:

1. OS sends scroll event to compositor thread
2. Compositor thread applies scroll offset to WebRender scroll layer
3. WebRender composites at new scroll position
4. No layout re-run, no Python execution

This achieves **60fps scrolling** even if the page's Python scripts are
temporarily busy.

Python `@when("scroll")` handlers fire asynchronously, after the visual
scroll update has already been committed.

---

## Animations

CSS animations and transitions run entirely on the **GPU thread** via
WebRender's animation infrastructure:
- `opacity`, `transform`, `clip-path` → GPU compositing, 60fps guaranteed
- `color`, `border-radius`, `width/height` → layout required, may drop frames

Python-driven animations should use `transform` and `opacity` for smooth
60fps performance.

---

## Memory Management

| Resource | Owner | Lifetime |
|---|---|---|
| DOM tree | Servo (content process) | Tab open → close |
| Layout cache | Servo (content process) | Navigation |
| GPU textures | WebRender (content process) | Frame → frame (LRU) |
| Python objects | RustPython VM | VM lifetime (origin) |
| Image cache | Browser process | Cross-tab, LRU eviction |
| Font glyphs | WebRender atlas | Content process lifetime |

---

## Rendering Crate Map

```
discovery-servo/
├── embedding.rs        ← Servo initialisation, window handle setup
├── dom_bridge.rs       ← Python ↔ Servo DOM mutation bridge
├── event_bridge.rs     ← Servo DOM events → Python handlers
├── script_intercept.rs ← JS firewall, Python script routing
└── pipeline.rs         ← WebRender frame submission

discovery-ui/
├── lib.rs              ← wgpu device, surface, swap chain
├── tab_bar.rs          ← Tab strip rendering
├── toolbar.rs          ← Navigation controls
├── url_bar.rs          ← Address bar with security indicator
└── devtools.rs         ← DevTools panel (Python console, DOM tree)
```
