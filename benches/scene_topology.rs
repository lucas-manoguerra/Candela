use candela_chart::ChartModel;
use candela_chart::histogram::{HistogramPoint, HistogramSeries};
use candela_chart::pane::PaneId;
use candela_chart::scene::{ChartScene, ChartSceneConfig};
use candela_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use candela_chart::time_point::TimePoint;
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use std::hint::black_box;

const HISTOGRAM_ID: SeriesId = SeriesId::new(10_000);

fn build_model(point_count: usize, series_count: usize, pane_count: usize) -> ChartModel {
    assert!(series_count >= 1);
    assert!(pane_count >= 1 && pane_count <= series_count);

    let mut model = ChartModel::new();
    for pane_index in 1..pane_count {
        model.add_pane(PaneId::new(pane_index as u64), 1.0).unwrap();
    }

    for series_index in 0..series_count {
        let series_id = SeriesId::new(series_index as u64 + 1);
        let mut candles = CandlestickSeries::new(series_id);
        candles
            .replace_all((0..point_count).map(|index| {
                let timestamp = index as i64 * 60_000;
                let time = TimePoint::new(timestamp, timestamp + 60_000, 60_000).unwrap();
                let base = 50_000.0
                    + (index as f64 * 0.01 + series_index as f64).sin() * 500.0
                    + series_index as f64 * 250.0;
                CandlestickPoint::new(time, base, base + 8.0, base - 8.0, base + 2.0).unwrap()
            }))
            .unwrap();
        model.add_series(candles).unwrap();
        if series_index > 0 {
            let pane_index = series_index % pane_count;
            if pane_index > 0 {
                model
                    .assign_series_to_pane(series_id, PaneId::new(pane_index as u64))
                    .unwrap();
            }
        }
    }

    let mut histogram = HistogramSeries::new(HISTOGRAM_ID);
    histogram
        .replace_all((0..point_count).map(|index| {
            let timestamp = index as i64 * 60_000;
            let time = TimePoint::new(timestamp, timestamp + 60_000, 60_000).unwrap();
            HistogramPoint::new(time, 100.0 + (index % 1_000) as f64).unwrap()
        }))
        .unwrap();
    model.add_histogram_series(histogram).unwrap();
    model
}

fn benchmark_multi_series_scene(c: &mut Criterion) {
    let mut group = c.benchmark_group("multi_series_multi_pane_scene");
    for point_count in [1_000usize, 10_000] {
        for (series_count, pane_count) in [(1usize, 1usize), (4, 2), (8, 4)] {
            let model = build_model(point_count, series_count, pane_count);
            let scenario = format!("{series_count}_candles_plus_histogram_{pane_count}_panes");
            group.bench_with_input(
                BenchmarkId::new(scenario, point_count),
                &model,
                |b, model| {
                    b.iter(|| {
                        let scene = ChartScene::from_model(
                            black_box(model),
                            SeriesId::new(1),
                            HISTOGRAM_ID,
                            ChartSceneConfig::default(),
                        )
                        .unwrap();
                        black_box(scene);
                    })
                },
            );
        }
    }
    group.finish();
}

criterion_group!(benches, benchmark_multi_series_scene);
criterion_main!(benches);
