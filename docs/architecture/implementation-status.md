# Implementation status

This document records verified implementation boundaries. It is not a promise of complete Lightweight Charts compatibility.

See the [v5.3.0 parity inventory](../parity/README.md) for the pinned upstream source, public API surface, official examples, and detailed coverage matrix.

## Implemented foundations

- High-level Chart facade with chart-allocated opaque Candlestick/Histogram handles, shared clone semantics, weak handle ownership, deterministic remove/drop invalidation, Send + Sync contract, and typed error mapping. The public API and lifecycle are covered by external integration tests; see docs/api/public-chart-facade.md.
- Native chart model and typed candlestick and histogram data.
- Stable pane identities, model-owned pane registration, relative height weights, series-to-pane assignment lifecycle, weighted pane rectangle allocation, and independent per-pane default/overlay vertical viewport state.
- UTC timestamps, calendar business days, logical ranges, horizontal viewport, and shared time-scale primitives.
- Price formats, linear and signed-logarithmic price transforms, vertical viewports, and autoscaling.
- Default left/right price-scale state and independent explicit overlay viewport state.
- Autoscale isolation for default and explicit overlay scales.
- Linear tick selection with minimum-movement-aware spacing and signed logarithmic tick candidates.
- Calendar-aware, weight-prioritized time-axis tick selection with collision-aware spacing.
- Time-axis ticks generated from the model-owned shared logical time scale, including timestamps absent from the primary series.
- Renderer-neutral layout, including multi-axis gutter reservation and axis-column hit routing.
- Interaction events, pane-scoped hit-test bounds and vertical coordinate mapping, generic pane-owned object selection, renderer-aligned candlestick body/wick, histogram-bar, and paired volume-bar hit testing with automatic pane, volume-panel, and current-price-line candidate composition, pane-aware visible price-axis hit resolution, and series-specific scale navigation.
- Pane-captured primary drag pan and secondary drag zoom; secondary zoom preserves the shared horizontal time scale while changing only the captured pane default right vertical viewport.
- Pane-local plot wheel zoom for non-axis events; horizontal time zoom remains chart-wide while the vertical component targets only the active pane.
- Public per-series whitespace timestamps participate in the model-owned shared logical time scale and weighted time-axis tick selection without producing price geometry.
- Renderer-neutral scene, series layers, overlay layers, and geometry contracts.
- Independent candlestick render bundles for every registered candlestick series, keyed by series identity and assigned default or overlay scale.
- Independent histogram render bundles for every registered histogram series, with per-series scale transforms, shared logical time indices, configurable finite baselines, baseline-aware geometry and autoscale inclusion, stable drawing order, and explicit pane assignment.
- Paired volume histograms render only in the volume panel when timestamps align exactly; independent or sparse histograms remain in their assigned panes without duplicate rendering.
- Per-series candlestick transforms use their assigned vertical viewport and shared logical time indices, preserving sparse-series gaps and model drawing order; linear, logarithmic, percentage, and inverted transforms are covered by scene-level regression tests.
- Independent label, tick, and current-price render bundles for every visible left/right price-axis column.
- ICU4X locale-aware date/time formatting and runtime time, price, percentage, and batch formatter callbacks.
- Typed v5.3.0 series-marker definitions, per-series marker collections and options, finite-price/size validation, model lifecycle cleanup, and renderer-neutral marker anchor/glyph composition using owning-series timestamps, panes, assigned price scales, upstream shape sizing, per-timestamp above/below stacking, backend-measured label layout, and pane-scoped glyph/label hit testing with shape-aware geometry and marker identity, plus combined scene selection arbitration across series and marker candidates using nearest distance and marker paint-layer precedence.

## Remaining parity work

The complete upstream v5.3.0 surface remains larger than the current implementation. The next major areas are:

- Remaining upstream volume-scale configuration and presentation details beyond the current paired volume-panel and independent histogram-pane composition.
- Adaptive logarithmic formula lifecycle per viewport and exact upstream tick-selection parity.
- Full time-scale parity: renderer-measured label widths, adaptive edge alignment, and upstream-equivalent range-boundary behavior.
- Remaining pane interaction lifecycle: automatic scene-wide aggregation/routing for drawing and marker candidates, price-axis badges and labels, time-axis labels, and arbitrary overlays, plus overlay-scale interaction semantics. Pane-scoped generic object selection and visible left/right price-axis target resolution are implemented. Default right-axis auto-fit, primary drag pan, secondary drag zoom, pane-local plot wheel zoom, series-targeted axis gestures, and pane-specific price-axis/grid/crosshair composition are implemented.
- Custom horizontal scale behavior and extension/plugin contracts.
- Complete crosshair, current-price marker, and hit-testing semantics across all scales.
- Remaining series-marker parity: concrete glyph/text drawing, marker-driven autoscale expansion, broader collision avoidance, and interaction semantics. Pane-scoped hit testing for rendered glyphs and measured labels is implemented, and series-marker candidates are integrated into a combined scene selection entry point with deterministic distance and paint-layer tie-breaking.
- Remaining upstream series types, series options, chart-wide options, public immutable renderer snapshots, events/subscriptions, price lines, and other chart primitives.
- Renderer adapter behavior, text measurement, and platform presentation contracts.

The authoritative list of gaps should be maintained as individually testable GitHub issues with upstream source references.

## Quality gates

A feature is not marked complete merely because a type or method exists. It must have behavior tests, boundary tests, regression coverage, documentation, and a documented compatibility decision.
