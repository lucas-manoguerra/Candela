# ADR 0004: Modular chart engine and subsystem boundaries

- Status: proposed

## Context

Candela has a renderer-neutral core and an expanding set of chart capabilities. The current crate root still exposes a broad set of implementation modules, while the public API goal in issue #71 requires a small, ergonomic facade. Issue #74 also requires systematic parity tracking, conformance tests, and representative performance measurements.

A facade alone is insufficient: the implementation must have explicit ownership, dependency direction, invalidation, and extension contracts so that new series, scales, panes, renderers, and host integrations do not create cross-module coupling.

## Decision

Restructure incrementally around bounded subsystems. Keep the existing crate as the first migration boundary; do not split crates solely to create folders. Extract a subsystem into a crate only when it has a stable contract, independent value, or a meaningful dependency/build boundary.

Target layers:

1. **Public facade** — builders, chart handle, typed series handles, options, errors, and prelude. No implementation registries or renderer internals.
2. **Domain/model** — time, observations, series definitions, panes, chart state, validation, and lifecycle.
3. **State/services** — time and price scales, autoscale, localization, formatting, data updates, and option application.
4. **Interaction** — normalized input events, gesture state machines, hit testing, navigation, crosshair, and invalidation requests.
5. **Layout/scene** — coordinate spaces, layout, axes, render-neutral scene graph, primitives, and render ordering.
6. **Platform and renderer adapters** — window lifecycle, input translation, text measurement, GPU resources, rasterization, and presentation.

Dependency direction must point inward: platform and renderer adapters may depend on public core contracts; core modules must not depend on host toolkits, window providers, or GPU APIs.

## Module contracts

- Every subsystem owns its state and exposes narrow commands/queries.
- Cross-subsystem changes use explicit events, revisions, or invalidation flags; avoid hidden callbacks and global mutable state.
- Data ingestion validates once at the boundary and uses typed, allocation-conscious internal representations.
- Public handles use stable IDs and controlled mutation; avoid long-lived mutable borrows across chart operations.
- Coordinate spaces and units must be explicit in type names or documentation.
- Extension points are versioned contracts, not access to private registries.
- The scene is an immutable or revisioned snapshot for a render pass; adapters own GPU caches and resource disposal.
- Text measurement is an explicit renderer capability, with deterministic fallback metrics for headless tests.

## Migration strategy

1. Inventory current modules, ownership, public exports, and dependency edges.
2. Define internal subsystem interfaces and a public API facade without changing behavior.
3. Add contract and characterization tests before moving implementation.
4. Move one vertical slice at a time (data/update, scales/autoscale, interaction, layout/scene).
5. Keep compatibility re-exports temporarily where justified; do not expose new internals.
6. Add optional adapters only after core contracts are stable.
7. Remove transitional APIs only with migration notes and tests.

## Alternatives considered

- **Keep the current flat module structure:** lowest immediate cost, but does not address ownership, public API leakage, or extension complexity.
- **Split every module into a separate crate immediately:** creates premature dependency/version overhead and slows coordinated refactors.
- **Rewrite the entire engine at once:** high regression risk and makes performance comparisons difficult.

## Consequences

- The refactor is behavior-preserving until a separately reviewed behavior change is approved.
- Each migration PR must include tests and benchmark comparisons for affected hot paths.
- The public facade can evolve independently from internal module layout.
- Crate extraction remains evidence-driven rather than folder-driven.
