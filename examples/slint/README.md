# Candela Slint trading chart

A native desktop example built with Slint 1.16.1. It uses the shared Binance transport crate and Candela's renderer-neutral chart scene, rasterized into a Slint image while Slint owns the native window, toolbar, axis labels, pointer events, and resizable pane layout.

## Run from the repository

```bash
cargo run --manifest-path examples/slint/Cargo.toml
```

## Run without cloning

```bash
cargo install --git https://github.com/lucas-manoguerra/Candela.git --locked candela-slint-example && candela-slint-example
```

## Prerequisites and targets

Rust 1.88 or newer. Slint uses its native desktop backend on Windows, macOS, and Linux. On Debian/Ubuntu, install the desktop development libraries before building:

```bash
sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev libx11-dev libfontconfig1-dev
```

The toolbar offers the same five Binance symbols and ten timeframes as the other examples. The chart fills the center pane; the empty right sidebar starts at 64 px, can be resized horizontally, and cannot shrink below 40 px. Primary drag pans, secondary drag zooms, and the wheel zooms around the pointer. Axis gutters are excluded from chart interactions.

Slint is pinned to 1.16.1 to preserve the workspace Rust 1.88 MSRV. GUI and market-data dependencies remain isolated in this example and the shared support crate; the core Candela package stays toolkit-independent.