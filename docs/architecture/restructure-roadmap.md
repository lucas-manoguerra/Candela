# Chart engine restructuring roadmap

This document coordinates issues #71 (public Rust API and architecture) and #74 (Lightweight Charts v5.3.0 parity inventory). It is an implementation plan, not a claim that the proposed architecture or parity is already complete.

## Goals

- Make the public Rust API simple while keeping internal ownership explicit.
- Modularize the engine around stable subsystem contracts.
- Preserve renderer and host-framework independence.
- Support both shared-GPU rendering and offscreen integration.
- Let any compatible Rust-native UI framework retain ownership of its event loop, window, lifecycle, and frame scheduling.
- Add extension points for custom series, primitives, formatters, and renderers.
- Measure performance before optimizing and prevent regressions with repeatable benchmarks.
- Track behavioral parity against the pinned Lightweight Charts v5.3.0 baseline.

## Target subsystem map

| Subsystem | Owns | Must not own |
|---|---|---|
| API facade | Chart builder/handle, typed series handles, options, errors, prelude | Internal registries, GPU resources |
| Data/model | Series data, shared time domain, panes, IDs, validation | Window/event loop |
| Data updates | set_data/update/history semantics, revisions, bounded mutation | Rendering |
| Scales/autoscale | Time/price transforms, visible ranges, autoscale policies | Host pixels outside explicit transforms |
| Layout/axes | Pane allocation, gutters, ticks, label placement contracts | Font rasterization |
| Interaction | Normalized input events, gestures, crosshair, selection, navigation | OS/framework event types |
| Scene/extensions | Render-neutral layers, custom series/primitives, scene revisions, invalidation | GPU handles |
| Renderer contract | Render targets, frame output, text capability, resource lifetime | Chart domain state and host event loop |
| GPU renderer | GPU batching, buffers, shaders, caches, composition | Window/event-loop ownership |
| CPU/offscreen renderer | Deterministic pixel output and buffer contract | Chart domain state |
| Platform adapter | Window lifecycle and host event translation | Series/data model or renderer policy |
| Host integration | Event injection, target negotiation, redraw scheduling | Hidden executor/event-loop ownership |

## Rendering and host integration decision

ADR 0006 defines the selected balanced strategy:

- **Shared-GPU fast path:** wgpu is the primary GPU renderer candidate. Use direct host composition only when compatible resources and lifetime/synchronization contracts are available.
- **Offscreen compatibility path:** support offscreen GPU textures and CPU pixel buffers. Hosts that cannot share GPU resources still have a documented integration path; readback/copy cost is explicit.
- **Standalone path:** optional Winit + wgpu shell using the same core contracts. Winit is never required by embedded hosts.
- **Host-neutral input:** normalized Candela events are the stable boundary. Host frameworks translate native input; Candela owns gesture interpretation and chart semantics.
- **No opaque provider dependency:** adapters are optional, replaceable, pinned, capability-tested, and tested against Candela-owned contracts. Candela does not delegate chart behavior or hidden scheduling to providers.

Technology candidates are not all production decisions. wgpu is the lead GPU candidate; tiny-skia is a CPU fallback candidate; Vello is an experimental renderer benchmark candidate; COSMIC Text is a text-engine candidate. SDL3 and GLFW remain alternative standalone platform options, not core dependencies. Selection requires licensing, target, API maturity, and benchmark evidence.

## Benchmark suite

All benchmark groups should use deterministic generated data, black-box inputs/outputs, multiple dataset sizes, and documented workload shape. Record rustc version, target triple, CPU, OS, build profile, features, GPU/driver, adapter, and Criterion configuration.

### Data and model
- Construct empty chart and chart with 1/2/10/100 series.
- set_data for 1k/10k/100k/1M observations.
- update replacing latest point; update appending next point; historical update/rejection paths.
- Sparse and whitespace timestamps across series.
- Add/remove series and pane reassignment.
- Memory footprint and allocations per point where measurable.

### Scales and autoscale
- Logical-to-coordinate and coordinate-to-logical transforms.
- Price-to-coordinate and coordinate-to-price transforms.
- Linear, percentage, indexed-to-100, and logarithmic modes.
- Autoscale full-range and visible-window (1%, 5%, 25%, 100%).
- Multiple independent scales and panes; tick generation for short and long ranges.

