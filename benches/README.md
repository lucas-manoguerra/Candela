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
