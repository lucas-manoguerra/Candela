# ADR 0009: Strict responsibility boundaries and encapsulation

- Status: accepted
- Related: issues #71 and #74; ADRs 0004, 0005, 0006, 0007, and 0008

## Context

Candela is intended to become a reusable, renderer-neutral Rust charting library with a stable public API and integrations for multiple native UI frameworks and rendering backends. Its growth in API parity, input handling, rendering, text, platform support, and extensions creates a risk of responsibility leakage: components may start coordinating unrelated concerns, reaching into one another's internal state, or exposing implementation details as public contracts.

That coupling would make the library harder to test, evolve, optimize, and integrate. It would also make replacing a renderer, text engine, windowing adapter, or synchronization strategy unnecessarily disruptive.

This ADR establishes strict separation of responsibilities and correct encapsulation as mandatory architectural constraints for all new work and refactoring.

## Decision

Candela MUST preserve explicit subsystem boundaries and encapsulate implementation details. Every module, type, and component MUST have a clear, cohesive responsibility, an explicit contract, and a deliberately limited view of other components.

The following rules are normative:

1. **Single, cohesive responsibility.** A component owns one well-defined domain of behavior. It must not become a general-purpose coordinator for unrelated subsystems. Avoid god objects, duplicated policy, and mixed domain/platform/rendering responsibilities.
2. **Encapsulation by default.** Internal state, collections, caches, synchronization primitives, resource handles, and implementation types remain private unless exposing them is an intentional, reviewed part of a stable public contract.
3. **Contract-based collaboration.** Components communicate through the smallest useful typed interfaces and value contracts. They do not reach into another component's fields, storage, locks, caches, or private lifecycle.
4. **Explicit ownership and lifecycle.** The owner of each resource and state transition must be identifiable. Creation, mutation, invalidation, shutdown, and destruction behavior must be defined at the boundary that owns them.
5. **Dependency direction is deliberate.** Domain/model code must not depend on UI frameworks, operating-system event types, windows, GPU APIs, concrete renderers, or text engines. Platform and renderer adapters depend inward on Candela-owned contracts, not the reverse.
6. **No implementation leakage through convenience APIs.** Public APIs must not expose internal IDs that consumers must manage, references into mutable internal storage, lock guards, backend-native handles, or synchronization choices unless explicitly required by a separately scoped integration API.
7. **One source of truth for each invariant.** Validation and domain rules belong to the subsystem that owns the relevant data. Adapters may translate inputs and errors, but must not reimplement or bypass domain invariants.
8. **Changes cross boundaries through explicit messages.** Input events, data updates, configuration changes, invalidation, snapshots, render requests, and renderer output must cross subsystem boundaries through documented contracts with clear semantics.
9. **Replaceability is a design test.** A renderer, platform adapter, text provider, or host framework should be replaceable without rewriting chart-domain logic or forcing unrelated public API changes.
10. **Test boundaries independently.** Each subsystem must have tests for its own behavior and contract tests for interactions with neighboring subsystems. Tests must not require reaching through private internals merely to arrange ordinary behavior.

## Responsibility boundaries

The following ownership map is normative at the responsibility level. Concrete module names may evolve, but ownership must remain clear.

