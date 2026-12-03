# Lightweight Charts v5.3.0 — public API surface

This page distinguishes root package exports from API interfaces used by exported factory functions. The API Reference documents many contracts, but not every interface is individually re-exported as a named symbol from the package root. The package entry point src/index.ts is authoritative for root exports.

## Root exports verified in src/index.ts

### Factories and helpers
- createChart
- createChartEx
- defaultHorzScaleBehavior
- createOptionsChart
- createYieldCurveChart
- isBusinessDay
- isUTCTimestamp
- version
- customSeriesDefaultOptions

### Built-in series definitions
- LineSeries
- AreaSeries
- BaselineSeries
- BarSeries
- CandlestickSeries
- HistogramSeries

### Enums and values
- LineStyle
- LineType
- TrackingModeExitMode
- CrosshairMode
- MismatchDirection
- PriceScaleMode
- PriceLineSource
- LastPriceAnimationMode
- ColorType
- TickMarkType

### Explicitly exported custom-series types
- ICustomSeriesPaneView
- ICustomSeriesPaneRenderer
- CustomBarItemData
- CustomData
- CustomSeriesHitTestResult

### Built-in plugin factories
- createTextWatermark
- createImageWatermark
- createSeriesMarkers
- createUpDownMarkers

The repository also ships separately packaged official plugins under packages/. They are not additional root exports or built-in series. See [plugins.md](plugins.md) for the package catalog and extension classification.

## Main API contracts and methods

The following interfaces define the observable API shape used by factories and returned handles. Candela should preserve the conceptual grouping while choosing ownership-safe Rust handles and Result-based errors.

### Chart handle — IChartApi / IChartApiBase
- Series creation/removal: addSeries, addCustomSeries, removeSeries.
- Lifecycle/surface: remove, resize, autoSizeActive, chartElement, takeScreenshot.
- Configuration: applyOptions, options.
- Scales: priceScale, timeScale, horzBehaviour.
- Events: subscribe/unsubscribe click, double-click, and crosshair-move handlers.
- Crosshair: setCrosshairPosition, clearCrosshairPosition.
- Panes: addPane, panes, removePane, swapPanes, paneSize.
Upstream: https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/api/ichart-api.ts and chart-api.ts.

### Series handle — ISeriesApi
- Data: setData, update, pop, data, dataByIndex, barsInLogicalRange, lastValueData.
- Configuration: applyOptions, options, seriesType, priceFormatter.
- Coordinates/scales: priceToCoordinate, coordinateToPrice, priceScale.
- Data events: subscribeDataChanged, unsubscribeDataChanged.
- Price lines: createPriceLine, removePriceLine, priceLines.
- Extensions: attachPrimitive, detachPrimitive.
- Pane/order: moveToPane, getPane, seriesOrder, setSeriesOrder.
Upstream: https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/api/iseries-api.ts and series-api.ts.

### Time scale handle — ITimeScaleApi
- Visible ranges: getVisibleRange, setVisibleRange, getVisibleLogicalRange, setVisibleLogicalRange.
- Navigation: scrollPosition, scrollToPosition, scrollToRealTime, fitContent, resetTimeScale.
- Conversion: logicalToCoordinate, coordinateToLogical, timeToIndex, timeToCoordinate, coordinateToTime.
- Geometry: width, height.
- Configuration: applyOptions, options.
- Events: subscribe/unsubscribe visible time range, visible logical range, and size changes.
Upstream: https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/api/itime-scale-api.ts and time-scale-api.ts.

### Price scale handle — IPriceScaleApi
- Configuration: applyOptions, options.
- Geometry/range: width, setVisibleRange, getVisibleRange.
- Autoscale: setAutoScale.
Upstream: https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/api/iprice-scale-api.ts and price-scale-api.ts.

### Pane handle — IPaneApi
- Geometry/order: getHeight, setHeight, moveTo, paneIndex, getStretchFactor, setStretchFactor.
- Membership: getSeries.
- Scale: priceScale.
- Lifecycle: setPreserveEmptyPane, preserveEmptyPane.
- Extensions/surface: attachPrimitive, detachPrimitive, getHTMLElement.
- Series creation: addSeries, addCustomSeries.
getHTMLElement is browser-specific; Candela needs a native pane/surface contract, not a DOM handle.
Upstream: https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/api/ipane-api.ts and pane-api.ts.

### Price line handle — IPriceLine
- Configuration: applyOptions, options.
Upstream: https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/api/iprice-line.ts and price-line-api.ts.

### Primitive contracts
Series and pane primitives expose lifecycle callbacks, view invalidation, renderers, axis views, z-order, hit testing, and optional autoscale information. They are extension contracts, not built-in chart features. Upstream: src/api/iseries-primitive-api.ts and src/api/ipane-primitive-api.ts.

## Additional API and extension contracts

