# Immutable renderer snapshot evaluation

- Status: evaluation complete; production snapshot representation not selected
- Related: issues #71 and #74; ADRs 0006, 0008, and 0009
- Benchmark: `benches/immutable_snapshot.rs`

## Goal and boundary

The public `Chart` facade currently serializes access to its private `ChartModel` with a mutex. `ChartScene::from_model` borrows the model and its series data. A renderer must not receive mutable model access or a lock guard, and scene construction/rendering must not hold the facade lock for its full duration.

The required boundary remains an immutable, renderer-neutral snapshot with explicit lifetime and ownership. This evaluation measures candidate costs; it does not add a public snapshot API or select a production storage representation.

## Environment and methodology

- CPU: Intel Core i5-10400 @ 2.90 GHz
- OS/target: Windows, `x86_64-pc-windows-msvc`
- Rust: `rustc 1.100.0 (0ef1bc386 2026-11-09)`
- Criterion: 10 samples, 1 s warm-up, 2 s measurement per case
- Dataset: one Candlestick series and one Histogram series, each with 1k, 10k, or 100k points
- Results are local microbenchmarks, not end-to-end frame-time guarantees

## Current deep-clone baseline

The first group measures `ChartModel::clone`, cloning while holding a `Mutex<ChartModel>`, current scene construction from a borrowed model, and the prototype sequence of cloning under the mutex then building the scene after releasing it.

| Points per series | Deep clone | Clone under mutex | Scene from model | Clone under lock + scene |
|---:|---:|---:|---:|---:|
| 1k | 3.02 us | 2.83 us | 12.44 us | 15.91 us |
| 10k | 34.95 us | 35.86 us | 169.45 us | 205.76 us |
| 100k | 2.29 ms | 2.56 ms | 3.00 ms | 5.90 ms |

Deep-cloning the model does move scene construction outside the critical section, but the copy itself holds the lock for approximately 2.56 ms at 100k points per series. This is too expensive to adopt as the default snapshot path for large histories.

## Whole-model `Arc` copy-on-write prototype

A second group wraps the whole `ChartModel` in `Arc` and measures snapshot cloning plus updates while a snapshot remains alive. `Arc::make_mut` must clone the entire model when a reader retains the previous version.

| Points per series | Arc snapshot clone | Update without retained snapshot | Update while snapshot retained |
|---:|---:|---:|---:|
| 1k | 18.65 ns | 10.13 us | 13.74 us |
| 10k | 18.66 ns | 91.92 us | 155.73 us |
| 100k | 18.64 ns | 1.01 ms | 3.84 ms |

The snapshot clone is cheap, but whole-model COW transfers the copy cost to the writer. At 100k points the retained-snapshot update is approximately 2.8 ms slower than the no-snapshot update. This is not an acceptable default trade-off for real-time chart updates.

## Per-series point-buffer prototype

The third group isolates point storage. It compares `Arc<Vec<CandlestickPoint>>` with a prototype immutable chunked buffer using 1,024 points per chunk. Each case retains a snapshot while appending one new point.

| Points | Arc<Vec> snapshot clone | Arc<Vec> append with snapshot | Chunked snapshot clone | Chunked append with snapshot |
|---:|---:|---:|---:|---:|
| 1k | 10.82 ns | 3.47 us | 10.84 ns | 3.58 us |
| 10k | 10.81 ns | 193.31 us | 10.82 ns | 3.01 us |
| 100k | 10.82 ns | 2.84 ms | 10.83 ns | 3.76 us |

For append-only mutation with a retained snapshot, chunking avoids copying the complete point history. At 100k points the isolated append path is roughly 757x faster than cloning a flat `Vec`. This is a data-structure prototype only, not a measurement of the complete Candela model update path.

## Limitations and required follow-up

The point-buffer prototype does not include:

- shared time-scale index maintenance/rebuilds;
- model metadata, panes, price scales, markers, whitespace, or series ordering;
- historical insert/replace, `set_data`, remove, or multiple concurrent snapshots;
- memory retention, reclamation, allocation counts, or worst-case chunk-boundary behavior;
- scene building, rendering, GPU upload, or host scheduling.

The whole-model deep-clone and COW candidates are not selected. The chunked point buffer is a promising internal prototype for append/update-heavy series, but it is not yet approved for production. A follow-up must evaluate the shared time domain and all mutation semantics together, verify snapshot consistency, test memory reclamation under slow readers, and compare realistic multi-series workloads before changing authoritative storage.

## Architectural constraints

Any production implementation must satisfy ADR 0009:

- snapshots are immutable and renderer-neutral;
- no model references, lock guards, synchronization primitives, or backend handles escape;
- the model remains the single owner of domain invariants;
- snapshot creation and mutation have explicit ownership/lifecycle semantics;
- the renderer cannot mutate authoritative chart state;
- chunk storage, if selected, remains private behind existing series/model contracts;
- tests cover atomic `set_data`, append, latest replacement, historical update, removal, whitespace/time-scale consistency, and snapshots retained across concurrent updates.

**Current decision:** do not implement whole-model clone or whole-model `Arc<ChartModel>` COW as the production snapshot strategy. Continue with a focused prototype of immutable chunked series data plus a shared immutable time-domain snapshot, then benchmark the complete model boundary before choosing.
