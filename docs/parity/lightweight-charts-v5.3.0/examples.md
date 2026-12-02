# Lightweight Charts v5.3.0 — official examples catalog

The v5.3.0 tag contains 40 runnable example pages. The gallery index (index.mdx) and template (_template.mdx) are not counted. Each link below points to the immutable v5.3.0 source page.

Examples demonstrate both core APIs and application compositions. A tooltip or legend implemented in an example is not automatically a built-in chart widget.

## Series types — 7

| Example | Main capability | Classification |
|---|---|---|
| [Area](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/series-types/area.mdx) | Area series style/data | Core series |
| [Bar](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/series-types/bar.mdx) | OHLC bar series | Core series |
| [Baseline](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/series-types/baseline.mdx) | Baseline series and above/below fills | Core series |
| [Candlestick](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/series-types/candlestick.mdx) | Candlestick series | Core series |
| [Compare multiple series](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/series-types/compare-multiple-series.mdx) | Multiple series and price-scale comparison | Core API composition |
| [Histogram](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/series-types/histogram.mdx) | Histogram series | Core series |
| [Line](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/series-types/line.mdx) | Line series | Core series |

## Chart types — 3

| Example | Main capability | Classification |
|---|---|---|
| [Custom horizontal scale](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/chart-types/custom-horizontal-scale.mdx) | createChartEx and IHorzScaleBehavior | Core extension contract |
| [Options chart](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/chart-types/options-chart.mdx) | Price-based horizontal scale | Specialized chart API |
| [Yield curve with update markers](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/chart-types/yield-curve-with-update-markers.mdx) | Yield curve chart and update markers | Specialized chart API |

## Price scales — 5

| Example | Main capability | Classification |
|---|---|---|
| [Custom price format](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/price-scales/custom-price-format.mdx) | Custom price/axis formatting | Core options/callback |
| [Inverted price scale](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/price-scales/inverted-price-scale.mdx) | Inverted price scale | Core scale behavior |
| [Price and volume](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/price-scales/price-and-volume.mdx) | Price and volume scales/series | Core API composition |
| [Price scale modes](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/price-scales/price-scale-modes.mdx) | Normal, logarithmic, percentage, indexed modes | Core scale behavior |
| [Two price scales](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/price-scales/two-price-scales.mdx) | Multiple visible scales | Core scale behavior |

## Time scale — 3

| Example | Main capability | Classification |
|---|---|---|
| [Custom date format](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/time-scale/custom-date-format.mdx) | Custom time/tick formatting | Core callback/options |
| [Time zones](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/time-scale/time-zones.mdx) | Display-time zone conversion | Core localization behavior |
| [Visible range](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/time-scale/visible-range.mdx) | Read/write visible ranges | Core time-scale API |

## Panes — 1

| Example | Main capability | Classification |
|---|---|---|
| [Multiple panes](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/panes/multiple-panes.mdx) | Pane creation, sizing, and series assignment | Core pane API |

## Data — 5

| Example | Main capability | Classification |
|---|---|---|
| [Infinite history](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/data/infinite-history.mdx) | Load older data on visible-range changes | Application strategy |
| [Range switcher](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/data/range-switcher.mdx) | UI control selecting a time range | Application UI + core range API |
| [Realtime updates](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/data/realtime-updates.mdx) | Feed-driven update calls | Application transport + core update API |
| [Screenshot](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/data/screenshot.mdx) | Export chart surface | Core screenshot API |
| [Whitespace](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/data/whitespace.mdx) | Missing observations and shared time points | Core data model |

## Markers and lines — 3

| Example | Main capability | Classification |
|---|---|---|
| [Click to add markers](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/markers-and-lines/click-to-add-markers.mdx) | Compose chart click events with marker plugin | Application composition + plugin |
| [Price line](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/markers-and-lines/price-line.mdx) | Series-owned price lines | Core series API |
| [Series markers](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/markers-and-lines/series-markers.mdx) | Marker plugin shapes/positions | Built-in plugin |

## Crosshair — 3

| Example | Main capability | Classification |
|---|---|---|
| [Crosshair modes](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/crosshair/crosshair-modes.mdx) | Crosshair modes/options | Core interaction |
| [Sync crosshairs](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/crosshair/sync-crosshairs.mdx) | Synchronize charts through events and coordinate APIs | Application composition |
| [Tracking without long press](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/crosshair/tracking-without-long-press.mdx) | Tracking-mode input behavior | Core interaction/options |

## Tooltips and legends — 5

| Example | Main capability | Classification |
|---|---|---|
| [Floating tooltip](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/tooltips-and-legends/floating-tooltip.mdx) | Tooltip positioned from chart coordinates/events | Application UI |
| [Legend](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/tooltips-and-legends/legend.mdx) | External series legend | Application UI |
| [Magnifier tooltip](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/tooltips-and-legends/magnifier-tooltip.mdx) | Custom tooltip/magnifier composition | Application UI |
| [Three-line legend](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/tooltips-and-legends/three-line-legend.mdx) | Multi-line legend | Application UI |
| [Tracking tooltip](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/tooltips-and-legends/tracking-tooltip.mdx) | Crosshair-driven tooltip | Application UI |

## Styling — 5

| Example | Main capability | Classification |
|---|---|---|
| [Custom font family](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/styling/custom-font-family.mdx) | Layout font configuration | Core options |
| [Custom locale](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/styling/custom-locale.mdx) | Locale and formatting | Core localization |
| [Hidden time scale](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/styling/hidden-time-scale.mdx) | Time-axis visibility | Core options |
| [Image watermark](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/styling/image-watermark.mdx) | Image watermark plugin | Built-in plugin |
| [Text watermark](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/website/examples/styling/text-watermark.mdx) | Text watermark plugin | Built-in plugin |

## Interpretation rules

- A tooltip, legend, or range-switcher shown in an example is application UI unless the public API explicitly exposes it as a built-in component.
- Infinite history and realtime data transport are application strategies; the chart exposes ranges and data-update methods.
- Multi-chart synchronization is composed from public events and conversion/range APIs.
- Indicators are not part of the six built-in series definitions. They are calculated by application code or implemented as custom series/plugins.
- The examples gallery is a behavioral reference, not a claim that every example feature belongs in Candela core.