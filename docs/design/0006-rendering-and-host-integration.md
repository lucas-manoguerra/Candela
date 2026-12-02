# ADR 0006: Rendering backends and host-framework integration

- Status: accepted
- Decision priority: balanced (performance, portability, maintainability)

## Context

Candela must render efficiently as a standalone chart and embed into Rust-native UI frameworks without requiring those frameworks to adopt Candela's window/event-loop provider. Two independent integration concerns must remain separate:

1. **Rendering:** how chart primitives become pixels and how those pixels reach the host's composition pipeline.
2. **Platform and input:** who owns the window, event loop, lifecycle, input devices, DPI, focus, and frame scheduling.

A framework may expose a compatible GPU device or render pass, expose only an image/texture import path, or expose only CPU-side painting. Some frameworks own a non-wgpu graphics stack. Therefore, a single mandatory rendering integration cannot provide both high performance and broad compatibility.

Candela's existing framework-independent core boundary (ADR 0001) remains authoritative: chart semantics and scene composition must not depend on a specific UI toolkit or graphics API.

## Decision

Adopt a two-path rendering architecture, behind Candela-owned contracts:

### Path A — shared-GPU integration (preferred fast path)

- Provide a wgpu-based renderer as the first GPU implementation candidate.
- Where the host can safely share compatible wgpu resources, render into a host-provided render pass/target or expose a Candela-owned texture view for host composition.
- Define explicit compatibility requirements for adapter/device, formats, sample count, alpha mode, texture usage, synchronization, and resource lifetime.
- Keep direct wgpu types in an optional integration crate or feature-specific API; do not make them requirements of the core crate's stable API.
- Do not promise zero-copy interop with arbitrary frameworks or graphics APIs. Cross-API GPU sharing is platform- and framework-specific and must be capability-detected.

### Path B — offscreen integration (portable fallback)

- Render without owning a native window or event loop.
- Support an offscreen GPU texture for hosts that can import/sample it, and a CPU pixel-buffer output for hosts that cannot share GPU resources.
- Specify pixel format, row stride, dimensions, alpha convention, color space, ownership, synchronization, and frame revision in the output contract.
- Treat readback and cross-device/API copies as explicit costs. Avoid implicit synchronous GPU readback on the interactive hot path.
- This path is the compatibility baseline, not a claim that every host can consume every GPU texture directly.

### Standalone application path

- Provide an optional Winit + wgpu adapter/example for applications that want Candela to supply a conventional desktop window and event integration.
- Winit owns only the standalone window/event-loop adapter. It is not required by the core, renderer contracts, or embedded integrations.
- The standalone adapter composes the same core, renderer, and normalized input contracts used by embedded hosts.

## Candela-owned contracts

The implementation should converge on the following conceptual interfaces (names are illustrative until API review):

- `ChartRenderer`: consumes a revisioned, renderer-neutral scene and produces a frame.
- `RenderTarget`: describes host-owned render pass, texture, offscreen target, or CPU buffer without transferring ownership ambiguously.
- `FrameOutput`: reports dimensions, pixel format/stride where relevant, frame revision, and completion/synchronization state.
- `HostInputEvent` / `PlatformInput`: normalized pointer, wheel, touch, keyboard, focus, resize, scale-factor, visibility, and lifecycle events.
- `ViewportMetrics`: logical and physical dimensions, scale factor, and coordinate conversion contract.
- `FrameScheduler`: host-driven invalidation/request-redraw contract; Candela must not create a competing event loop for embedded use.
- `TextEngine`: explicit shaping, measurement, fallback, and rasterization capability; text behavior must be testable independently of a window provider.

These contracts must define ownership, threading, reentrancy, error behavior, coordinate units, and resource lifetime before becoming public API. Prefer host-driven `handle_event` / `render` / `needs_redraw` style integration over callbacks that secretly schedule work on an unknown executor.

## Candidate technology evaluation

