use candela_chart::{CandleRender, RenderColor, VolumeBarRender, build_geometry};
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use std::hint::black_box;
fn benchmark_candlestick_geometry(c: &mut Criterion) {
    let mut group = c.benchmark_group("candlestick_geometry");
    for count in [1_000usize, 10_000, 100_000] {
        let candles: Vec<_> = (0..count)
            .map(|index| {
                let center_x = index as f32 * 8.0;
                let base_y = 540.0 - (index as f32 * 0.03).sin() * 120.0;
                CandleRender {
                    index,
                    open_y: base_y + 4.0,
                    high_y: base_y - 12.0,
                    low_y: base_y + 16.0,
                    close_y: base_y - 3.0,
                    center_x,
                    body_width: 5.0,
                    wick_width: 1.0,
                    color: if index % 2 == 0 {
                        RenderColor::GREEN
                    } else {
                        RenderColor::RED
                    },
                    volume: 100.0 + (index % 1_000) as f64,
                }
            })
            .collect();
        let volumes: Vec<_> = (0..count)
            .map(|index| VolumeBarRender {
                index,
                center_x: index as f32 * 8.0,
                height: 20.0 + (index % 100) as f32,
                base_y: 1_000.0,
                color: RenderColor::rgba(80, 120, 180, 180),
            })
            .collect();
        group.bench_with_input(
            BenchmarkId::new("candles_and_volume", count),
            &count,
            |b, _| b.iter(|| black_box(build_geometry(black_box(&candles), black_box(&volumes)))),
        );
    }
    group.finish();
}
criterion_group!(benches, benchmark_candlestick_geometry);
criterion_main!(benches);
