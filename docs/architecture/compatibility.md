# Compatibility and parity

## Reference

The behavioral reference for the initial implementation is TradingView Lightweight Charts v5.3.0, tag v5.3.0, resolved to commit 3ace79a29e65292119683d241d1b09b910b2d341. The tag and commit are immutable comparison inputs:

- https://github.com/tradingview/lightweight-charts/tree/v5.3.0
- https://github.com/tradingview/lightweight-charts/commit/3ace79a29e65292119683d241d1b09b910b2d341
- Detailed API, examples, scope, and implementation coverage: [parity inventory](../parity/README.md).

## Compatibility policy

Candela is an independent Rust implementation, not a wrapper around the TypeScript library. Similar concepts do not imply identical APIs or complete behavioral compatibility.

A feature is considered at parity only when relevant upstream behavior and edge cases have been identified, Candela implementation is complete for the declared scope, tests cover normal and boundary cases, and intentional differences are documented.

## Tracking

Parity work is tracked through GitHub issues labeled parity and the project roadmap. Do not describe the project as fully compatible until the supported scope has been verified.

## Public model integration surface

`ChartModel::series_by_id`, `ChartModel::iter_series`, and `ChartModel::time_scale` provide borrowed, read-only access to registered series and the exact shared logical time domain. `ChartSeriesRef` identifies the concrete series kind without exposing the internal registry. `autoscale::calculate_visible_candlestick_price_range` accepts a `ChartModel` directly and applies Candela's candlestick-only visible-range policy. These APIs let downstream crates use the chart model as their source of truth without duplicating observations or reconstructing timestamp indices.

Candela remains pre-1.0 and its public API is not yet semver-stable. These methods are supported public integration points in the current release, but their signatures may change before 1.0; breaking changes will be documented. The registry implementation remains private.

`ChartModel::set_series_whitespace_points` registers ordered, value-less timestamps against an existing series. These timestamps join concrete observations from every candlestick and histogram series in the model-owned shared `TimeScale`; they receive logical indices and participate in weighted time-axis tick selection, but produce no price or histogram geometry. Replacing concrete data at a whitespace timestamp promotes that position to a valued observation, and removing a series removes its whitespace timestamps. Whitespace timestamps must be strictly increasing and cannot duplicate concrete data in the same series.

## Known boundaries

The current implementation has a native model, renderer-neutral scene and geometry contracts, multi-axis layout with independent render bundles for each visible axis, independent default and overlay viewport state, scale-specific interaction routing, and calendar-aware weighted time-axis tick selection over the shared logical time scale. Candlestick and histogram series are composed independently through their assigned default or overlay transforms, including sparse shared-time indices. Histogram output carries explicit top/bottom geometry relative to its configurable baseline (zero by default), and configured baselines participate in autoscaling; the legacy paired-volume output remains available for compatibility. Dedicated histogram panel assignment and volume-panel semantics remain incomplete, as do adaptive logarithmic formula lifecycle, full time-scale label measurement and edge behavior, full pane API/interaction lifecycle, and the remaining crosshair behavior. Marker anchor and glyph geometry, per-timestamp stacking, and measured label placement are composed in the renderer-neutral scene; concrete glyph/text drawing, marker-driven autoscale, and interaction semantics remain incomplete. Renderer-neutral marker hit testing now covers glyphs and measured labels within their owning panes. The combined scene selection entry point arbitrates series and marker hits by geometric distance, with Normal markers ordered alongside their owning series (after that series on equal-distance ties), while AboveSeries/Top markers outrank series layers.

The model now owns stable pane identities and series-to-pane assignments, including safe removal and relative height metadata. `ChartLayout::compute_with_panes` allocates ordered pane rectangles by relative height weight and exposes stable pane IDs for additional panes; the primary `plot` remains the bounding rectangle for compatibility. Default left/right viewports and explicit overlay-scale viewports are now isolated per pane, while the primary pane retains its legacy viewport accessors. Candlestick and histogram render layers now carry `pane_id` and their geometry is clipped to the assigned pane rectangle. Autoscale queries can be scoped to a pane and its default or explicit overlay scale. Price-axis targets, labels, ticks, and current-price markers are also generated per pane using its assigned viewport and rectangle; layout reserves the maximum axis-column count required by any pane. Price grid lines and pane separators are clipped to their pane rectangles. The crosshair identifies the pane under the cursor and resolves price values and per-scale labels against that pane's viewports. Renderer line extents, time-label source selection, and the full pane interaction lifecycle still need further pane-aware integration.

The public library is intentionally renderer-neutral. A complete application renderer is a separate integration concern and is not implied by core model parity.

See the [implementation status](implementation-status.md) for the concise feature inventory and the [parity inventory](../parity/README.md) for the detailed upstream comparison.