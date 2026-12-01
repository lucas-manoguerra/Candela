# Compatibility and parity

## Reference

The behavioral reference for the initial implementation is TradingView Lightweight Charts v5.3.0, tag v5.3.0.

## Compatibility policy

Candela is an independent Rust implementation, not a wrapper around the TypeScript library. Similar concepts do not imply identical APIs or complete behavioral compatibility.

A feature is considered at parity only when relevant upstream behavior and edge cases have been identified, Candela implementation is complete for the declared scope, tests cover normal and boundary cases, and intentional differences are documented.

## Tracking

Parity work is tracked through GitHub issues labeled parity and the project roadmap. Do not describe the project as fully compatible until the supported scope has been verified.

## Known boundaries

The initial extraction is not a complete charting product. Rendering adapters, multiple independent price axes, overlay scales, logarithmic scale lifecycle, crosshair behavior, and other upstream features must be tracked as implementation work.

See the [implementation status](implementation-status.md) for the current feature inventory and outstanding work.
