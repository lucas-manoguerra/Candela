# Current renderer and host-integration audit

- Audit date: 2026-12-02
- Scope: current `main`-derived restructuring branch, source modules, workspace manifests, examples, tests, and benchmarks.
- Purpose: characterize the implementation before introducing renderer/runtime dependencies. This is a source audit, not a performance result.

## Current architecture observed

### Core crate

The workspace currently publishes one core package (`candela-chart`) with a single Rust library crate. The implementation is organized into modules rather than separately versioned internal crates. Relevant modules include:

- `chart_model`, `series`, `series_collection`, `pane`, `data_layer`: chart model and series state.
- `time_scale`, `price_scale`, `price_scale_collection`, `horizontal_viewport`, `vertical_viewport`, `coordinates`, `autoscale`: coordinate and scale logic.
- `layout`, `axes`, `tick_marks`, `time_axis_layout`: layout and axis decisions.
- `interaction/events`, `interaction/controller`, `hit_testing`: input semantics and hit testing.
- `scene`, `rendering`, `series_rendering`: renderer-neutral scene and geometry generation.

`src/lib.rs` keeps several implementation modules private and selectively re-exports model, geometry, scene, and style types. This is consistent with ADR 0003 and should be preserved during restructuring.

### Geometry and scene

- `rendering.rs` currently generates flat CPU-side triangle-list vertices for candlestick wicks/bodies and volume/histogram rectangles.
- `scene.rs` builds renderer-neutral layers for series, axes, grids, markers, crosshair, and labels. The scene currently contains formatted text strings and placement, not shaped glyph runs or rasterized glyphs.
- `ChartScene` is a borrowed view over model data and derives layers when called. The audit has not established a persistent scene cache or a stable revision protocol for each layer.
- `SeriesMarkerTextMetrics` is currently a width/height callback supplied by the host. This is a useful seam, but it does not yet model font identity, style, shaping, baseline, line metrics, glyph positions, or device-scale-aware cache keys.
- Existing geometry uses screen-space `f32` positions. The contract needs explicit logical/physical pixel semantics and fractional-DPI handling before a GPU backend is introduced.

### Framework examples

The examples render through different host APIs rather than through a Candela-owned renderer:

- egui/eframe uses `egui::Painter`.
- GTK4/Relm4 use Cairo through `DrawingArea` callbacks.
- Iced uses its canvas/frame API.
- Dioxus Desktop uses its current desktop/webview drawing approach.
- Slint has its own integration path.

The examples demonstrate that Candela's model/scene can be embedded in different frameworks, but each example currently owns part of the rasterization and text rendering. Their text measurement, font selection, clipping, antialiasing, DPI, and pixel alignment can therefore differ. They are compatibility demonstrations, not yet conformance proofs for a shared renderer.

### Input and host lifecycle

`interaction/events.rs` currently models pointer move/down/up/drag, axis gestures, and scroll with chart-space/widget-local coordinates and basic modifiers. It does not yet define a complete host-neutral platform event protocol for pointer identity/capture/cancel, touch, keyboard, focus, visibility, resize, scale-factor changes, timestamps, or lifecycle. These are gaps for the next contract layer, not reasons to put Winit into the core.

### Benchmarks and tests

- The root manifest currently has Criterion benches for autoscale and coordinate transforms.
- There are no dedicated renderer, scene-build, text-measurement, glyph-cache, event-dispatch, or host-integration benchmarks in the current manifest.
- Existing unit/integration tests cover model, scale, scene, interaction, and public API behavior. Visual cross-backend fixtures and end-to-end renderer conformance still need to be added.

## Architectural conclusions

1. **Do not split into many crates yet.** Keep the existing single published crate while stabilizing internal module boundaries. Extract optional adapters only when contracts and dependency graphs are stable.
2. **Preserve the current scene/model separation.** It is the strongest existing foundation for backend independence.
3. **Promote renderer-neutral primitives beyond the current candle/volume vertex builder.** The scene contract needs typed primitives for paths, line segments, rectangles, text runs, clipping, layers, z-order, and invalidation.
4. **Do not let text measurement remain an arbitrary callback as the long-term API.** Introduce a `TextLayout`/`TextMetrics` abstraction with explicit font/style/scale inputs, then keep glyph rasterization and GPU atlas management in renderer adapters.
5. **Do not put Wgpu or Glyphon into the core.** They belong in optional renderer adapters. CPU/offscreen and framework-native bridges must remain viable.
6. **Normalize platform events before chart interaction.** Keep the existing chart-level interaction types where they express gestures; add a separate host input envelope for device, timestamp, coordinate-space, and lifecycle metadata.
7. **Benchmark scene generation independently from rendering.** A chart can be CPU-bound building geometry even if GPU draw submission is cheap. Measure model-to-scene, scene-to-gpu, text layout, and end-to-end host presentation separately.

## Proposed next implementation slices

### Slice A — characterization (no runtime behavior change)
- Add deterministic scene-build benchmarks for 1k/10k/100k/1M points and representative series mixes.
- Add geometry-build benchmarks and allocation/capacity observations.
- Add marker text measurement benchmark fixtures using fixed metrics and variable strings/scripts.
- Add benchmark notes for each framework's current renderer and text pipeline.

### Slice B — renderer-neutral contract
- Define typed scene primitives and explicit coordinate units.
- Define `TextStyle`, `TextMetrics`, positioned glyph-run output, and a `TextLayout` trait.
- Define `RenderTargetDescriptor` and frame metadata without exposing backend-specific handles in the core.
- Define invalidation/revision semantics and clipping/z-order behavior.

### Slice C — platform input contract
- Add normalized host event envelope separate from chart gesture events.
- Define logical/physical coordinate conversion and scale-factor transitions.
- Add host-driven invalidation and redraw protocol with no hidden executor.

### Slice D — backend proofs
- Compare Wgpu shared render pass/target, Wgpu offscreen texture, and CPU RGBA output.
- Compare Glyphon, direct COSMIC Text + Swash, and a lightweight CPU raster path for the same text fixture corpus.
- Keep current framework painters as reference adapters until the common renderer passes visual parity fixtures.

## Acceptance criteria for moving from audit to implementation

- Baseline benchmark results are captured on a documented machine/toolchain.
- Core crate dependency graph remains free of UI, windowing, and GPU renderer dependencies.
- Text contract supports measurement without requiring a GPU.
- Shared-GPU and offscreen output have equivalent scene semantics and documented synchronization/ownership.
- At least one host that does not use Winit injects normalized events and requests redraws through the host API.
