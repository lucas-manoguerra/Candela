# Architecture

Candela is organized around a framework-independent charting core.

## Architectural boundaries

- Data and model: series, time points, logical ranges, price scales, and chart state.
- Transforms and layout: coordinate conversion, viewport state, autoscaling, and axis layout.
- Interaction: input events, hit testing, gestures, and navigation contracts.
- Scene composition: renderer-neutral drawing primitives and ordered render layers.
- Localization: locale-aware time, date, number, and price formatting.
- Adapters: optional integrations translating platform events and rendering scenes.

The core must not depend on a specific GUI framework or GPU API. Integrations belong in separate crates or optional feature-gated modules.

## Design constraints

1. Avoid application-specific domain types.
2. Keep public extension points explicit and documented.
3. Make coordinate spaces and units unambiguous.
4. Make state ownership and mutation rules clear.
5. Test invariants at module boundaries.

## Restructuring

The proposed subsystem boundaries, migration phases, and benchmark matrix are documented in the [chart engine restructuring roadmap](restructure-roadmap.md).

See [compatibility](compatibility.md), [design decisions](../design/README.md), and the [v5.3.0 parity inventory](../parity/README.md).

- [Current renderer and host-integration audit](current-renderer-audit.md)
