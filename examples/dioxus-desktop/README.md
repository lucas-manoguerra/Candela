# Candela Dioxus Desktop trading chart

A native desktop example built with Dioxus 0.7 Desktop. Application state, market data, and chart interactions run in Rust; Dioxus renders the interface through the operating system's native WebView. The chart is emitted as SVG from Candela's renderer-neutral scene. No Dioxus or web dependencies enter the core crate.

## Run from the repository

    cargo run --manifest-path examples/dioxus-desktop/Cargo.toml

## Run without cloning

    cargo install --git https://github.com/lucas-manoguerra/Candela.git --locked candela-dioxus-desktop-example && candela-dioxus-desktop-example

## Prerequisites

Rust 1.88 or newer and a system WebView:
- Windows: Microsoft Edge WebView2 Runtime
- macOS: WebKit is provided by the operating system
- Linux (Debian/Ubuntu): sudo apt install build-essential curl wget file libxdo-dev libssl-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev pkg-config

The toolbar provides the same five Binance symbols and ten timeframes as the other examples. The chart fills the center area; the empty right sidebar starts at 64 px and can be resized horizontally down to 40 px. Primary drag pans, secondary drag zooms, and the wheel zooms around the pointer. Axis gutters are excluded from plot gestures.

Dioxus and Dioxus Desktop are pinned to 0.7.10. The desktop runtime is WebView-based; this example does not use a Tauri 2 frontend variant. The shared support crate handles Binance REST history, WebSocket updates, reconnects, and history backfill.