### Layout and scene
- Layout for 1/2/4/8 panes and 1/2/4 axes.
- Scene build for 1k/10k/100k/1M points.
- Candlestick, bar, line, area, baseline, histogram geometry; sparse and mixed series.
- Marker-heavy scenes (0/100/1k/10k markers).
- Primitive composition, revision-only updates, and partial invalidation.
- Text shaping/measurement cold and warm caches; axis collision workloads.

### Interaction and host input
- Hit testing with 1/10/100 series and dense markers.
- Crosshair move over 1k/100k/1M points.
- Pan/zoom, wheel and pinch zoom anchored at cursor.
- Event normalization and dispatch throughput for pointer, wheel, touch, keyboard, focus, resize, and DPI changes.
- Host event-to-chart-state latency and event burst/coalescing behavior.

### Rendering and integration paths
- GPU geometry generation, upload, buffer update, and draw submission.
- Shared-GPU composition versus offscreen-GPU texture production.
- CPU-buffer rasterization, row copy, texture upload, and GPU readback separately.
- Full redraw versus partial invalidation; cold/warm text cache.
- Resize and fractional device-pixel-ratio changes.
- End-to-end frame latency and p50/p95/p99 frame time at 60/120/144 Hz budgets.
- CPU time, GPU time, allocations, memory residency, bytes copied, and synchronization stalls separately.
- Compare identical visual fixtures across renderer paths; do not infer frame rate from microbenchmarks alone.

## Benchmark rules

1. Correctness and parity gates precede optimization.
2. Benchmarks isolate one operation and include realistic hot and cold paths.
3. Compare baseline and candidate on the same machine/toolchain.
4. Report throughput and latency distributions; separate CPU, GPU, copies, and synchronization.
5. Do not enforce narrow CI timing thresholds until variance is characterized.
6. Every optimization must preserve property, regression, and conformance tests.
7. Publish benchmark methodology and results with performance-focused PRs.

## Delivery phases

