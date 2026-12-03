# Lightweight Charts v5.3.0 — Candela coverage matrix

This matrix records the current Rust implementation boundary, not a parity claim. Partial means the subsystem exists but the upstream contract is not complete.

| Domain | Status | Candela implementation/evidence | Remaining comparison work |
|---|---|---|---|
| Chart creation and lifecycle | partial | Chart::new, chart-allocated typed handles, shared Chart clone state, explicit remove/drop invalidation, ChartModel::new, ChartScene::from_model; public integration tests cover lifecycle | No container/surface lifecycle, resize/auto-size, full chart options, screenshot, or renderer snapshot contract. Tracked by #71. |
| Built-in series | partial | Typed CandlestickSeries and HistogramSeries; public CandlestickSeriesHandle and HistogramSeriesHandle; independent scene/render bundles | Bar, Line, Area, and Baseline are absent. Existing two series still need per-option and edge-case comparison. |
| Custom series | planned | Renderer-neutral scene and geometry foundations only | No public custom-series data/view/renderer/autoscale/hit-test contract. |
| Data operations | partial | Public typed handles expose set_data, update, owned data, len, is_empty, and remove for Candlestick/Histogram; model retains ordered replace/upsert/update-last operations, typed validation, shared logical time scale, and whitespace timestamps | No pop/data_by_index/barsInLogicalRange, historical insertion mode, complete upstream readback semantics, or full six-series data API. Input-order parity for set_data still requires upstream conformance verification. |
| Time values | partial | UtcTimestamp, BusinessDay, ChartTime, TimePoint, UTC time behavior | Need exact upstream Time/internal-scale conversion, time-zone display semantics, and invalid-string parity at the public API boundary. |
| Whitespace and gaps | partial | Per-series whitespace timestamps join the model-owned shared logical time scale and do not create price geometry | Need full built-in/custom series gap rendering, crosshair snapping, lookup/readback, and cross-series replacement edge cases. |
| Chart/global options | partial | ChartSceneConfig, interaction options, localization options, series render style | No unified ChartOptions/partial-apply/get-effective-options facade or full defaults catalog. |
| Price scales | partial | Left/right defaults, explicit overlay scales, linear/log/percentage transforms, inversion, ranges and margins | Adaptive log formula lifecycle, exact tick selection, visible-axis option parity, and full IPriceScaleApi semantics remain. |
| Time scale | partial | Shared logical TimeScale, HorizontalViewport, visible ranges, coordinate mapping, weighted calendar tick selection | Full ITimeScaleApi, custom horizontal behavior, label measurement/edge alignment, range boundary semantics, animated scroll and kinetic behavior remain. |
| Panes | partial | Stable PaneId, pane registry, series assignment, relative height weights, per-pane viewports and clipped scene geometry | Full add/remove/swap/preserve-empty/stretch/primitive lifecycle, pane API handles, and pane-aware interaction/event parity remain. |
| Crosshair | partial | Renderer-neutral crosshair render and pane/price-label data structures | Full input tracking, magnet/snap modes, event payloads, crosshair markers for every series, synchronization, and exact modes remain. |
| Gestures and navigation | partial | InteractionController, typed pointer/axis/scroll events, pane-scoped pan/zoom/wheel routing | Kinetic scroll, pinch/touch, animated final positions, and full handleScroll/handleScale option semantics remain; axis pointer and double-click events already have controller coverage. |
| Price lines | planned | Current-price marker is not equivalent to a series-owned price line | No createPriceLine/removePriceLine/priceLines handle, hit-test tolerance, labels, and options. |
| Series markers | partial | Typed marker data/options, pane/scale-aware anchors, stacking, measured labels and hit testing | Concrete glyph/text renderer and full marker interaction remain; marker autoscale is tracked separately in #62. |
| Series/pane primitives | planned | Renderer-neutral scene layer contracts | No public attach/detach primitive lifecycle, axis views, z-order/invalidation contract, or extension wrapper equivalent. |
| Watermarks and other plugins | planned | No equivalent public plugin factories | Text/image watermark plugin contracts and plugin lifecycle are not implemented. |
| Events/subscriptions | partial | Input event types and controller dispatch | No public chart/series/time-scale callback subscription registry with unsubscribe/lifecycle guarantees. |
| Localization/formatting | partial | ICU4X date/time formatting, chart localization and runtime time/price/percentage callbacks | Full locale/time-zone/DST behavior, every upstream formatter callback, and default-reset semantics need comparison. |
| Specialized chart types | planned | No options-chart or yield-curve API | createOptionsChart, createYieldCurveChart, specialized horizontal-scale semantics and data models are absent. |
| Screenshot/export | planned | Renderer-neutral scene can be consumed by a host renderer | No core screenshot API; image capture belongs at the renderer boundary and must define included layers/crosshair behavior. |
| Official examples | partial | Native examples cover chart hosting and shared market data | Need Rust demonstrations for core API patterns; tooltip/legend/range-switcher/infinite-history patterns remain application-level examples. |
| Rendering and performance | partial | Native model, renderer-neutral geometry, clipping, hit testing, per-series render bundles and tests | Text measurement/backend adapters, fractional DPR, full incremental invalidation, visual golden tests and upstream benchmark comparison remain. |
| v5.3.0 regression set | partial | Several data, viewport, marker, pane and transform regressions are tested | The complete release-specific regression list in issue #74 has not yet been audited item by item. |

## Existing Candela modules to compare

| Upstream concept | Current Candela modules |
|---|---|
| Chart/model/data registry | src/chart_model.rs, src/series.rs, src/histogram.rs |
| Time/data alignment | src/time.rs, src/time_point.rs, src/time_scale.rs, src/logical_range.rs |
| Horizontal navigation | src/horizontal_viewport.rs |
| Price scales and transforms | src/price_scale.rs, src/vertical_viewport.rs, src/price_scale_collection.rs (internal) |
| Autoscale | src/autoscale.rs |
| Panes and geometry | src/pane.rs, src/layout.rs |
| Scene and renderer contract | src/scene.rs, src/rendering.rs (internal module, selected public re-exports) |
| Hit testing and interaction | src/hit_testing/, src/interaction/ |
| Markers | src/series_markers.rs |
| Formatting/localization | src/price_format.rs, src/localization.rs, src/localization_runtime.rs, src/icu_localization.rs |

## Evidence and completion policy

The concise implementation record is docs/architecture/implementation-status.md. Feature-level completion must cite concrete unit/integration tests and upstream source paths. The public facade and typed handles are implemented only for Candlestick and Histogram; this does not imply full chart or series API parity.

The following are not sufficient by themselves:
- A Rust type with a similar name.
- A screenshot that happens to look similar.
- A renderer-specific implementation without a renderer-neutral contract.
- An application example that implements a feature outside the core.
- A happy-path test without validation and boundary behavior.

## Planned inventory slices

1. Root exports, interface contracts, series/data/time semantics, and official examples — this document set.
2. Chart options, price scales, time scale, panes, defaults, and coordinate conversions.
3. Gestures, crosshair, events, markers, price lines, primitives, plugins, and lifecycle.
4. v5.3.0 release regressions, rendering/export/performance, and conformance test matrix.

Each slice should be a focused PR linked to issue #74; do not mark the umbrella complete until all slices and tests have been audited.