The v5.3.0 source also defines these named contracts. Some are return types or extension types and are not individually re-exported from the package root:

- Chart factories/handles: IChartApi, IChartApiBase, IYieldCurveChartApi.
- Horizontal scale: IHorzScaleBehavior, including the default time behavior and the price-based yield-curve behavior.
- Primitive contracts: ISeriesPrimitive, IPanePrimitive, ISeriesPrimitiveWrapper, IPanePrimitiveWrapper, IPrimitivePaneView, IPrimitivePaneRenderer, IPrimitivePaneRendererOptions, IPrimitiveWrapper, IPrimitiveWithOptions, IPanePrimitiveWithOptions.
- Built-in plugin handles: ISeriesMarkersPluginApi, ISeriesUpDownMarkerPluginApi, ITextWatermarkPluginApi, IImageWatermarkPluginApi.
- Custom-series view/render contracts: ICustomSeriesPaneView, ICustomSeriesPaneRenderer, CustomSeriesHitTestResult.

Primitive lifecycle includes attach/detach, update/invalidation, pane views, price/time-axis views, z-order, hit testing, and optional autoscale information. Custom horizontal-scale behavior owns time-item conversion, ordering, keying, formatting, and coordinate-to-time conversion; it is not merely a date formatter.

Upstream sources: src/api/iseries-primitive-api.ts, src/api/ipane-primitive-api.ts, src/model/ihorz-scale-behavior.ts, src/plugins/series-markers/, src/plugins/up-down-markers-plugin/, src/plugins/text-watermark/, and src/plugins/image-watermark/.

## Data and time type families

The API has typed data shapes for each built-in series rather than one untyped map:
- Single-value: SingleValueData, LineData, AreaData, BaselineData, HistogramData.
- OHLC: OhlcData, BarData, CandlestickData.
- Gaps/custom: WhitespaceData, CustomData, CustomSeriesWhitespaceData, CustomBarItemData.
- Time: UTCTimestamp, BusinessDay, Time, InternalHorzScaleItem, Logical, LogicalRange, TimePointIndex.
- Lookup/ranges: MismatchDirection, BarsInfo, IRange, LastValueDataResult.

Canonical contracts: src/model/series-data.ts, src/model/horz-scale-behavior-time/types.ts, and src/api/iseries-api.ts.

## Configuration families

Options are grouped by owner and series type. Important v5.3.0 families include:
- Chart: ChartOptionsBase, ChartOptions, TimeChartOptions, layout, grid, crosshair, scroll, scale, and localization options.
- Time scale: TimeScaleOptions, HorzScaleOptions, tick/label formatting, visible-range behavior, spacing, offsets, and interaction flags.
- Price scale: PriceScaleOptions, OverlayPriceScaleOptions, VisiblePriceScaleOptions, scale mode, margins, inversion, range, and price formatting.
- Common series: SeriesOptionsCommon, SeriesOptionsMap, SeriesPartialOptionsMap, SeriesStyleOptionsMap.
- Per-series: LineSeriesOptions, AreaSeriesOptions, BaselineSeriesOptions, BarSeriesOptions, CandlestickSeriesOptions, HistogramSeriesOptions, CustomSeriesOptions.
- Primitives/markers/watermarks: marker options, price-line options, custom series/pane primitive contracts, text/image watermark options.

Defaults live in src/api/options/. The detailed options inventory must record defaults and partial-update semantics, not just property names.

## Current Candela facade (implemented slice)

Candela now exposes a high-level Rust facade from src/lib.rs and candela_chart::prelude:

- Chart::new creates default model state.
- Chart::add_candlestick_series and Chart::add_histogram_series allocate internal identities and return opaque typed handles.
- CandlestickSeriesHandle and HistogramSeriesHandle expose set_data, update, owned data readback, len, is_empty, and remove.
- Chart clones share state; series handles are weakly owned. Series removal, explicit chart removal, and final chart-owner drop invalidate handles deterministically.
- Chart and the initial handles are Send + Sync. Operations on one chart are serialized internally; synchronization guards are not exposed.

This is only the first #71 API slice. It does not yet implement chart-wide options, series styling options, events/subscriptions, immutable renderer snapshots, or the four remaining built-in series. See [the public facade guide](../../api/public-chart-facade.md) and [ADR 0008](../../design/0008-public-chart-api-ownership.md).
## Candela mapping (current)

Candela's public entry point is src/lib.rs. It exposes both the low-level ChartModel and the initial high-level Chart facade with opaque Candlestick and Histogram handles. ChartModel continues to support stable panes, default/overlay price scales, shared time, renderer-neutral scene composition, interaction events/controllers, locale formatting, and series markers. The facade is intentionally limited to the two implemented series kinds; options, snapshots, subscriptions, and the other four built-in series remain tracked by #71. See coverage.md for feature-level status.
