# apex-chart

`apex-chart` is an internal Rust-native reimplementation targeting complete behavioral parity with TradingView Lightweight Charts v5.3.0. The upstream reference is pinned to tag v5.3.0 at commit 0bad38a070220e6315aa779bb80483fe97cf6d1b. The current crate is an architectural foundation, not yet complete feature parity. It owns chart data,
time/price scales, viewport state, layout, interaction semantics, hit testing,
autoscaling, scene composition, and renderer-neutral geometry. The host
application owns market-data providers and adapts native scene output to a UI or
graphics backend.

The complete v5.3.0 feature inventory, ownership boundaries, and verified parity
status are tracked in docs/architecture/lightweight-charts-parity.md. The
current work adds native ICU4X-backed time localization, runtime formatter
callbacks, per-series price formatting, independent default left/right and
overlay viewports, and left-axis rendering. Simultaneous composition of multiple
overlay price axes and the remaining upstream feature surface are still pending.
Do not begin benchmark measurement or performance optimization until the parity
gates in that document are complete.

The data_layer module is the first native implementation slice for normalized series rows, whitespace, shared time indexing, and update responses. It is not yet the ChartModel data owner and does not yet cover complete v5.3 time-scale behavior or custom horizontal-scale plugins. Those remain explicit parity work.

The 	ime module introduces UtcTimestamp in the upstream public seconds unit, validated Gregorian BusinessDay values, ChartTime, and the HorizontalScaleBehavior strategy contract. Its default implementation normalizes built-in time values to UTC milliseconds for the current internal index. This contract is not wired into DataLayer yet; that integration is a separate migration step. The same module now includes the v5.3.0 tick-mark weight values, UTC calendar/intraday boundary classification, first-point spacing estimate, and suffix recalculation semantics; `TimeScale` now stores one weight per sorted unique timestamp and keeps the weights aligned during full rebuilds and monotonic appends. The visual tick-mark selection, spacing/cache algorithm, and custom horizontal-scale behavior remain to be migrated.

The core has no dependency on `egui`, `eframe`, `wgpu`, or application-domain
modules. Renderer adapters should consume `ChartScene`, `ChartLayout`,
`RenderLayer`, and `RenderGeometry`; UI primitives and GPU resource management
stay outside this crate.

## Quick start: model to scene

The model is the single owner of series and navigation state. Build typed series,
add them to the model, configure the viewports, and create a borrowed scene:

```rust
use apex_chart::layout::ChartLayout;
use apex_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use apex_chart::histogram::{HistogramPoint, HistogramSeries};
use apex_chart::time_point::TimePoint;
use apex_chart::{ChartModel, ChartScene, ChartSceneConfig};

let candle_id = SeriesId::new(1);
let volume_id = SeriesId::new(2);
let mut candles = CandlestickSeries::new(candle_id);
let mut volumes = HistogramSeries::new(volume_id);

let first_time = TimePoint::new(0, 60_000, 60_000).expect("valid time point");
let second_time = TimePoint::new(60_000, 120_000, 60_000).expect("valid time point");
candles.replace_all([
    CandlestickPoint::new(first_time, 100.0, 105.0, 99.0, 103.0).expect("valid candle"),
    CandlestickPoint::new(second_time, 103.0, 108.0, 102.0, 106.0).expect("valid candle"),
]).expect("unique candle timestamps");
volumes.replace_all([
    HistogramPoint::new(first_time, 500.0).expect("valid volume"),
    HistogramPoint::new(second_time, 700.0).expect("valid volume"),
]).expect("unique volume timestamps");

let mut model = ChartModel::new();
model.add_series(candles).expect("unique candle series id");
model.add_histogram_series(volumes).expect("unique volume series id");
model.horizontal_viewport_mut().fit_content(2, 800.0);
model.vertical_viewport_mut().update_auto_range(99.0, 108.0);

let scene = ChartScene::from_model(
    &model,
    candle_id,
    volume_id,
    ChartSceneConfig { screen_width: 800.0, screen_height: 600.0, ..Default::default() },
).expect("series ids and kinds match");
let layout = ChartLayout::compute(800.0, 600.0);
let series_layer = scene.build_series_layer(&layout);
let overlay_layer = scene.build_configured_overlay_layer(&layout).expect("valid chart locale");
assert_eq!(series_layer.candles.len(), 2);
assert!(layout.is_valid());
let _ = overlay_layer;
```

