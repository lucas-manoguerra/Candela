# Candela + Rune desktop example

This example builds a native trading terminal with [Rune](https://github.com/anomalyco/rune), the GPU-rendered Rust UI framework. Candela remains the chart model and renderer-neutral scene source; Rune owns the native window, layout, controls, and GPU presentation.

## Run

```powershell
cargo run --manifest-path examples/rune/Cargo.toml
```

The app starts with deterministic sample candles, then loads 500 candles and live kline updates from Binance. Use the symbol and timeframe controls to switch markets. Feed generations prevent late events from a previous selection from overwriting the active chart.

## Chart interaction

- Drag horizontally over the plot to pan through history.
- Use the mouse wheel to zoom the time scale; the zoom is clamped to the chart model's supported range.
- Use a precise trackpad/touch scroll to pan horizontally, and a pinch gesture to zoom.
- Move the pointer over the plot to display Candela's price/time crosshair and axis badges.
- Price, volume, and time axis labels are rendered from Candela's scene output and follow the actual Rune canvas allocation.

## Headless preview

```powershell
cargo run --manifest-path examples/rune/Cargo.toml -- --snap target/candela-rune.png
```

Headless runs use deterministic sample data and do not require network access or a display server.

## Rune dependency pin

Rune is pre-release. This example is an isolated nested workspace with its own `Cargo.lock`, and pins `anomalyco/rune` to revision `36b387414a99c902f072933474376ebf4ba710d3`. Its `[patch.crates-io]` entries stay in this manifest so Rune's fast-moving GPU and text dependencies do not perturb the other toolkit examples. When updating Rune, update the dependency and every patch together after checking the upstream `Cargo.toml`. The main Candela workspace keeps its Rust 1.88 MSRV; this pre-release example is tested on stable Rust.

## Platform prerequisites

- Windows: MSVC toolchain and Visual Studio C++ build tools.
- Linux: `libxkbcommon-dev`, `libwayland-dev`, X11 development libraries, `pkg-config`, and a working GPU/Vulkan driver for visible desktop rendering. Headless snapshots need no display server.
- macOS: Xcode command-line tools.