| Candidate | Strengths | Risks / limits | Role |
|---|---|---|---|
| wgpu | Rust-native GPU abstraction; explicit resources; supports multiple native and web backends | Host must expose compatible wgpu resources for direct sharing; backend/device constraints; async device setup | Primary GPU renderer candidate and shared-GPU fast path |
| Winit | Cross-platform window and input/event-loop integration; common Rust ecosystem | Not a renderer; event loop is application-scoped; cannot be imposed on embedded hosts | Optional standalone platform adapter |
| SDL3 | Broad platform/window/input facilities and mature ecosystem | C library/bindings and its own lifecycle model; still not a universal embedded-host contract | Alternative standalone adapter only if Winit proves insufficient |
| GLFW | Small window/context layer | Primarily a window/context path; less aligned with broad native host embedding | Not selected as default |
| softbuffer | Simple CPU-buffer presentation | Presentation helper, not a chart scene renderer or universal framework bridge | Prototype option for CPU-buffer standalone output |
| tiny-skia | Deterministic CPU 2D rasterization and useful fallback candidate | CPU-bound for dense scenes; text needs a separate solution | CPU renderer candidate for offscreen fallback |
| Vello | Modern 2D vector rendering candidate | GPU feature/compute and maturity/performance must be measured against chart workloads | Benchmark candidate, not architectural dependency |
| COSMIC Text | Rust text shaping/layout/font fallback ecosystem | Font environment and integration need explicit determinism; text raster integration remains work | Text engine candidate |

No candidate is accepted solely on ecosystem popularity. Production choices require capability tests, licensing/dependency review, target coverage, and reproducible benchmarks.

## Alternatives considered

- **One mandatory wgpu renderer:** rejected because it excludes or complicates hosts that cannot share wgpu resources.
- **CPU/offscreen only:** rejected as the sole path because dense real-time charts need a GPU fast path where available.
- **Winit as the universal host abstraction:** rejected because embedded frameworks already own their event loops and native lifecycle.
- **SDL3 as the universal provider:** rejected because replacing one mandatory provider with another does not solve host ownership/interoperability.
- **Implement all native windowing and GPU backends ourselves:** rejected due to large platform, driver, security, and maintenance burden.
- **Allow arbitrary third-party renderers without a Candela contract:** rejected because it delegates frame semantics, resource lifetime, and behavior to incompatible providers.

## Consequences

- Candela owns chart behavior, normalized input semantics, scene revisions, invalidation, and integration contracts.
- Hosts retain ownership of their UI framework, event loop, window, and frame scheduling when embedded.
- Shared GPU is an optimization; offscreen is the compatibility baseline.
- A host that cannot share wgpu resources can still integrate through offscreen CPU output, with a documented copy/readback cost.
- Renderer and platform adapters remain replaceable, separately testable, and outside the chart domain core.
- Performance claims must include end-to-end host integration cost, not only renderer microbenchmarks.

## Validation required before implementation is considered complete

- At least one shared-wgpu host integration and one offscreen host integration compile and run.
- CPU-buffer output has deterministic format, stride, alpha, and ownership tests.
- Normalized input conformance tests run without a native window.
- Resize, fractional DPI, focus, pointer capture/loss, wheel units, touch/pinch, and lifecycle are covered.
- Benchmarks compare shared-GPU, offscreen-GPU, and CPU-buffer paths, including copies/readback and frame latency.
- The same chart behavior and visual conformance fixtures pass across supported paths.

## References

- https://wgpu.rs/
- https://docs.rs/winit/latest/winit/
- https://docs.rs/tiny-skia/latest/tiny_skia/
- https://docs.rs/softbuffer/latest/softbuffer/
- https://github.com/linebender/vello
- https://github.com/pop-os/cosmic-text
- https://www.libsdl.org/
- https://www.glfw.org/

## Text integration note

Text shaping and measurement must work without a GPU. A wgpu-only glyph renderer may be used as an optional adapter, but cannot become the core text contract. See [ADR 0007](0007-text-layout-and-glyph-rendering.md) for the text pipeline and Glyphon/COSMIC Text evaluation.