| Area | Owns | Must not own |
|---|---|---|
| Public API facade | Consumer-facing construction, typed handles, options, errors, lifecycle semantics | Engine storage details, renderer resources, host event loops |
| Chart domain/model | Chart state, series identity and registration, panes, domain invariants | OS events, GPU resources, widget state |
| Series/data | Typed observations, ordering, validation, update/history semantics | Rendering, input routing, host scheduling |
| Scales/autoscale | Domain-to-coordinate transforms, ranges, ticks and autoscale policy | Font rasterization, window dimensions outside explicit layout inputs |
| Layout/axes | Pane and axis geometry, gutters, tick/label placement contracts | Font engine internals, GPU submission |
| Interaction | Gesture interpretation, chart navigation, crosshair/selection semantics | Native framework event types, OS pointer capture |
| Platform adapters | Window lifecycle and translation between native events and Candela-owned normalized input | Chart data policy, series state, renderer policy |
| Host integration | Supplying input, negotiating render targets/capabilities, scheduling redraws | Hidden event loops, chart-domain mutation policy |
| Scene/extensions | Renderer-neutral scene/layers, primitive contracts, invalidation/revision semantics | GPU handles, host window ownership |
| Renderer contract | Render requests, capabilities, output and resource-lifetime contracts | Chart-domain state, host event-loop ownership |
| Concrete renderers | Backend-specific geometry, caches, buffers, shaders, composition and output | Public chart API, authoritative domain state |
| Text subsystem | Text requests, shaping/layout metrics, positioned glyphs or raster output behind Candela-owned contracts | Chart data, platform event loops, renderer policy |
| Framework adapters/examples | Mapping framework lifecycle/layout/input to Candela contracts | Changes to core semantics or framework dependencies in core |

## Dependency and encapsulation rules

- Dependencies should point from outer integration layers toward stable Candela-owned contracts. Core domain modules must not import concrete adapters.
- Cross-subsystem APIs should prefer immutable snapshots, owned values, narrow commands, and typed events over shared mutable access.
- Internal registries and identity maps are owned by the model/facade boundary. Consumers receive opaque typed handles, not registry access.
- Synchronization is an implementation detail of the owning state boundary. No mutex/RwLock/Rc/RefCell guard may escape through public APIs or renderer contracts.
- Renderer inputs must be immutable or otherwise explicitly synchronized snapshots. Renderers must not mutate authoritative chart state.
- Backend-specific capabilities may be exposed by optional adapter APIs, but must not contaminate the renderer-neutral core contract.
- Framework adapters translate native concepts at the edge. Native event, window, widget, and GPU types must not leak into core domain contracts.
- Shared concepts must have one canonical definition. Avoid parallel representations that can drift unless a documented conversion boundary is intentional.
- Avoid circular module dependencies. If two components require each other's implementation details, redesign the contract or extract a narrowly scoped shared domain abstraction.

## Review checklist

Every architectural PR and substantial feature MUST answer:

- What single responsibility does each new or modified component own?
- Which state and invariants does it own, and who is allowed to mutate them?
- What is the smallest public or internal contract needed by its collaborators?
- Are any private types, storage details, locks, backend handles, or framework types leaking across the boundary?
- Does the dependency direction remain inward toward stable Candela-owned contracts?
- Can the adjacent implementation be replaced without changing this component's domain logic?
- Are validation rules implemented once, at the owner of the invariant?
- Are lifecycle, failure, invalidation, and concurrency semantics explicit?
- Are component behavior and boundary contracts tested independently?

A PR that introduces avoidable responsibility leakage, bypasses encapsulation, or creates an unnecessary dependency from core to an integration technology MUST be redesigned before merge.

## Consequences

- Initial implementation may require more explicit contracts and small adapter types, but subsystem changes become easier to reason about and test.
- Public API stability improves because internal refactors do not automatically become breaking changes.
- Renderer, text, platform, and framework experiments can proceed independently behind Candela-owned boundaries.
- Performance optimizations remain possible inside the component that owns the relevant data or resource, without exposing implementation mechanisms to consumers.
- Cross-cutting behavior must be coordinated through explicit contracts rather than shared access to internal state.

## Relationship to existing decisions

This ADR reinforces, rather than replaces, the subsystem map in ADR 0004, platform boundary in ADR 0005, renderer/host boundary in ADR 0006, text boundary in ADR 0007, and facade/ownership constraints in ADR 0008. If a future proposal appears to conflict with these rules, it must explicitly identify the conflict and propose a reviewed amendment to the relevant ADR before implementation.
