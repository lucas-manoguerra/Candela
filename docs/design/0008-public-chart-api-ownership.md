# ADR 0008: Public chart facade and typed series-handle ownership

- Status: accepted
- Related: issues #71 and #74; ADR 0009

## Context

Candela exposes a renderer-neutral mutable ChartModel. Callers currently construct series with caller-assigned SeriesId values, insert them into the model, and retain access to the model to perform updates. This is useful as a low-level engine API, but it does not provide the intended Lightweight Charts-style developer experience.

The high-level API must create a functional chart with defaults, add series through the chart, return typed handles, and keep engine storage and synchronization details private. It must not make Candela own a host event loop, window, GPU resource, or UI framework.

## Decision

1. Keep ChartModel as the authoritative engine state and preserve its low-level API during the 0.x transition.
2. Add a separate Chart facade. Do not turn ChartModel into a UI or renderer object.
3. Allocate series identities inside the owning chart. Public handles are typed and opaque; consumers do not allocate or inspect SeriesId.
4. Use Arc<Mutex<ChartState>> for the initial facade implementation. Synchronization is private; all operations are bounded and serialized.
5. Series handles store Weak references. A handle does not keep its chart alive.
6. Cloning Chart shares the same state. Cloning a series handle refers to the same registered series.
7. Removing a series invalidates all clones of its handle. Explicit chart removal releases its model state and invalidates all series handles. Dropping the final Chart owner also invalidates handles.
8. Chart and the initial typed handles implement Send + Sync. This is a public concurrency guarantee for the 0.x facade; it does not imply parallel mutation of one chart.
9. Mutex poisoning is translated into a typed ChartError. No lock guard, internal reference, pointer, or synchronization primitive escapes through public methods.
10. Model invariants and data validation remain owned by ChartModel and the existing typed series implementations.
11. Renderer integration will consume immutable scene/snapshot contracts in a separate increment. It will never receive the facade synchronization primitive.
12. No backend, toolkit, windowing, text, or GPU dependency is added to the core facade.

## Ownership and synchronization alternatives

### Borrowed handles tied to mutable Chart

Rejected for the ergonomic facade. A handle borrowing Chart mutably prevents ordinary chart operations while the handle is alive and does not support retaining multiple independently usable handles.

### Rc<RefCell<ChartState>>

Rejected for the initial public contract. It is single-threaded, makes the facade non-Send and non-Sync, and introduces runtime borrow failures for hosts that receive market data from worker threads.

### Arc<RwLock<ChartState>>

Measured as an alternative. It supports concurrent readers, but the measured read and reader/writer contention advantages were negligible and not statistically significant in the repeated facade-shaped workload. It adds read/write semantics without a demonstrated benefit for the initial update-oriented API.

### Command queue / owner-thread mutation

Deferred. It may be useful for explicit host scheduling, but requires queue ordering, backpressure, and result-delivery contracts. It is not a prerequisite for the first public facade.

## Initial public contract

The first implementation provides:

- Chart::new with default model state.
- Chart::add_candlestick_series and Chart::add_histogram_series.
- Chart::series_count and idempotent Chart::remove.
- Opaque typed CandlestickSeriesHandle and HistogramSeriesHandle.
- set_data, update, data, len, is_empty, and handle-level remove.
- A common ChartError for dropped/removed chart, removed series, wrong series kind, exhausted identities, model validation failures, and synchronization poisoning.
- A prelude exposing the initial facade and validated point/time types.

The initial scope is intentionally limited to Candlestick and Histogram, the two series kinds currently implemented by the model. This API does not claim that Bar, Line, Area, or Baseline series exist.

Chart-wide options, series styling options, broader data/time convenience types, events, immutable renderer snapshots, and additional series types remain subsequent increments. They must preserve the accepted ownership and encapsulation contract.

## Required tests and review gates

- Compile an external consumer test using only documented public exports and the prelude.
- Verify Chart and typed handles implement Send + Sync.
- Verify chart clones share state and handle clones share one series.
- Verify set_data duplicate rejection is atomic and update replaces/appends/rejects historical timestamps according to model rules.
- Verify stale handles after series removal, explicit chart removal, and final chart-owner destruction.
- Verify synchronization poisoning becomes a typed error.
- Verify no handle operation returns borrowed internal data or a lock guard.
- Run workspace tests, Clippy, rustdoc, MSRV, package verification, and all supported CI targets.

## Initial implementation and benchmark evidence (2026-12-03)

The initial facade is implemented in src/chart.rs. It delegates mutations and validation to ChartModel, owns the ID allocation boundary, stores only weak references in series handles, and exposes owned data copies.

The benchmark uses the actual public facade and compares equivalent Weak-handle Mutex/RwLock prototypes on the development Windows host (Intel Core i5-10400 @ 2.90 GHz, rustc 1.100.0). Criterion used sample size 10, 1 s warm-up, and 2 s measurement:

| Workload | Public facade / Mutex prototype | RwLock prototype |
|---|---:|---:|
| Public facade update + length query | 9.28 us | — |
| Public facade length query | 23.56 ns | — |
| Weak-handle update + length query | 9.64 us | 9.94 us |
| Weak-handle read | 24.43 ns | 24.41 ns |
| Two readers + one writer (10,000 operations per worker, thread setup included) | 114.20 ms | 114.14 ms |

Criterion detected no statistically significant contention difference in this repeated run (Mutex p=0.90; RwLock p=0.18). The read difference is negligible, and the update path modestly favors Mutex. This is not a universal performance claim. Mutex is selected for the initial facade because its exclusive-access semantics are simpler and no repeatable RwLock advantage was measured for this workload. Revisit only with representative multi-host profiles and end-to-end snapshot/render measurements.

The integration suite verifies data ordering, duplicate rejection without mutation, latest-point replacement/appending, historical-update rejection, clone semantics, deterministic stale-handle errors, prelude usability, and Send + Sync. A unit test verifies poison-to-domain-error translation.

## Consequences

- ChartModel remains available for advanced integrations and deterministic engine-level tests.
- Chart becomes the recommended entry point for ordinary consumers.
- Internal IDs, registries, lock guards, and synchronization choices remain encapsulated.
- The initial facade serializes operations per chart; concurrent access is safe, but not parallelized.
- The synchronization primitive can be replaced internally if repeatable workload evidence justifies it without changing public contracts.
- The first slice is intentionally narrow; parity must not be inferred from the existence of the facade alone.
