# Shared example support

This crate is used only by the applications under `examples/`. It provides Binance public market-data types, REST history loading and gap-filling merge, WebSocket kline updates, reconnection with historical backfill and capped exponential backoff, and conversion into Candela's validated OHLC and histogram points.

It is deliberately separate from `candela-chart`: the core crate does not depend on HTTP clients, WebSockets, async runtimes, or GUI frameworks.
