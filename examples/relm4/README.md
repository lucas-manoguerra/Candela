# Candela Relm4 trading chart

A native Linux desktop example built with Relm4 0.10 and GTK4. It shares the common Candela example contract and Binance transport crate.

## Run from the repository

```bash
cargo run --manifest-path examples/relm4/Cargo.toml
```

## Run without cloning

```bash
cargo install --git https://github.com/lucas-manoguerra/Candela.git --locked candela-relm4-example && candela-relm4-example
```

## Prerequisites

Rust 1.88 or newer and GTK4 development/runtime libraries. On Debian/Ubuntu:

```bash
sudo apt install build-essential pkg-config libgtk-4-dev
```

Relm4 0.10 is pinned because it supports Rust 1.85+, preserving Candela's Rust 1.88 MSRV. Relm4 0.11 currently requires a newer compiler.

The chart occupies the available center area. Its empty right sidebar is resizable with a 40 px minimum. Symbol and timeframe changes replace the feed; old feed tasks are cancelled and any late queued events are ignored by generation. Primary drag pans, secondary drag zooms, and the wheel zooms around the pointer. Chart rendering and interactions use Candela's renderer-neutral scene and interaction APIs.