A complete compiling version of this flow lives in
[`examples/native_model_scene.rs`](examples/native_model_scene.rs).

## Ownership and core modules

- ChartModel: authoritative owner of typed series, price scales, and
  independent vertical viewports for the default left/right scales and every
  explicit overlay scale. Use left_vertical_viewport_mut(),
  right_vertical_viewport_mut(), or overlay_vertical_viewport_mut(id) for
  direct configuration. Series-targeted navigation methods route mutations to
  the assigned scale; legacy vertical_viewport_mut() continues to address the
  default right scale.
- `series`, `histogram`, `time_point`, `time_scale`: typed market observations
  and shared logical time coordinates. Values entering the core are `f64`;
  applications should validate/convert their own decimal or provider types at
  the boundary.
- `horizontal_viewport`, `vertical_viewport`, `price_scale`: independent time
  and price navigation, autoscale, margins, inversion, and scale transforms.
- `interaction`: framework-neutral events, options, and
  `InteractionController`, which mutates `ChartModel` directly.
- `layout`, `axes`, `autoscale`, `hit_testing`: semantic layout, axis ticks,
  visible-data range calculation, and chart hit testing.
- `scene`, `rendering`, `series_rendering`: borrowed scene composition,
  semantic overlay/series layers, and renderer-neutral geometry.

## Interaction

Translate host input into `InteractionEvent` values and dispatch them through
`InteractionController::on_event(&mut model, candle_count, &event)`. Configure
gesture policy with `InteractionOptions`. The controller does not depend on a
windowing or UI framework.

## Renderer adapter contract

A renderer computes or receives a `ChartLayout`, asks `ChartScene` for its
series and overlay layers, and translates those semantic values into its target
API. `build_geometry` converts series render data to neutral vertices. Do not
put GPU handles, `egui::Painter`, textures, or window-system objects in the core.

## Benchmarking

Criterion scaffolding is kept ready while the migration is completed. Do not run
benchmarks or claim performance improvements until the native migration is
complete and a reproducible release-mode baseline is established. From the
workspace root, the benchmark command is:

```sh
cargo bench -p apex-chart --bench transforms
cargo bench -p apex-chart --bench autoscale
```

## Validation

