use candela_chart::ChartModel;
use candela_chart::histogram::{HistogramPoint, HistogramSeries};
use candela_chart::scene::{ChartScene, ChartSceneConfig};
use candela_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use candela_chart::time_point::TimePoint;
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use std::hint::black_box;
use std::sync::{Arc, Mutex};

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

fn build_scene(model: &ChartModel) {
    let scene = ChartScene::from_model(
        black_box(model),
        CANDLE_ID,
        HISTOGRAM_ID,
        ChartSceneConfig::default(),
    )
    .unwrap();
    black_box(scene);
}

fn benchmark_snapshot_strategies(c: &mut Criterion) {
    let mut group = c.benchmark_group("immutable_snapshot_prototype");

    for point_count in [1_000usize, 10_000, 100_000] {
        let model = build_model(point_count);
        let shared = Arc::new(Mutex::new(model.clone()));

        group.bench_with_input(
            BenchmarkId::new("deep_clone_without_lock", point_count),
            &point_count,
            |b, _| b.iter(|| black_box(black_box(&model).clone())),
        );

        group.bench_with_input(
            BenchmarkId::new("deep_clone_under_mutex", point_count),
            &point_count,
            |b, _| {
                b.iter(|| {
                    let snapshot = {
                        let guard = shared.lock().unwrap();
                        guard.clone()
                    };
                    black_box(snapshot);
                })
            },
        );

        group.bench_with_input(
            BenchmarkId::new("scene_from_borrowed_model", point_count),
            &point_count,
            |b, _| b.iter(|| build_scene(&model)),
        );

        group.bench_with_input(
            BenchmarkId::new("clone_under_lock_then_scene", point_count),
            &point_count,
            |b, _| {
                b.iter(|| {
                    let snapshot = {
                        let guard = shared.lock().unwrap();
                        guard.clone()
                    };
                    build_scene(&snapshot);
                })
            },
        );
    }

    group.finish();
}

fn benchmark_copy_on_write(c: &mut Criterion) {
    let mut group = c.benchmark_group("immutable_snapshot_cow_prototype");

    for point_count in [1_000usize, 10_000, 100_000] {
        let shared = Arc::new(Mutex::new(Arc::new(build_model(point_count))));
        let timestamp = (point_count as i64 - 1) * 60_000;
        let time = TimePoint::new(timestamp, timestamp + 60_000, 60_000).unwrap();
        let update = CandlestickPoint::new(time, 50_000.0, 50_008.0, 49_992.0, 50_002.0).unwrap();

        group.bench_with_input(
            BenchmarkId::new("arc_snapshot_clone", point_count),
            &point_count,
            |b, _| {
                b.iter(|| {
                    let snapshot = {
                        let guard = shared.lock().unwrap();
                        Arc::clone(&guard)
                    };
                    black_box(snapshot);
                })
            },
        );

        group.bench_with_input(
            BenchmarkId::new("cow_update_while_snapshot_is_alive", point_count),
            &point_count,
            |b, _| {
                b.iter(|| {
                    let snapshot = {
                        let guard = shared.lock().unwrap();
                        Arc::clone(&guard)
                    };
                    {
                        let mut guard = shared.lock().unwrap();
                        Arc::make_mut(&mut guard)
                            .update_last_candlestick_point(CANDLE_ID, black_box(update))
                            .unwrap();
                    }
                    black_box(snapshot);
                })
            },
        );

        group.bench_with_input(
            BenchmarkId::new("cow_update_without_retained_snapshot", point_count),
            &point_count,
            |b, _| {
                b.iter(|| {
                    let mut guard = shared.lock().unwrap();
                    Arc::make_mut(&mut guard)
                        .update_last_candlestick_point(CANDLE_ID, black_box(update))
                        .unwrap();
                })
            },
        );
    }

    group.finish();
}
const SNAPSHOT_CHUNK_POINTS: usize = 1_024;

#[derive(Clone)]
struct ChunkedPoints {
    chunks: Vec<Arc<Vec<CandlestickPoint>>>,
    len: usize,
}

impl ChunkedPoints {
    fn from_points(points: Vec<CandlestickPoint>) -> Self {
        let len = points.len();
        let chunks = points
            .chunks(SNAPSHOT_CHUNK_POINTS)
            .map(|chunk| Arc::new(chunk.to_vec()))
            .collect();
        Self { chunks, len }
    }

    fn push(&mut self, point: CandlestickPoint) {
        match self.chunks.last_mut() {
            Some(last) if last.len() < SNAPSHOT_CHUNK_POINTS => {
                Arc::make_mut(last).push(point);
            }
            _ => self.chunks.push(Arc::new(vec![point])),
        }
        self.len += 1;
    }
}

fn benchmark_shared_point_buffers(c: &mut Criterion) {
    let mut group = c.benchmark_group("immutable_snapshot_point_buffer_prototype");

    for point_count in [1_000usize, 10_000, 100_000] {
        let points = (0..point_count)
            .map(|index| {
                let timestamp = index as i64 * 60_000;
                let time = TimePoint::new(timestamp, timestamp + 60_000, 60_000).unwrap();
                CandlestickPoint::new(time, 50_000.0, 50_008.0, 49_992.0, 50_002.0).unwrap()
            })
            .collect::<Vec<_>>();
        let next_timestamp = point_count as i64 * 60_000;
        let next_time = TimePoint::new(next_timestamp, next_timestamp + 60_000, 60_000).unwrap();
        let next_point =
            CandlestickPoint::new(next_time, 50_000.0, 50_008.0, 49_992.0, 50_002.0).unwrap();
        let arc_vec = Arc::new(points.clone());
        let chunked = Arc::new(ChunkedPoints::from_points(points));

        group.bench_with_input(
            BenchmarkId::new("arc_vec_snapshot_clone", point_count),
            &point_count,
            |b, _| b.iter(|| black_box(Arc::clone(&arc_vec))),
        );
        group.bench_with_input(
            BenchmarkId::new("arc_vec_append_with_snapshot_alive", point_count),
            &point_count,
            |b, _| {
                b.iter(|| {
                    let mut current = Arc::clone(&arc_vec);
                    let snapshot = Arc::clone(&current);
                    Arc::make_mut(&mut current).push(black_box(next_point));
                    black_box(snapshot);
                    black_box(current);
                })
            },
        );
        group.bench_with_input(
            BenchmarkId::new("chunked_snapshot_clone", point_count),
            &point_count,
            |b, _| b.iter(|| black_box(Arc::clone(&chunked))),
        );
        group.bench_with_input(
            BenchmarkId::new("chunked_append_with_snapshot_alive", point_count),
            &point_count,
            |b, _| {
                b.iter(|| {
                    let mut current = Arc::clone(&chunked);
                    let snapshot = Arc::clone(&current);
                    Arc::make_mut(&mut current).push(black_box(next_point));
                    black_box(snapshot);
                    black_box(current);
                })
            },
        );
    }

    group.finish();
}

criterion_group!(
    benches,
    benchmark_snapshot_strategies,
    benchmark_copy_on_write,
    benchmark_shared_point_buffers
);
criterion_main!(benches);
