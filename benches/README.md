# Benchmarks

Candela uses Criterion for reproducible microbenchmarks.

Run all benchmark targets with:

~~~bash
cargo bench
~~~

Benchmark policy:

1. Correctness and behavioral parity come before performance work.
2. Benchmarks must represent realistic chart workloads.
3. Measure one concern at a time and record the toolchain and hardware context.
4. Avoid unstable CI timing thresholds until variance is understood.
5. A performance change must preserve correctness tests and document its trade-offs.

Benchmarks are diagnostic tools, not evidence of full upstream parity.

## Scene and geometry baselines

- cargo bench --bench scene measures ChartScene::from_model separately from model construction.
- cargo bench --bench geometry measures CPU vertex generation for candlesticks and volume bars.
- Fixtures are prepared outside the timed loop; each group reports 1k, 10k, and 100k observations.

## Multi-series and multi-pane scene baseline

- `cargo bench --bench scene_topology` measures `ChartScene::from_model` with 1, 4, and 8 candlestick series across 1, 2, and 4 panes, plus one fixed histogram series used as the volume series.
- Runs at 1k and 10k observations per series; model construction remains outside the timed loop.

## Runtime formatting, interaction, and invalidation

- cargo bench --bench runtime measures chart-wide batch and per-value price formatter callbacks at 8, 32, and 128 labels, plus the no-callback fallback.
- Time formatting compares a host callback with the ICU4X localization fallback.
- Pointer-move event dispatch is measured independently from rendering.
- Invalidation mask merge measures chains of 2, 4, and 5 levels.
- Series marker text layout measures marker ordering, anchor resolution, and renderer-supplied measurement callbacks at 100, 1k, and 10k markers.
- The marker callback uses deterministic synthetic dimensions; these numbers do not measure font shaping or rasterization.
- These are focused microbenchmarks; they do not include GPU work.

## Public chart ownership prototype

- cargo bench --bench ownership compares the existing borrowed ChartModel path with Rc<RefCell<ChartModel>>, Arc<Mutex<ChartModel>>, and Arc<RwLock<ChartModel>>.
- The update benchmark includes a latest-bar update and a model read; the read benchmark isolates series lookup under each ownership strategy.
- The contention group runs two reader threads and one writer thread, each performing 10,000 operations behind a start barrier. Thread creation and joining are included in each batch. These benchmarks do not measure chart-handle lifecycle or full facade overhead, and must not alone determine the public synchronization contract.

### Initial single-thread ownership measurements

The initial local run used Criterion with 30 samples, a 1 s warm-up, and a 2 s measurement window. The fixture contains 1,000 candlestick observations and repeatedly replaces the latest observation so the timed loop does not grow the dataset.

| Strategy | Latest-bar update + lookup | Read-only series lookup |
|---|---:|---:|
| Borrowed direct model | 8.94 us | 2.05 ns |
| Rc<RefCell<ChartModel>> | 9.92 us | 2.66 ns |
| Arc<Mutex<ChartModel>> | 9.99 us | 14.82 ns |
| Arc<RwLock<ChartModel>> | 9.62 us | 14.86 ns |

Environment: Windows, Intel Core i5-10400 @ 2.90 GHz, rustc 1.100.0. In this workload, Rc/RefCell adds about 11% to update time, while Arc lock variants add about 8–12%; both Arc locks make uncontended reads about 7x slower than a direct borrow. The two-reader/one-writer batch measured 114.49 ms for Mutex and 106.28 ms for RwLock (about 7% lower for RwLock), including thread setup. Treat that contention result as preliminary: scheduling and thread lifecycle are included, and only one hardware configuration was tested. The production API decision remains open pending repeatable contention profiles, lock-poisoning semantics, and lifecycle/facade tests.
