# Parity inventory

This directory tracks Candela against one immutable upstream baseline: TradingView Lightweight Charts v5.3.0. It is a behavior and API inventory, not a claim that Candela is API-compatible or feature-complete.

## Reference

- Upstream tag: https://github.com/tradingview/lightweight-charts/tree/v5.3.0
- Resolved commit: https://github.com/tradingview/lightweight-charts/commit/3ace79a29e65292119683d241d1b09b910b2d341
- Release notes: https://github.com/tradingview/lightweight-charts/releases/tag/v5.3.0
- Package entry point: https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/index.ts

Do not silently import behavior from later releases, the next branch, or separately published plugins. If a later capability is useful, record it as post-baseline rather than attributing it to v5.3.0.

## Documents

- [Baseline and scope](lightweight-charts-v5.3.0/overview.md)
- [Public API and type surface](lightweight-charts-v5.3.0/api-surface.md)
- [Series and data semantics](lightweight-charts-v5.3.0/series-and-data.md)
- [Official examples catalog](lightweight-charts-v5.3.0/examples.md)
- [Official plugin ecosystem](lightweight-charts-v5.3.0/plugins.md)
- [Candela coverage matrix and known gaps](lightweight-charts-v5.3.0/coverage.md)

## Status vocabulary

| Status | Meaning |
|---|---|
| implemented | Observable behavior is present in Candela and covered by relevant tests; it does not imply byte-for-byte or API-shape identity. |
| partial | A useful foundation exists, but one or more upstream behaviors, edge cases, or public contracts remain missing. |
| planned | No corresponding implementation is currently available in the core. |
| extension | Upstream exposes the capability through an extension/plugin contract rather than a built-in series or chart widget. |
| application | The behavior is composed by application code using chart APIs/events; it is not a built-in chart-engine feature. |
| not-applicable | The upstream concept is browser/DOM-specific and must be translated to a native Rust contract rather than copied literally. |

## Completion rule

A matching type or method name is not evidence of parity. Mark a row complete only after the upstream contract, defaults, invalid-input behavior, boundary cases, rendering/interaction semantics, and relevant tests have been reviewed. Keep intentional Rust differences explicit.

The implementation status in ../architecture/implementation-status.md remains the concise engineering summary; this inventory is the detailed comparison source.