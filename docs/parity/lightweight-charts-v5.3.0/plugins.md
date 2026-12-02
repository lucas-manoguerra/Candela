# Lightweight Charts v5.3.0 — official plugin ecosystem

The v5.3.0 repository contains a separate plugin workspace under packages/. These packages are part of the official repository ecosystem, but they are not all exports of the core lightweight-charts package. Keep three inventories distinct:

1. Core package exports from src/index.ts.
2. Built-in extension factories exported by the core package.
3. Separately packaged official plugins and authoring tools under packages/.

## Core package extension factories

The v5.3.0 core entry point exports createSeriesMarkers, createUpDownMarkers, createTextWatermark, and createImageWatermark. Their handles and options are part of the core API surface, but they are still plugin/extension APIs rather than additional built-in series types.

## Separately packaged official plugins

| Package | Capability | Extension category |
|---|---|---|
| [@tradingview/lwc-plugin-accessibility](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-plugin-accessibility) | Drop-in accessibility layer for chart interactions and descriptions | Accessibility/application integration |
| [@tradingview/lwc-plugin-anchored-text](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-plugin-anchored-text) | Text label anchored to a series point | Series primitive |
| [@tradingview/lwc-plugin-brushable-area-series](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-plugin-brushable-area-series) | Brushable/selectable area-series behavior | Custom series / interaction |
| [@tradingview/lwc-plugin-dual-range-histogram-series](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-plugin-dual-range-histogram-series) | Histogram with two nested value ranges | Custom series |
| [@tradingview/lwc-plugin-hlc-area-series](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-plugin-hlc-area-series) | High-low-close area visualization | Custom series |
| [@tradingview/lwc-plugin-image-watermark](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-plugin-image-watermark) | Image watermark rendered behind chart content | Pane primitive/plugin |
| [@tradingview/lwc-plugin-pretty-histogram-series](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-plugin-pretty-histogram-series) | Rounded/styled histogram columns | Custom series |
| [@tradingview/lwc-plugin-rounded-candles-series](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-plugin-rounded-candles-series) | Candlesticks with rounded body rendering | Custom series |
| [@tradingview/lwc-plugin-scatter-series](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-plugin-scatter-series) | Scatter and bubble visualization | Custom series |
| [@tradingview/lwc-plugin-session-highlighting](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-plugin-session-highlighting) | Background shading for time sessions | Pane primitive/plugin |
| [@tradingview/lwc-plugin-stacked-area-series](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-plugin-stacked-area-series) | Stacked area visualization | Custom series |
| [@tradingview/lwc-plugin-stacked-bars-series](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-plugin-stacked-bars-series) | Stacked bar visualization | Custom series |
| [@tradingview/lwc-plugin-vertical-line](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-plugin-vertical-line) | Full-height vertical line annotation | Pane/series primitive |

The package workspace contains 13 feature plugins plus one preview-kit package. The feature plugin count above is 13; preview-kit is tooling and is listed separately below.

## Authoring and preview tooling

| Package | Purpose | Classification |
|---|---|---|
| [@tradingview/lwc-plugin-preview-kit](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-plugin-preview-kit) | Shared layout and controls used by plugin previews | Development/preview tooling |
| [@tradingview/lwc-toolkit](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/lwc-toolkit) | Helpers for authoring Lightweight Charts plugins | Plugin authoring toolkit |
| [create-lwc-plugin](https://github.com/tradingview/lightweight-charts/tree/v5.3.0/packages/create-lwc-plugin) | Wizard/CLI to scaffold a plugin package | Developer tooling |

## Candela implications

- The six built-in core series remain Line, Area, Baseline, Bar, Candlestick, and Histogram. Plugin series such as Scatter, HLC Area, Stacked Area, and Rounded Candles must not be counted as built-in series.
- Several official plugins depend on custom-series or primitive contracts. Their feasibility depends on the extension API, renderer-neutral view lifecycle, hit testing, autoscale contribution, and pane/axis views.
- Accessibility is a host/application integration concern as well as a chart interaction contract; native keyboard and assistive-technology behavior should be designed explicitly.
- Image/text watermark functionality overlaps core plugin factories; compare package behavior and core factory behavior separately before deciding whether Candela needs one or both abstractions.
- Plugin preview-kit and authoring CLI are not runtime chart features and should not become core dependencies.

Source of truth: the v5.3.0 packages/ tree and each package.json/README. Do not assume package versions, API contracts, or compatibility from the current default branch.