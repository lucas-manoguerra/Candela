# Lightweight Charts v5.3.0 — series and data semantics

This page inventories the standard data contracts. Exact TypeScript names are retained for traceability; Candela should expose idiomatic Rust types and explicit validation errors rather than reproducing JavaScript object shapes.

## Built-in series and required values

| Series | Data shape | Visual semantics | Candela status |
|---|---|---|---|
| LineSeries | LineData / SingleValueData: time + value, optional per-point color | Connected line, optional point markers and line-style controls | planned |
| AreaSeries | AreaData / SingleValueData: time + value, optional per-point line/top/bottom colors | Line plus area fill/gradient and top/bottom styling | planned |
| BaselineSeries | BaselineData / SingleValueData: time + value | Fill and line colors split around a configurable base value with top/bottom areas | planned |
| BarSeries | BarData / OhlcData: time + open/high/low/close | OHLC vertical bar and open/close ticks | planned |
| CandlestickSeries | CandlestickData / OhlcData: time + open/high/low/close, optional color/borderColor/wickColor | Body, border, and wick with up/down/flat color rules | partial |
| HistogramSeries | HistogramData / SingleValueData: time + value, optional color | Baseline-anchored columns; per-point color overrides series defaults | partial |

CustomSeries is separate from the six built-in types. It supplies custom data, a pane view, renderer, autoscale information, and optional hit-test metadata through the custom-series extension contract.

## Shared data concepts

- Time is shared across all series in a chart. Each series can be sparse; missing observations do not create synthetic prices in that series.
- Time values in v5.3.0 include UTC timestamps, business-day objects, and date strings at the TypeScript boundary. The internal horizontal scale uses a normalized time item and logical index.
- A whitespace point contains time but no price/value fields. It contributes a time point to the shared horizontal scale while producing no series price geometry.
- Series data is ordered by time. Validation covers time ordering, duplicate timestamps, and required numeric fields; Candela must record the exact accepted/rejected boundary cases in its data-validator tests.
- Per-point styling is optional and overlays series-level options; absent point styling falls back to the effective series options.

Primary upstream contracts:
- Data unions and per-series fields: https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/model/series-data.ts
- Time aliases and normalized horizontal items: https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/model/horz-scale-behavior-time/types.ts
- Validation: https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/model/data-validators.ts
- Shared data-layer alignment: https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/model/data-layer.ts
- Public update/readback contract: https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/api/iseries-api.ts

## Update and readback operations

The upstream series handle exposes setData, update, pop, data, dataByIndex, barsInLogicalRange, and lastValueData. These are not synonyms:

- setData replaces the series dataset and rebuilds its participation in the shared time scale.
- update changes the latest point when its time matches the last point, or appends a later point. The historical-update path is a separate behavior and must be audited for insertion, replacement, ordering, and range effects.
- pop removes the most recent point and updates the shared time scale when that point is no longer referenced by any series.
- data and dataByIndex expose typed observations/readback; whitespace and out-of-range behavior must match the documented contract.
- barsInLogicalRange reports data coverage around a logical range and is used by infinite-history application patterns.
- lastValueData reports the last-value/coordinate information needed for axis labels and last-price display.

Do not mark update parity complete from a test that only appends a new latest candle. The conformance set must separately test replacement of the latest time, appending, historical updates, pop, duplicate times, out-of-order input, whitespace promotion/removal, and multi-series shared-time cleanup.

## Current Candela model

Candela currently has typed CandlestickSeries and HistogramSeries. ChartModel owns their observations and the shared TimeScale. It supports ordered replacement/upsert/update-last paths, series-specific whitespace timestamps, per-series scale/pane assignment, and renderer-neutral candle/histogram geometry. It does not yet expose the upstream ISeriesApi handle, the six-series factory catalog, historical update semantics, or the complete data/readback contract.

Relevant Candela source: src/chart_model.rs, src/series.rs, src/histogram.rs, src/time.rs, src/time_point.rs, src/time_scale.rs, and src/autoscale.rs. The detailed current boundary is recorded in coverage.md.