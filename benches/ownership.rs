use candela_chart::ChartModel;
use candela_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use candela_chart::time_point::TimePoint;
use criterion::{Criterion, criterion_group, criterion_main};
use std::cell::RefCell;
use std::hint::black_box;
use std::rc::Rc;
use std::sync::{Arc, Barrier, Mutex, RwLock};
use std::thread;

const SERIES_ID: SeriesId = SeriesId::new(1);
const STEP_MS: i64 = 60_000;
const HISTORY_POINTS: i64 = 1_000;
const CONTENTION_OPS: usize = 10_000;
const UPDATE_TIMESTAMP: i64 = (HISTORY_POINTS - 1) * STEP_MS;

fn point(timestamp_ms: i64) -> CandlestickPoint {
    let time = TimePoint::new(timestamp_ms, timestamp_ms + STEP_MS, STEP_MS).unwrap();
    CandlestickPoint::new(time, 99.0, 102.0, 98.0, 101.0).unwrap()
}

fn model() -> ChartModel {
    let mut model = ChartModel::new();
    let mut series = CandlestickSeries::new(SERIES_ID);
    series
        .replace_all((0..HISTORY_POINTS).map(|index| point(index * STEP_MS)))
        .unwrap();
    model.add_series(series).unwrap();
    model
}

fn series_len(model: &ChartModel) -> usize {
    match model.series_by_id(SERIES_ID).unwrap() {
        candela_chart::ChartSeriesRef::Candlestick(series) => series.len(),
        candela_chart::ChartSeriesRef::Histogram(series) => series.len(),
    }
}

fn benchmark_single_thread_updates(c: &mut Criterion) {
    let mut group = c.benchmark_group("chart_ownership_update_single_thread");

    let mut direct = model();
    group.bench_function("borrowed_direct_model", |b| {
        b.iter(|| {
            direct
                .update_last_candlestick_point(SERIES_ID, black_box(point(UPDATE_TIMESTAMP)))
                .unwrap();
            black_box(series_len(&direct));
        })
    });

    let single_threaded = Rc::new(RefCell::new(model()));
    group.bench_function("rc_refcell", |b| {
        b.iter(|| {
            let mut model = single_threaded.borrow_mut();
            model
                .update_last_candlestick_point(SERIES_ID, black_box(point(UPDATE_TIMESTAMP)))
                .unwrap();
            black_box(series_len(&model));
        })
    });

    let mutex = Arc::new(Mutex::new(model()));
    group.bench_function("arc_mutex", |b| {
        b.iter(|| {
            let mut model = mutex.lock().unwrap();
            model
                .update_last_candlestick_point(SERIES_ID, black_box(point(UPDATE_TIMESTAMP)))
                .unwrap();
            black_box(series_len(&model));
        })
    });

    let rwlock = Arc::new(RwLock::new(model()));
    group.bench_function("arc_rwlock", |b| {
        b.iter(|| {
            let mut model = rwlock.write().unwrap();
            model
                .update_last_candlestick_point(SERIES_ID, black_box(point(UPDATE_TIMESTAMP)))
                .unwrap();
            black_box(series_len(&model));
        })
    });

    group.finish();
}

fn benchmark_read_access(c: &mut Criterion) {
    let mut group = c.benchmark_group("chart_ownership_read_access");

    let direct = model();
    group.bench_function("borrowed_direct_model", |b| {
        b.iter(|| black_box(series_len(&direct)))
    });

    let single_threaded = Rc::new(RefCell::new(model()));
    group.bench_function("rc_refcell", |b| {
        b.iter(|| black_box(series_len(&single_threaded.borrow())))
    });

    let mutex = Arc::new(Mutex::new(model()));
    group.bench_function("arc_mutex", |b| {
        b.iter(|| {
            let model = mutex.lock().unwrap();
            black_box(series_len(&model))
        })
    });

    let rwlock = Arc::new(RwLock::new(model()));
    group.bench_function("arc_rwlock", |b| {
        b.iter(|| {
            let model = rwlock.read().unwrap();
            black_box(series_len(&model))
        })
    });

    group.finish();
}

fn benchmark_reader_writer_contention(c: &mut Criterion) {
    let mutex = Arc::new(Mutex::new(model()));
    c.bench_function(
        "chart_ownership_contention/arc_mutex_2_readers_1_writer",
        |b| {
            b.iter(|| {
                let barrier = Arc::new(Barrier::new(3));
                thread::scope(|scope| {
                    let writer_state = Arc::clone(&mutex);
                    let writer_barrier = Arc::clone(&barrier);
                    scope.spawn(move || {
                        writer_barrier.wait();
                        for _ in 0..CONTENTION_OPS {
                            let mut model = writer_state.lock().unwrap();
                            model
                                .update_last_candlestick_point(SERIES_ID, point(UPDATE_TIMESTAMP))
                                .unwrap();
                        }
                    });
                    for _ in 0..2 {
                        let reader_state = Arc::clone(&mutex);
                        let reader_barrier = Arc::clone(&barrier);
                        scope.spawn(move || {
                            reader_barrier.wait();
                            for _ in 0..CONTENTION_OPS {
                                let model = reader_state.lock().unwrap();
                                black_box(series_len(&model));
                            }
                        });
                    }
                });
            })
        },
    );

    let rwlock = Arc::new(RwLock::new(model()));
    c.bench_function(
        "chart_ownership_contention/arc_rwlock_2_readers_1_writer",
        |b| {
            b.iter(|| {
                let barrier = Arc::new(Barrier::new(3));
                thread::scope(|scope| {
                    let writer_state = Arc::clone(&rwlock);
                    let writer_barrier = Arc::clone(&barrier);
                    scope.spawn(move || {
                        writer_barrier.wait();
                        for _ in 0..CONTENTION_OPS {
                            let mut model = writer_state.write().unwrap();
                            model
                                .update_last_candlestick_point(SERIES_ID, point(UPDATE_TIMESTAMP))
                                .unwrap();
                        }
                    });
                    for _ in 0..2 {
                        let reader_state = Arc::clone(&rwlock);
                        let reader_barrier = Arc::clone(&barrier);
                        scope.spawn(move || {
                            reader_barrier.wait();
                            for _ in 0..CONTENTION_OPS {
                                let model = reader_state.read().unwrap();
                                black_box(series_len(&model));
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
    benchmark_single_thread_updates,
    benchmark_read_access,
    benchmark_reader_writer_contention
);
criterion_main!(benches);
