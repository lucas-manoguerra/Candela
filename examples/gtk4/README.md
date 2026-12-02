# GTK4 trading chart example

A native GTK4 desktop application using Candela's renderer-neutral chart scene and the shared Binance market-data support crate.

## Requirements

- Rust 1.88 or newer.
- Linux with GTK 4 development libraries and `pkg-config`.
- Debian/Ubuntu: `sudo apt install build-essential pkg-config libgtk-4-dev`.

The first GTK4 reference implementation is validated on Linux. The package keeps GTK dependencies target-specific so the rest of the workspace remains buildable on Windows and macOS without installing GTK; those targets currently provide an explanatory stub instead of the GUI.

## Run from the repository checkout

```bash
cargo run --manifest-path examples/gtk4/Cargo.toml
```

## Run without cloning

```bash
cargo install --git https://github.com/lucas-manoguerra/Candela.git --locked candela-gtk4-example && candela-gtk4-example
```

The remote install command becomes available after this example is merged into the default branch.

## UI and behavior

- Symbol and timeframe selectors in the top toolbar.
- Candlestick chart and volume bars fill the center area.
- Empty right sidebar with a draggable splitter, approximately 64 px initially and 40 px minimum.
- 500 historical klines from Binance REST and live public WebSocket updates; no API key is required.
- Primary drag pans, secondary drag zooms, and wheel zooms around the pointer inside the plot.
- Symbol/timeframe changes replace the feed and reset the viewport.
