# Chart engine restructuring roadmap

This document coordinates issues #71 and #74. It is an implementation plan, not a claim that the proposed architecture or parity is already complete.

## Goals

- Make the public Rust API simple while keeping internal ownership explicit.
- Modularize the engine around stable subsystem contracts.
- Preserve renderer and host-framework independence.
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
| Interaction | Input normalization, gestures, crosshair, selection, navigation | OS event types |
| Scene/extensions | Render-neutral layers, custom series/primitives, invalidation | GPU handles |
| Renderer adapter | Rasterization, GPU caches, text measurement, DPR/surface handling | Chart domain state |
| Platform adapter | Window lifecycle and host event translation | Series/data model |

## Benchmark suite

All benchmark groups should use deterministic generated data, black-box inputs/outputs, multiple dataset sizes, and documented workload shape. Record rustc version, target triple, CPU, OS, build profile, features, and Criterion configuration.

### Data and model
- Construct empty chart and chart with 1/2/10/100 series.
- set_data for 1k/10k/100k/1M observations.
- update replacing latest point.
- update appending next point.
- Historical update/rejection paths.
- Sparse and whitespace timestamps across series.
- Add/remove series and pane reassignment.
- Memory footprint and allocations per point where measurable.

### Scales and autoscale
- Logical-to-coordinate and coordinate-to-logical transforms.
- Price-to-coordinate and coordinate-to-price transforms.
- Linear, percentage, indexed-to-100, and logarithmic modes.
- Autoscale full-range and visible-window (1%, 5%, 25%, 100%).
- Multiple independent scales and panes.
- Tick generation for short and long ranges.

### Layout and scene
- Layout for 1/2/4/8 panes and 1/2/4 axes.
- Scene build for 1k/10k/100k/1M points.
- Candlestick, bar, line, area, baseline, histogram geometry.
- Sparse series and mixed series.
- Marker-heavy scenes (0/100/1k/10k markers).
- Primitive composition and invalidation-only updates.
- Text measurement and axis collision workloads.

### Interaction
- Hit testing with 1/10/100 series and dense markers.
- Crosshair move over 1k/100k/1M points.
- Pan and zoom gesture update.
- Wheel and pinch zoom anchored at cursor.
- Visible-range and crosshair event dispatch.
- Pointer enter/leave and focus/blur.

### Rendering and platform adapters
- Geometry upload and buffer update.
- Full redraw versus partial invalidation.
- Text cache cold/warm paths.
- Resize and device-pixel-ratio changes.
- Frame time at 60/120/144 Hz target budgets.
- CPU time, GPU time, allocations, and memory residency separately.

## Benchmark rules

1. Correctness and parity gates precede optimization.
2. Benchmarks isolate one operation and include realistic hot and cold paths.
3. Compare baseline and candidate on the same machine/toolchain.
4. Use throughput and latency distributions; do not infer frame rate from microbenchmarks alone.
5. Do not enforce narrow CI timing thresholds until variance is characterized.
6. Every optimization must preserve property, regression, and conformance tests.
7. Publish benchmark methodology and results with performance-focused PRs.

## Delivery phases

1. **Architecture baseline:** module/dependency map, ownership map, ADR review, API boundary inventory.
2. **Characterization:** contract tests for existing data, scales, panes, interactions, and scene output; baseline benchmarks.
3. **Public API facade:** ergonomic chart creation, typed handles, data update semantics, options and errors.
4. **Core modularization:** move vertical slices behind subsystem contracts without changing behavior.
5. **Extensibility:** custom series, series/pane primitives, renderer and formatter extension contracts.
6. **Platform adapters:** host-neutral input contract, optional Winit adapter, standalone example only after renderer choice.
7. **Parity completion:** complete #74 inventory, conformance suite, visual regression and API coverage.
8. **Optimization:** use benchmark evidence to improve algorithms, allocations, caching, batching, and rendering.

## Merge gates

- No broad rewrite without characterization coverage.
- No public API without Rustdoc, compile-tested examples, and API review.
- No renderer or windowing dependency in the core crate.
- No performance claim without reproducible measurements.
- No completed parity item without behavioral tests and a documented upstream reference.
