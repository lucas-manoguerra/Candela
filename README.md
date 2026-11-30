# apex-chart

A framework-independent Rust charting core used by ApexTrader.

## Viewport ownership

The crate owns numeric chart navigation primitives:

- `HorizontalViewport`: logical-time navigation, horizontal zoom/pan, visible ranges, fitting, and resize policy.
- `VerticalViewport`: price-axis zoom/pan, automatic range state, margins, inversion, scale conversion, and coordinate transforms.
- `PriceScale`: reusable price-scale configuration and coordinate mapping.

Application code is responsible for adapting domain values (for example, `rust_decimal::Decimal` prices), layout rectangles, and UI input into the crate's numeric API. The crate must not depend on the desktop application, `egui`, `eframe`, or GPU APIs.

## Scene series styling

`ChartScene` owns the style used to build its semantic series layer. Start with the
crate defaults and override only the properties your application needs:

```rust
use apex_chart::{ChartScene, SeriesRenderStyle};
use apex_chart::rendering::RenderColor;

let style = SeriesRenderStyle {
    bullish_color: RenderColor::rgba(8, 153, 129, 255),
    bearish_color: RenderColor::rgba(242, 54, 69, 255),
    ..SeriesRenderStyle::default()
};
let scene = ChartScene::empty().with_series_style(style);
```

The style is consumed by the core's series-data builder; renderer adapters only
translate the resulting semantic geometry into their graphics API.

## Vertical viewport

`VerticalViewport` accepts finite `f64` values in the configured scale domain. Call `update_auto_range(min, max)` to establish its automatic range, then use `value_to_coordinate` and `coordinate_to_value` with plot bounds. Percentage mode requires a positive percentage base. Invalid geometry and invalid values return `None` or a typed error without partially mutating state.

The application-facing `Viewport` remains a compatibility adapter during migration. Existing call sites should move to the crate-owned vertical API incrementally; do not duplicate scale calculations in new application code.

## Validation

Run the workspace checks from the repository root:

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Criterion benchmarks are intentionally deferred until the viewport migration and its behavioral parity checks are complete.

### Building scenes from the native model

`ChartScene::from_model` composes a render scene from typed series owned by
`ChartModel`. The scene borrows the model data, so the model remains the single
source of truth while rendering stays independent of the host application and
its UI framework.

```rust
use apex_chart::{ChartScene, ChartSceneConfig};
use apex_chart::chart_model::ChartModel;
use apex_chart::series::SeriesId;

let model = ChartModel::new();
let scene = ChartScene::from_model(
    &model,
    SeriesId::new(1), // candlestick series
    SeriesId::new(2), // histogram series
    ChartSceneConfig::default(),
);
```

The constructor validates series identity and kind, derives the shared logical
candle count from the model time scale, and derives the visible volume maximum
from the selected histogram series. Horizontal and vertical navigation state
also belongs to `ChartModel`; update it through `horizontal_viewport_mut()` and
`vertical_viewport_mut()` before building a scene. `ChartSceneConfig` therefore
contains only frame-specific presentation inputs, not a second copy of model
state.
