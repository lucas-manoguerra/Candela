use candela_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use candela_chart::time_point::TimePoint;
use candela_chart::{CandlestickSeriesHandle, Chart, ChartModel};
use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;
use std::sync::{Arc, Barrier, Mutex, RwLock, Weak};
use std::thread;

const SERIES_ID: SeriesId = SeriesId::new(1);
const STEP_MS: i64 = 60_000;
const HISTORY_POINTS: i64 = 1_000;
const CONTENTION_OPS: usize = 10_000;
const UPDATE_TIMESTAMP: i64 = (HISTORY_POINTS - 1) * STEP_MS;

struct ChartState {
    model: ChartModel,
    removed: bool,
}

fn point(timestamp_ms: i64) -> CandlestickPoint {
    let time = TimePoint::new(timestamp_ms, timestamp_ms + STEP_MS, STEP_MS).unwrap();
    CandlestickPoint::new(time, 99.0, 102.0, 98.0, 101.0).unwrap()
}

fn state() -> ChartState {
    let mut model = ChartModel::new();
    let mut series = CandlestickSeries::new(SERIES_ID);
    series
        .replace_all((0..HISTORY_POINTS).map(|index| point(index * STEP_MS)))
        .unwrap();
    model.add_series(series).unwrap();
    ChartState {
        model,
        removed: false,
    }
}

fn series_len(model: &ChartModel) -> usize {
    match model.series_by_id(SERIES_ID).unwrap() {
        candela_chart::ChartSeriesRef::Candlestick(series) => series.len(),
        candela_chart::ChartSeriesRef::Histogram(series) => series.len(),
    }
}

fn weak_mutex_update(handle: &Weak<Mutex<ChartState>>) {
    let state = handle.upgrade().unwrap();
    let mut state = state.lock().unwrap();
    assert!(!state.removed);
    state
        .model
        .update_last_candlestick_point(SERIES_ID, black_box(point(UPDATE_TIMESTAMP)))
        .unwrap();
    black_box(series_len(&state.model));
}

fn weak_rwlock_update(handle: &Weak<RwLock<ChartState>>) {
    let state = handle.upgrade().unwrap();
    let mut state = state.write().unwrap();
    assert!(!state.removed);
    state
        .model
        .update_last_candlestick_point(SERIES_ID, black_box(point(UPDATE_TIMESTAMP)))
        .unwrap();
    black_box(series_len(&state.model));
}

fn weak_mutex_read(handle: &Weak<Mutex<ChartState>>) {
    let state = handle.upgrade().unwrap();
    let state = state.lock().unwrap();
    assert!(!state.removed);
    black_box(series_len(&state.model));
}

fn weak_rwlock_read(handle: &Weak<RwLock<ChartState>>) {
    let state = handle.upgrade().unwrap();
    let state = state.read().unwrap();
    assert!(!state.removed);
    black_box(series_len(&state.model));
}

fn public_facade() -> (Chart, CandlestickSeriesHandle) {
    let chart = Chart::new();
    let series = chart.add_candlestick_series().unwrap();
    series
        .set_data((0..HISTORY_POINTS).map(|index| point(index * STEP_MS)))
        .unwrap();
    (chart, series)
}

fn benchmark_public_facade(c: &mut Criterion) {
    let (_chart, series) = public_facade();
    c.bench_function("facade_public_api/update_and_len", |b| {
        b.iter(|| {
            series.update(black_box(point(UPDATE_TIMESTAMP))).unwrap();
            black_box(series.len().unwrap());
        })
    });

    let (_chart, series) = public_facade();
    c.bench_function("facade_public_api/read_len", |b| {
        b.iter(|| black_box(series.len().unwrap()))
    });
}
fn benchmark_handle_update(c: &mut Criterion) {
    let mut group = c.benchmark_group("facade_handle_update_weak_upgrade");

    let mutex = Arc::new(Mutex::new(state()));
    let mutex_handle = Arc::downgrade(&mutex);
    group.bench_function("arc_mutex_weak_handle", |b| {
        b.iter(|| weak_mutex_update(&mutex_handle))
    });

    let rwlock = Arc::new(RwLock::new(state()));
    let rwlock_handle = Arc::downgrade(&rwlock);
    group.bench_function("arc_rwlock_weak_handle", |b| {
        b.iter(|| weak_rwlock_update(&rwlock_handle))
    });

    group.finish();
}

fn benchmark_handle_read(c: &mut Criterion) {
    let mut group = c.benchmark_group("facade_handle_read_weak_upgrade");

    let mutex = Arc::new(Mutex::new(state()));
    let mutex_handle = Arc::downgrade(&mutex);
    group.bench_function("arc_mutex_weak_handle", |b| {
        b.iter(|| weak_mutex_read(&mutex_handle))
    });

    let rwlock = Arc::new(RwLock::new(state()));
    let rwlock_handle = Arc::downgrade(&rwlock);
    group.bench_function("arc_rwlock_weak_handle", |b| {
        b.iter(|| weak_rwlock_read(&rwlock_handle))
    });

    group.finish();
}

fn benchmark_reader_writer_contention(c: &mut Criterion) {
    let mutex = Arc::new(Mutex::new(state()));
    let mutex_handle = Arc::downgrade(&mutex);
    c.bench_function(
        "facade_handle_contention/arc_mutex_2_readers_1_writer",
        |b| {
            b.iter(|| {
                let barrier = Arc::new(Barrier::new(3));
                thread::scope(|scope| {
                    let writer_state = mutex_handle.clone();
                    let writer_barrier = Arc::clone(&barrier);
                    scope.spawn(move || {
                        writer_barrier.wait();
                        for _ in 0..CONTENTION_OPS {
                            weak_mutex_update(&writer_state);
                        }
                    });
                    for _ in 0..2 {
                        let reader_state = mutex_handle.clone();
                        let reader_barrier = Arc::clone(&barrier);
                        scope.spawn(move || {
                            reader_barrier.wait();
                            for _ in 0..CONTENTION_OPS {
                                weak_mutex_read(&reader_state);
                            }
                        });
                    }
                });
            })
        },
    );

    let rwlock = Arc::new(RwLock::new(state()));
    let rwlock_handle = Arc::downgrade(&rwlock);
    c.bench_function(
        "facade_handle_contention/arc_rwlock_2_readers_1_writer",
        |b| {
            b.iter(|| {
                let barrier = Arc::new(Barrier::new(3));
                thread::scope(|scope| {
                    let writer_state = rwlock_handle.clone();
                    let writer_barrier = Arc::clone(&barrier);
                    scope.spawn(move || {
                        writer_barrier.wait();
                        for _ in 0..CONTENTION_OPS {
                            weak_rwlock_update(&writer_state);
                        }
                    });
                    for _ in 0..2 {
                        let reader_state = rwlock_handle.clone();
                        let reader_barrier = Arc::clone(&barrier);
                        scope.spawn(move || {
                            reader_barrier.wait();
                            for _ in 0..CONTENTION_OPS {
                                weak_rwlock_read(&reader_state);
                            }
                        });
                    }
                });
            })
        },
    );
}

criterion_group!(
    benches,
    benchmark_public_facade,
    benchmark_handle_update,
    benchmark_handle_read,
    benchmark_reader_writer_contention
);
criterion_main!(benches);