1. **Architecture baseline:** module/dependency map, ownership map, ADR review, API boundary inventory.
2. **Characterization:** contract tests for existing data, scales, panes, interactions, scene output, normalized input, and renderer output; baseline benchmarks.
3. **Public API facade (#71):** ergonomic chart creation, typed handles, data update semantics, options, errors, event ingestion, explicit render/invalidation APIs, compile-tested examples.
4. **Core modularization:** move one vertical slice at a time behind subsystem contracts without changing behavior.
5. **Rendering proof-of-concepts:** benchmark wgpu shared-GPU, wgpu offscreen, CPU-buffer renderer, and Vello candidate; validate text engine options before selecting production dependencies.
6. **Host integration proof:** one shared-GPU host example and one offscreen host example; optional Winit standalone example; at least one host that does not use Winit.
7. **Extensibility:** custom series, series/pane primitives, renderer and formatter extension contracts.
8. **Parity completion (#74):** complete inventory, conformance suite, visual regression, gesture/input coverage, and API coverage.
9. **Optimization:** use benchmark evidence to improve algorithms, allocations, caching, batching, and rendering.

## Issue alignment

### #71 — API and architecture
- Own the public facade, typed handles, explicit event-ingestion contract, redraw/invalidation semantics, render-target negotiation, and extension boundaries.
- Keep backend-specific handles out of the core API; offer optional backend integration APIs separately.
- Add compile-tested examples for standalone Winit, host-driven embedded input, shared-GPU composition, and offscreen output.

### #74 — parity and conformance
- Map upstream gestures and observable rendering behavior to normalized Candela input and renderer-neutral scene contracts.
- Add conformance fixtures for DPR, resize, clipping, text/axes, crosshair, pan/zoom, touch, focus, and lifecycle.
- Track which rendering differences are backend limitations versus core parity defects; do not mark parity complete based on API names alone.
- Add end-to-end integration benchmarks and visual comparisons across shared-GPU and offscreen paths.

## Merge gates

- No broad rewrite without characterization coverage.
- No public API without Rustdoc, compile-tested examples, and API review.
- No renderer or windowing dependency in the core crate.
- No embedded mode may require Candela to own the host event loop.
- No performance claim without reproducible measurements including integration overhead.
- No completed parity item without behavioral tests and a documented upstream reference.
- No production renderer/text/platform dependency selected without target, license, and benchmark review.

## Text subsystem workstream

The current renderer audit and proposed ADR 0007 establish a dedicated text workstream. Do not add a text dependency to the core crate.

- Define a Candela-owned text request/style, metrics, positioned-glyph, and raster-image contract.
- Keep shaping/layout headless and usable by both CPU and GPU paths.
- Evaluate COSMIC Text + Swash for shaping/measurement/rasterization and Glyphon as an optional wgpu glyph-atlas/render-pass adapter; compare a CPU-only baseline.
- Preserve framework-native text only as a temporary adapter/reference path while common metrics and visual fixtures are built.
- Test font fallback, mixed scripts, baseline/advance/ink bounds, fractional DPI, cold/warm caches, atlas pressure, and text updates on crosshair/price labels.
- No final font or glyph dependency is selected until compatibility with Rust 1.88, licensing, target coverage, deterministic headless tests, and benchmark evidence are reviewed.

## Public API ownership milestone (#71)

The initial ownership contract and first public facade slice are implemented.

- ChartModel remains the authoritative engine state and its low-level API is preserved.
- Chart is a separate high-level facade with chart-allocated opaque series identities.
- CandlestickSeriesHandle and HistogramSeriesHandle provide bounded typed operations without exposing internal references or synchronization guards.
- Arc<Mutex<ChartState>> is the initial private synchronization strategy. Chart and handles are Send + Sync; operations for one chart are serialized.
- Weak handles do not keep the chart alive. Series removal, explicit chart removal, and final Chart-owner drop deterministically invalidate handles.
- Workspace tests cover data updates, clone semantics, stale handles, lock poisoning, and the external consumer prelude.
- The initial scope is Candlestick and Histogram only. Chart options, series styling, immutable renderer snapshots, events, and the other four built-in series remain follow-up work.

See [ADR 0008](../design/0008-public-chart-api-ownership.md) and the [public facade guide](../api/public-chart-facade.md). The synchronization decision is evidence-based for the initial 0.x facade and may be revisited only with representative workload measurements.
## Mandatory architecture principle: separation of responsibilities and encapsulation

[ADR 0009](../design/0009-strict-separation-and-encapsulation.md) is an accepted, project-wide architectural constraint for all work under #71 and #74 and for subsequent Candela development.

- Every component must have one cohesive, explicit responsibility and a documented boundary.
- Internal state, registries, caches, synchronization primitives, and backend/framework resources remain encapsulated by default.
- Collaboration happens through narrow, typed, Candela-owned contracts; no component reaches into another component's private implementation.
- Domain invariants have one owner and one authoritative implementation.
- Dependencies point inward toward stable contracts. Core domain code never depends on concrete UI, platform, renderer, GPU, or text providers.
- Lifecycle, ownership, mutation, invalidation, failure, and concurrency semantics are explicit at the owning boundary.
- Renderers consume renderer-neutral snapshots/contracts and cannot mutate authoritative chart state.
- Platform and framework adapters translate at the edge and do not redefine chart behavior.
- Each subsystem is tested independently and through its public boundary contracts.

**Merge gate:** a PR that introduces avoidable responsibility leakage, breaks encapsulation, exposes implementation details without a deliberate API decision, or creates an unnecessary core-to-adapter dependency must be redesigned before merge. This applies to implementation, tests, examples, benchmarks, and documentation—not only production modules.

## Immutable renderer snapshot evaluation

The first snapshot strategy evaluation is recorded in [immutable snapshot evaluation](immutable-snapshot-evaluation.md). Whole-model deep clone and whole-model Arc<ChartModel> copy-on-write are not selected: their lock-held or writer-side copy costs scale with the complete history. A private chunked point-buffer prototype shows promising append behavior, but the time-scale index, historical updates, set_data, memory retention, and multi-series consistency remain unmeasured. The next step is a focused end-to-end model prototype; no production storage or public snapshot API is approved yet.
