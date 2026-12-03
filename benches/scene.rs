use candela_chart::ChartModel;
use candela_chart::histogram::{HistogramPoint, HistogramSeries};
use candela_chart::scene::{ChartScene, ChartSceneConfig};
use candela_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use candela_chart::time_point::TimePoint;
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use std::hint::black_box;
const CANDLE_ID: SeriesId = SeriesId::new(1);
const HISTOGRAM_ID: SeriesId = SeriesId::new(2);
fn build_model(point_count: usize) -> ChartModel {
    let mut candles = CandlestickSeries::new(CANDLE_ID);
    let mut histogram = HistogramSeries::new(HISTOGRAM_ID);
    candles
        .replace_all((0..point_count).map(|index| {
            let timestamp = index as i64 * 60_000;
            let time = TimePoint::new(timestamp, timestamp + 60_000, 60_000).unwrap();
            let close = 50_000.0 + (index as f64 * 0.01).sin() * 500.0;
            CandlestickPoint::new(time, close, close + 8.0, close - 8.0, close + 2.0).unwrap()
        }))
        .unwrap();
    histogram
        .replace_all((0..point_count).map(|index| {
            let timestamp = index as i64 * 60_000;
            let time = TimePoint::new(timestamp, timestamp + 60_000, 60_000).unwrap();
            HistogramPoint::new(time, 100.0 + (index % 1_000) as f64).unwrap()
        }))
        .unwrap();
    let mut model = ChartModel::new();
    model.add_series(candles).unwrap();
    model.add_histogram_series(histogram).unwrap();
    model
}
fn benchmark_scene_construction(c: &mut Criterion) {
    let mut group = c.benchmark_group("chart_scene_from_model");
    for point_count in [1_000usize, 10_000, 100_000] {
        let model = build_model(point_count);
        group.bench_with_input(
            BenchmarkId::from_parameter(point_count),
            &point_count,
            |b, _| {
                b.iter(|| {
                    let scene = ChartScene::from_model(
                        black_box(&model),
                        CANDLE_ID,
                        HISTOGRAM_ID,
                        ChartSceneConfig::default(),
                    )
                    .unwrap();
                    black_box(scene);
                })
            },
        );
    }
    group.finish();
}
criterion_group!(benches, benchmark_scene_construction);
criterion_main!(benches);
