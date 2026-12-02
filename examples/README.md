# UI toolkit examples

These standalone applications demonstrate the same Candela trading-chart workflow in different Rust UI ecosystems. The core crate stays renderer- and GUI-independent; each host presents Candela's renderer-neutral scene through its native drawing or image API.

## Core-only example

The renderer-neutral model-to-scene walkthrough remains available from the root package:

```bash
cargo run --example native_model_scene
```

## Shared application contract

Every desktop example uses the same initial defaults and layout:

- **Symbol:** `BTCUSDT`, with a selector for `BTCUSDT`, `ETHUSDT`, `SOLUSDT`, `BNBUSDT`, and `XRPUSDT`.
- **Timeframe:** `1m`, with `3m`, `5m`, `15m`, `30m`, `1h`, `2h`, `4h`, `1d`, and `1w` options.
- **Main area:** Candela candlestick chart with volume bars and price/time axes.
- **Top toolbar:** symbol and timeframe selectors plus connection status.
- **Right sidebar:** initially empty, approximately 64 px wide, resizable, with a 40 px minimum.
- **Market data:** 500 historical klines from Binance public REST, followed by public WebSocket kline updates. Recent history is merged after reconnects, filling gaps and de-duplicating timestamps. No API key is required.

The reusable transport and market-data types live in `support/`; toolkit projects should not reimplement Binance parsing or reconnect behavior.

## Available projects

| Toolkit | Project | Local launch |
| --- | --- | --- |
| egui / eframe | [`egui/`](egui/) | `cargo run --manifest-path examples/egui/Cargo.toml` |
| iced | [`iced/`](iced/) | `cargo run --manifest-path examples/iced/Cargo.toml` |
| GTK4 | [`gtk4/`](gtk4/) | `cargo run --manifest-path examples/gtk4/Cargo.toml` (Linux) |
| Relm4 | [`relm4/`](relm4/) | `cargo run --manifest-path examples/relm4/Cargo.toml` (Linux) |
| Slint | [`slint/`](slint/) | `cargo run --manifest-path examples/slint/Cargo.toml` |
| Dioxus Desktop | planned | - |
| Rune (Anomaly) | [`rune/`](rune/) | `cargo run --manifest-path examples/rune/Cargo.toml` |

From a clean machine with Rust installed, run and launch the egui project without cloning the repository:

- **macOS / Linux:** `cargo install --git https://github.com/lucas-manoguerra/Candela.git --locked candela-egui-example && candela-egui-example`
- **PowerShell:** `cargo install --git https://github.com/lucas-manoguerra/Candela.git --locked candela-egui-example; if ($LASTEXITCODE -eq 0) { candela-egui-example }`
- **Linux (GTK4):** `cargo install --git https://github.com/lucas-manoguerra/Candela.git --locked candela-gtk4-example && candela-gtk4-example`
- **Linux (Relm4):** `cargo install --git https://github.com/lucas-manoguerra/Candela.git --locked candela-relm4-example && candela-relm4-example`
- **Slint:** `cargo install --git https://github.com/lucas-manoguerra/Candela.git --locked candela-slint-example && candela-slint-example`
- **PowerShell (Slint):** `cargo install --git https://github.com/lucas-manoguerra/Candela.git --locked candela-slint-example; if ($LASTEXITCODE -eq 0) { candela-slint-example }`

The Iced and Relm4 projects use the same pattern with the package and binary names `candela-iced-example` and `candela-relm4-example`.

Local commands build and launch directly from the checkout. Each remote one-liner becomes usable after its corresponding example PR is merged into the default branch.

## Platform prerequisites

- egui/eframe: no toolkit-specific system packages on supported desktop targets; a working graphics stack is required.
- GTK4 and Relm4: native GTK 4 development/runtime libraries are required (Debian/Ubuntu: `sudo apt install build-essential pkg-config libgtk-4-dev`). Both examples are initially supported on Linux.
- Slint: native desktop backend for Windows, macOS, and Linux. Debian/Ubuntu build dependencies: `sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev libx11-dev libfontconfig1-dev`.
- Rune: native GPU-rendered UI; see [rune/README.md](rune/README.md) for its pinned upstream revision and platform prerequisites. Headless snapshots use deterministic data and do not need a display server.
- Other toolkits: see each project's README for platform-specific prerequisites and MSRV.

## Binance endpoints

The support crate uses `https://data-api.binance.vision/api/v3/klines` for history and `wss://data-stream.binance.vision/ws/<symbol>@kline_<interval>` for live market data. Public market-data-only endpoints do not require an API key. This is market data only; examples do not connect to account or trading endpoints.
