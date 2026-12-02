# Candela

**A native Rust charting library for financial and time-series data.**

[![CI](https://github.com/lucas-manoguerra/Candela/actions/workflows/ci.yml/badge.svg)](https://github.com/lucas-manoguerra/Candela/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](https://github.com/lucas-manoguerra/Candela/blob/main/LICENSE)
[![MSRV: 1.88](https://img.shields.io/badge/MSRV-1.88%2B-orange.svg)](https://www.rust-lang.org/)

Candela is an independent, extensible charting engine written in Rust. Its initial behavioral reference is [TradingView Lightweight Charts 5.3.0](https://github.com/tradingview/lightweight-charts/tree/v5.3.0). Candela is a native Rust implementation, not a wrapper around the TypeScript library.

> **Early development:** Candela is not yet feature-complete or API-stable. It is not recommended for production use. The project is actively tracking behavioral parity against the v5.3.0 reference.

## Goals

- A framework-independent charting core with explicit, documented contracts.
- Accurate financial time-series behavior, including time and price scales.
- Extensible series, formatters, localization, and interaction semantics.
- Renderer-neutral scene composition and geometry.
- Correctness, maintainability, and cross-platform behavior before optimization.
- A Rust-first developer experience with examples, tests, and comprehensive Rustdoc.

## Current capabilities

The current implementation includes:

- Typed candlestick and histogram series, time points, and a chart model.
- Horizontal and vertical viewports, logical ranges, price scales, and autoscaling.
- Price and time axis tick selection, layout, and formatting.
- Framework-neutral interaction events, hit testing, and navigation.
- Renderer-neutral chart scenes, render layers, and geometry.
- ICU4X-backed locale-aware date and time formatting.
- Runtime callbacks for time, price, and percentage labels.
- Independent default left/right price scales and explicit overlay scale state.
- Multi-axis layout and per-axis rendering contracts.

This list describes implemented foundations, not complete upstream parity. See the [compatibility status](docs/architecture/compatibility.md) for known gaps and the criteria used to mark a feature complete.

## Getting started

The public API is still evolving. The repository includes a compiling model-to-scene example:

~~~bash
cargo run --example native_model_scene
~~~

A minimal example of the current API:

~~~rust
use candela_chart::histogram::{HistogramPoint, HistogramSeries};
use candela_chart::layout::ChartLayout;
use candela_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use candela_chart::time_point::TimePoint;
use candela_chart::{ChartModel, ChartScene, ChartSceneConfig};

let candle_id = SeriesId::new(1);
let volume_id = SeriesId::new(2);

let first = TimePoint::new(0, 60_000, 60_000).expect("valid first time");
let second = TimePoint::new(60_000, 120_000, 60_000).expect("valid second time");

let mut candles = CandlestickSeries::new(candle_id);
candles.replace_all([
    CandlestickPoint::new(first, 100.0, 105.0, 99.0, 103.0).expect("valid first candle"),
    CandlestickPoint::new(second, 103.0, 108.0, 102.0, 106.0).expect("valid second candle"),
]).expect("valid series data");

let mut volume = HistogramSeries::new(volume_id);
volume.replace_all([
    HistogramPoint::new(first, 500.0).expect("valid first volume"),
    HistogramPoint::new(second, 700.0).expect("valid second volume"),
]).expect("valid series data");

let mut model = ChartModel::new();
model.add_series(candles).expect("unique candle series");
model.add_histogram_series(volume).expect("unique volume series");
model.horizontal_viewport_mut().fit_content(2, 800.0);
model.vertical_viewport_mut().update_auto_range(99.0, 108.0);

let scene = ChartScene::from_model(
    &model,
    candle_id,
    volume_id,
    ChartSceneConfig {
        screen_width: 800.0,
        screen_height: 600.0,
        ..Default::default()
    },
).expect("valid scene");
let layout = ChartLayout::compute(800.0, 600.0);
let series_layer = scene.build_series_layer(&layout);
assert_eq!(series_layer.candles.len(), 2);

# Ok::<(), Box<dyn std::error::Error>>(())
~~~

The complete executable example is in [examples/native_model_scene.rs](examples/native_model_scene.rs).

## GUI examples

The `examples/` workspace contains native trading-chart integrations built on a shared Binance market-data support crate:

- [egui](examples/egui) | [iced](examples/iced) | [GTK4](examples/gtk4) | [Relm4](examples/relm4) | [Slint](examples/slint) | [Rune](examples/rune).

Rune is the native GPU-rendered UI framework from [anomalyco/rune](https://github.com/anomalyco/rune). Its example is pinned to an immutable upstream development revision and supports deterministic headless previews.

## Architecture

Candela keeps chart semantics independent from a GUI toolkit or graphics backend.

| Area | Responsibility |
| --- | --- |
| Data and model | Series, observations, time points, chart state |
| Scales and transforms | Logical ranges, price/time transforms, viewports |
| Axes and layout | Tick selection, labels, axis geometry |
| Interaction | Events, hit testing, gestures, navigation |
| Scene composition | Renderer-neutral layers and geometry |
| Localization | ICU4X-backed locale-aware formatting |
| Adapters | Optional host input and rendering integrations |

The core does not depend on a GUI framework or GPU API. Renderer integrations belong outside the core and consume its documented scene and geometry contracts.

Read the [architecture guide](docs/architecture/README.md) and [project standards](docs/standards/README.md).

Additional guides: [implementation status](docs/architecture/implementation-status.md), [renderer contract](docs/architecture/renderer-contract.md), [time and localization](docs/architecture/time-localization.md), [integration](docs/integrations/README.md), [versioning](docs/releases/versioning.md), and [roadmap](ROADMAP.md).

Documentation languages: [English](README.md), [Español](docs/i18n/es/README.md), [Português (Brasil)](docs/i18n/pt-BR/README.md), [日本語](docs/i18n/ja/README.md), [简体中文](docs/i18n/zh-CN/README.md), [한국어](docs/i18n/ko/README.md).

## Compatibility and roadmap

The reference implementation is pinned to TradingView Lightweight Charts tag v5.3.0. Candela tracks behavior, not TypeScript implementation details. Parity requires identified upstream behavior, a complete implementation for the declared scope, regression tests, and documentation of intentional differences.

See [compatibility and parity](docs/architecture/compatibility.md). Performance benchmarking and optimization are deliberately secondary to functional parity.

## Development

Requirements: Rust 1.88 or newer, Cargo, and Git.

~~~bash
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo doc --workspace --no-deps --locked
~~~

Criterion benchmarks are maintained in benches/ and can be run with cargo bench after functional parity gates are met.

See the [development guide](docs/development/README.md).

## Internationalization

English is the canonical language for source code, public API documentation, issues, and pull requests. Documentation translations are being established for English, Spanish, Brazilian Portuguese, Japanese, Simplified Chinese, and Korean.

See the [localization policy](docs/i18n/README.md). Technical identifiers, Rustdoc symbols, and code examples remain in English.

## Contributing

Contributions are welcome. Please read the [Contributing guide](CONTRIBUTING.md), [Code of Conduct](CODE_OF_CONDUCT.md), [Governance](GOVERNANCE.md), [Support](SUPPORT.md), and [Security policy](SECURITY.md).

Use the GitHub issue forms for bugs, feature proposals, and upstream parity gaps.

## License and attribution

Candela is licensed under the [Apache License, Version 2.0](https://github.com/lucas-manoguerra/Candela/blob/main/LICENSE). See [NOTICE](https://github.com/lucas-manoguerra/Candela/blob/main/NOTICE) for upstream attribution.

Candela is an independent project and is not affiliated with, endorsed by, or sponsored by TradingView.