Run the workspace checks from the repository root:

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo doc --workspace --no-deps --locked
```

### Horizontal tick marks

The native time scale assigns upstream-compatible temporal weights, estimates the first point's weight from average spacing, and provides a selector for visible axis marks ordered by descending weight priority. `TickMarks` keeps weight buckets, supports incremental suffix replacement, optional data-index filtering, uniform distribution, and cache invalidation when spacing or data revisions change. The `time_axis_labels` module composes visible weighted selection, whitespace filtering, configurable formatting, renderer-supplied logical coordinates, and edge-aware layout into one renderer-neutral pipeline. `TickMarkLabelCache` provides bounded least-recently-used label caching keyed by timestamp, weight, formatting options, and a caller-managed formatter revision; increment that revision when custom formatter or locale state changes, or clear the cache explicitly. The legacy axis remains unchanged until upstream formatting and alignment parity is verified end to end. Full upstream formatting, layout, and rendering parity remains in progress.

### Tick mark formatting

`tick_mark_formatter` maps temporal weights to upstream tick-mark types. `IcuDateTimeFormatter` supplies locale-aware CLDR labels for year, month, day, time, and time-with-seconds. Applications can still provide a `TickMarkFormatter`; returning `None` falls back to ICU4X when using `ChartLocalization`, or to the deterministic UTC formatter in the legacy pipeline.
### Time-axis label layout

The time_axis_layout module ports the v5.3 edge-alignment decision independently from drawing. It accepts
formatted labels and renderer-provided text measurements, identifies marks that need alignment
near fixed edges, and computes a centered label coordinate constrained to the axis bounds. It
does not measure fonts or depend on a graphics backend; collision selection and full axis
rendering parity remain separate work.

### Locale-aware time formatting

`icu_localization` uses ICU4X 2.4 with compiled CLDR data and BCP 47 locale identifiers. `LocalizationOptions` configures `locale`, the Lightweight Charts-compatible `date_format` tokens (`yyyy`, `yy`, `MMMM`, `MMM`, `MM`, `dd`), `time_visible`, and `seconds_visible`. `ChartLocalization` owns the ICU4X formatter, formats date and crosshair labels, implements `TickMarkFormatter`, and exposes a configuration revision for `TickMarkLabelCache`. Use `build_time_axis_labels_with_localization` to connect it to visible tick selection, formatting, caching, and layout. UTC remains the timestamp interpretation; locale controls presentation and does not shift market data into a local time zone. ChartSceneConfig carries LocalizationOptions from chart construction into ChartScene. ApexTrader ChartState owns the active options and the desktop presentation passes them into the scene configuration; the egui painter consumes the configured overlay path. build_configured_overlay_layer constructs the ICU4X-backed formatter from that scene configuration and applies it to visible time-axis labels and crosshair labels. set_localization_options replaces the configuration for subsequent frames. Invalid BCP 47 locales are returned as IcuLocalizationError rather than silently falling back. The lower-level build_overlay_layer_with_chart_localization remains available when the host owns formatter lifecycle. It preserves the existing tick selection, coordinates, tick marks, and grid geometry while replacing label text with ICU4X output. The lower-level cached tick-label pipeline is also available for renderers that own tick selection and text measurement. Exact parity with every JavaScript `Intl.DateTimeFormat` option and every upstream chart behavior remains ongoing.

### Runtime localization callbacks

`ChartFormatters` keeps host callbacks separate from hashable `LocalizationOptions`. Its tick callback follows the v5.3 `tickMarkFormatter(time, tickMarkType, locale)` contract: timestamps are UTC milliseconds at this native boundary, `TickMarkType` preserves the upstream category, locale is passed as BCP 47, and `None` selects the ICU4X fallback. Its time callback follows `timeFormatter(time)` for crosshair labels; when absent, the configured ICU4X date/time output is used. Supply a new explicit callback revision whenever callback behavior or captured state changes; the revision participates in `ChartLocalizationRuntime::revision()` and therefore can be used as the formatter revision in `TickMarkLabelCache`. `ChartScene::build_overlay_layer_with_runtime` applies both callbacks without coupling the core to a host UI or renderer. The simpler `ChartSceneConfig` and `build_configured_overlay_layer` APIs remain available unchanged.

The runtime formatter set also mirrors the upstream price localization hooks: priceFormatter, 	ickmarksPriceFormatter, percentageFormatter, and 	ickmarksPercentageFormatter. Batch tickmark callbacks receive the complete visible value slice and must return the same number of labels; an invalid-length batch result falls back to the corresponding single-value callback, then to the native labels. Price and percentage callbacks are independent. Callback revisions are explicit and replace the prior formatter revision when callbacks are updated.

### Series price formats

PriceFormat is a renderer-neutral per-series contract for the upstream built-in price, olume, and percent formats, plus the custom extension point. It preserves optional explicit precision, min_move, and an optional base override; precision is inferred from min_move when omitted. The native formatter rounds prices to the configured movement step, retains explicit trailing zeroes, formats compact volume suffixes, and keeps percentage formatting distinct. CandlestickSeries and HistogramSeries own independent format settings. Custom formatting remains a runtime callback concern and is not stored in the equality-comparable series options.


### Price-scale formatter source resolution

ChartModel::resolved_price_format_source selects the source with the lowest
pane-wide series order among the series attached to the same scale. The order is stable on insertion, is renumbered
when a series is removed, and can be changed with set_series_z_order; formatter resolution is derived from the
current model state, so scale reassignment and format changes are reflected immediately. Candlestick and histogram
series both participate as price-data sources. Unassigned series use the default right scale unless explicitly assigned
to the default left scale. Every explicit overlay PriceScaleId owns an independent vertical viewport and autoscale
domain; overlays never borrow a formatter or viewport from another scale. vertical_viewport_for_series and its
mutable counterpart resolve the active viewport from the series assignment. Series-targeted pan/zoom and price-scale
mode setters mutate only that assigned viewport. Pane ownership, multiple panes, per-scale axis layout, and routing
pointer gestures from each rendered axis into its matching scale remain parity work; the current ChartScene still
composes one primary price viewport for its candlestick series. Interaction adapters can identify an individual
price axis with ScaleAxis::PriceForSeries(series_id); axis drag, wheel zoom, and double-click autoscale then mutate
only the viewport assigned to that series, while the legacy Price axis remains mapped to the default right scale.
The application input adapter now reserves a left price-axis gutter when the primary candlestick series is assigned
to the default left scale and routes gestures in that gutter to that series. The core scene and egui painter render
left-side price labels, right-aligned text, inward tick marks, axis background/divider, and the current-price marker
on that side. Simultaneous axes for multiple overlay scales remain outstanding.
