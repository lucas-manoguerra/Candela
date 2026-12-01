# iced trading chart

A desktop Candela trading chart built with [iced](https://iced.rs) 0.14 and its native Canvas widget.

## Run from a local checkout

```powershell
cargo run --manifest-path examples/iced/Cargo.toml
```

## Run without cloning the repository

macOS / Linux:

```bash
cargo install --git https://github.com/lucas-manoguerra/Candela.git --locked candela-iced-example && candela-iced-example
```

PowerShell:

```powershell
cargo install --git https://github.com/lucas-manoguerra/Candela.git --locked candela-iced-example; if ($LASTEXITCODE -eq 0) { candela-iced-example }
```

The remote command becomes available after this project is merged into the default branch. Cargo fetches the repository directly; a manual clone is not required.

## What it demonstrates

- An idiomatic Iced application with state/update/view and a keyed market-data subscription.
- Symbol and timeframe selectors in a top toolbar.
- Candlestick and volume geometry from `candela-chart`, drawn through Iced Canvas.
- A resizable empty right-hand panel, initially 64 px wide with a 40 px minimum.
- 500 historical candles from Binance REST followed by live kline updates over WebSocket.
- Subscription cancellation and reconnect handling when the selected market changes. Recent history is merged after reconnects to fill gaps and de-duplicate timestamps.

No Binance API key is required. The example only reads public market data; it does not access accounts or place orders.

## Requirements

- Rust 1.88 or newer.
- A supported desktop graphics environment. Iced enables its WGPU renderer and X11/Wayland backends by default.
