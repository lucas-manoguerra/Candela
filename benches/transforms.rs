use std::hint::black_box;

use candela_chart::horizontal_viewport::HorizontalViewport;
use candela_chart::vertical_viewport::VerticalViewport;
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};

fn bench_viewport_transforms(c: &mut Criterion) {
    let mut group = c.benchmark_group("native_chart_transform");
    for iterations in [1_000usize, 10_000, 100_000, 500_000] {
        let mut horizontal = HorizontalViewport::new();
        assert!(horizontal.set_bar_spacing(40.0));
        assert!(horizontal.set_right_offset(50.0));

        let mut vertical = VerticalViewport::new();
        assert!(vertical.set_reference(1_000.0, 50_000.0));
        assert!(vertical.set_zoom(2.0));
        assert!(vertical.set_offset(30.0));

        let prices: Vec<(f64, f64, f64, f64)> = (0..iterations)
            .scan(50_000.0, |price, index| {
                let change = (index as f64 * 0.1).sin() * 50.0;
                let open = *price;
                let close = open + change;
                let high = open.max(close) + 20.0;
                let low = open.min(close) - 20.0;
                *price = close;
                Some((open, high, low, close))
            })
            .collect();

        group.bench_with_input(
            BenchmarkId::from_parameter(iterations),
            &iterations,
            |b, _| {
                b.iter(|| {
                    for (index, (open, high, low, close)) in prices.iter().enumerate() {
                        let x = horizontal
                            .logical_to_coordinate(index as f64, Some(iterations - 1), 1_920.0)
                            .unwrap_or_default();
                        let y_high = vertical
                            .value_to_coordinate(*high, 0.0, 1_080.0)
                            .unwrap_or_default();
                        let y_low = vertical
                            .value_to_coordinate(*low, 0.0, 1_080.0)
                            .unwrap_or_default();
                        let y_open = vertical
                            .value_to_coordinate(*open, 0.0, 1_080.0)
                            .unwrap_or_default();
                        let y_close = vertical
                            .value_to_coordinate(*close, 0.0, 1_080.0)
                            .unwrap_or_default();
                        black_box((x, y_high, y_low, y_open, y_close));
                    }
                });
            },
        );
    }
    group.finish();
}

criterion_group!(benches, bench_viewport_transforms);
criterion_main!(benches);
