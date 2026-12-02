# Lightweight Charts v5.3.0 — baseline and scope

## Immutable reference

| Field | Value |
|---|---|
| Project | TradingView Lightweight Charts |
| Version | v5.3.0 |
| Tag | https://github.com/tradingview/lightweight-charts/tree/v5.3.0 |
| Resolved commit | https://github.com/tradingview/lightweight-charts/commit/3ace79a29e65292119683d241d1b09b910b2d341 |
| Package entry point | https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/index.ts |
| API contracts | https://github.com/tradingview/lightweight-charts/tree/v5.3.0/src/api |
| Official examples | https://github.com/tradingview/lightweight-charts/tree/v5.3.0/website/examples |

The v5.3.0 tag resolves to commit 3ace79a29e65292119683d241d1b09b910b2d341. A short SHA previously recorded in the tracking issue did not resolve to this tag and has been corrected there. Use the full SHA above in future source comparisons.

## Scope boundaries

Lightweight Charts is a charting library, not the complete TradingView platform. The v5.3.0 baseline does not itself provide a trading terminal, broker connection, order-entry system, market-data provider, technical-indicator catalog, or a full drawing/annotation workstation.

| Layer | v5.3.0 contents | Candela treatment |
|---|---|---|
| Chart core | Chart lifecycle, standard series, data/time model, panes, scales, crosshair, gestures, options, events, rendering | Native Rust parity target |
| Supported extension contracts | Custom series, series primitives, pane primitives, custom horizontal-scale behavior, custom renderers and hit testing | Public native extension architecture; no toolkit-specific drawing APIs in core |
| Core plugin factories | Series markers, up/down markers, text watermark, image watermark | Separate extension/plugin parity; not additional built-in series types |
| Official plugin workspace | 13 feature plugins plus preview/authoring tools under packages/ | Separate packages; several rely on custom-series or primitive contracts |
| Official application examples | Tooltips, legends, range switchers, infinite history, chart synchronization, click-to-add markers | Application patterns composed over chart APIs/events |
| Application/domain logic | REST/WebSocket providers, indicators, trading orders, positions, risk, replay | Outside chart core; may feed data into Candela |

A browser-specific object such as HTMLElement, HTMLCanvasElement, DOM auto-size observation, or CSS style is not copied literally into Rust. Record the observable contract and map it to a native surface/widget integration.

## Six built-in series types

The package entry point defines six standard series: LineSeries, AreaSeries, BaselineSeries, BarSeries, CandlestickSeries, and HistogramSeries. CustomSeries is an extension path and is not a seventh built-in series. Series markers and watermarks are plugins/extensions, not series types.

## Official example catalog

The tag contains 40 runnable example pages (.mdx pages, excluding the gallery index and template). They are enumerated in examples.md. Several examples demonstrate application composition rather than native chart widgets; that distinction is part of the inventory.

## Source map

| Concern | Primary upstream source |
|---|---|
| Root exports and series definitions | src/index.ts |
| Chart API contract | src/api/ichart-api.ts, src/api/create-chart.ts |
| Series API contract | src/api/iseries-api.ts, src/api/series-api.ts |
| Time and price scales | src/api/itime-scale-api.ts, src/api/iprice-scale-api.ts |
| Panes and primitives | src/api/ipane-api.ts, src/api/ipane-primitive-api.ts, src/api/iseries-primitive-api.ts |
| Data and validation | src/model/series-data.ts, src/model/data-validators.ts, src/model/data-layer.ts |
| Options/defaults | src/model/series-options.ts, src/api/options/ |
| Built-in marker plugin | src/plugins/series-markers/ |
| Official plugin packages | packages/lwc-plugin-*/ |
| Official examples | website/examples/ |

## Related Candela work

- #71 — ergonomic public API: https://github.com/lucas-manoguerra/Candela/issues/71
- #62 — marker autoscale margins: https://github.com/lucas-manoguerra/Candela/issues/62
- #74 — exhaustive v5.3.0 inventory: https://github.com/lucas-manoguerra/Candela/issues/74