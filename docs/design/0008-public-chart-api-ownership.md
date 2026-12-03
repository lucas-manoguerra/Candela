# ADR 0008: Public chart facade and typed series-handle ownership

- Status: proposed
- Related: issues #71 and #74

## Context

Candela currently exposes a renderer-neutral, mutable `ChartModel`. Callers construct series with caller-assigned `SeriesId` values, insert them into the model, and retain access to the model to perform updates. This is a useful engine-level API, but it does not meet the intended Lightweight Charts-style experience:

- A chart should be created from one public entry point with defaults.
- Series should be added through that chart and return typed handles.
- A handle should provide typed data operations without requiring the caller to look up a series by ID.
- Removing a series or dropping its chart must make stale handles fail deterministically.
- Renderers and host frameworks must not receive or depend on internal lock guards or mutable references into chart state.

The public facade must not force Candela to own a host event loop, window, GPU resource, or UI framework. It must also preserve short, bounded data-update paths and permit a future host to schedule rendering independently.

## Decision constraints

1. Keep `ChartModel` as the authoritative engine state and preserve its existing low-level API during the 0.x transition.
2. Add a separate high-level facade; do not turn `ChartModel` into a UI or renderer object.
3. Give each series a stable internal identity allocated by the chart. Public handles are typed and opaque; callers should not need to allocate IDs.
4. Handles must not expose references, guards, or pointers into internal storage. Every operation is a bounded method call returning an owned result or a domain error.
5. A handle is valid only while its owning chart state exists and its series identity remains registered. Removal invalidates all clones of that handle.
6. Chart clones, if supported, share one chart state; they are not deep copies. Deep-copy semantics must be explicit and separately named.
7. Renderer integration consumes immutable scene/snapshot contracts and never receives the facade's synchronization primitive.
8. No backend, toolkit, windowing, text, or GPU dependency is added to the core facade.

## Ownership and synchronization alternatives

### A. Borrowed handles tied to `&mut Chart`

This is simple and avoids synchronization, but a handle borrowing the chart prevents ordinary chart operations while the handle is alive. It does not support the expected ergonomic pattern of retaining multiple series handles and updating them independently.

### B. Single-threaded shared ownership (`Rc<RefCell<_>>`)

This gives ergonomic handles with low overhead, but makes the facade non-`Send` and non-`Sync`, introduces runtime borrow failures, and constrains integration with hosts that receive data from worker threads.

### C. Thread-safe shared ownership (`Arc<RwLock<_>>` or equivalent)

This supports independently retained handles and cross-thread access, but introduces synchronization overhead and potential contention. It must not leak lock guards into public APIs. The concrete lock implementation and whether cross-thread mutation is supported as a public guarantee require a focused prototype and measurements before acceptance.

### D. Command queue / owner-thread mutation

This can keep chart state single-owner and make host scheduling explicit, but requires queue semantics, backpressure, ordering, and result delivery. It is a possible future integration layer, not a prerequisite for the first public facade.

## Proposed contract

The first API slice should define:

- `Chart` as the high-level owner/facade with default construction and explicit options.
- Typed handles such as `CandlestickSeriesHandle` and `HistogramSeriesHandle`.
- Chart-allocated opaque series identity.
- `set_data`, `update`, and read-only query methods on the corresponding typed handle.
- A common error model distinguishing dropped chart, removed series, wrong series kind, invalid data, and synchronization failure where applicable.
- Explicit chart removal and deterministic stale-handle behavior.
- A renderer-neutral immutable snapshot/scene boundary; no public synchronization guards.

The first implementation must remain narrow: support the currently implemented Candlestick and Histogram series, reuse the existing validated point types and model operations, and do not pretend that the other four upstream built-in series are implemented.

## Required prototype and acceptance tests

Before marking the synchronization choice accepted:

- Benchmark direct `ChartModel` mutation against each viable facade implementation.
- Measure single-thread update throughput and concurrent reader/writer contention.
- Verify that handle methods never return borrowed internal references or lock guards.
- Verify stale handles after series removal and chart destruction.
- Verify chart clones share state if `Clone` is implemented.
- Verify duplicate/removal/update behavior and model invariants remain intact.
- Compile an external-crate example using only documented public exports.
- Run workspace tests, Clippy, rustdoc, MSRV, and all supported CI targets.

## Consequences

- The low-level model remains useful for advanced integrations and deterministic tests.
- The facade becomes the recommended entry point for ordinary consumers.
- Handle ownership and synchronization are explicit API design decisions, not incidental implementation details.
- No concrete synchronization primitive is selected by this proposal. A measured prototype is required before accepting that part of the design.

## Initial ownership prototype evidence (2026-12-03)

A Criterion prototype now compares direct borrowed access, Rc<RefCell<ChartModel>>, Arc<Mutex<ChartModel>>, and Arc<RwLock<ChartModel>>. The fixture contains 1,000 candlestick observations and measures replacing the latest observation plus a read, as well as read-only lookup.

On one Windows host (Intel Core i5-10400 @ 2.90 GHz, rustc 1.100.0), observed medians were:

| Strategy | Update + lookup | Read-only lookup |
|---|---:|---:|
| Borrowed direct model | 8.94 us | 2.05 ns |
| Rc<RefCell<ChartModel>> | 9.92 us | 2.66 ns |
| Arc<Mutex<ChartModel>> | 9.99 us | 14.82 ns |
| Arc<RwLock<ChartModel>> | 9.62 us | 14.86 ns |

A separate two-reader/one-writer batch (10,000 operations per worker, including thread setup/join) measured 114.49 ms for Mutex and 106.28 ms for RwLock. This is preliminary evidence only: one machine, one contention profile, and thread lifecycle included.

The prototype suggests that the uncontended write overhead is modest relative to the current model update path, while lock acquisition is visible on read-only paths. RwLock showed a small advantage in this particular reader/writer batch but no uncontended read advantage over Mutex. No synchronization primitive is accepted by this ADR yet. Repeatable contention profiles, poisoning/error semantics, chart-handle lifecycle, clone/drop behavior, and full facade overhead remain required before a decision.
