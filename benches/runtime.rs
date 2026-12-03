use candela_chart::ChartModel;
use candela_chart::RenderColor;
use candela_chart::histogram::{HistogramPoint, HistogramSeries};
use candela_chart::interaction::controller::InteractionController;
use candela_chart::interaction::{InteractionEvent, PointerMoveEvent};
use candela_chart::layout::ChartLayout;
use candela_chart::localization_runtime::ChartFormatters;
use candela_chart::scene::{ChartScene, ChartSceneConfig, SeriesMarkerTextMetrics};
use candela_chart::scene::{InvalidationMask, InvalidationReason};
use candela_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use candela_chart::series_markers::{SeriesMarker, SeriesMarkerPosition, SeriesMarkerShape};
use candela_chart::time_point::TimePoint;
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use std::hint::black_box;

fn benchmark_price_formatting(c: &mut Criterion) {
    let mut group = c.benchmark_group("runtime_price_formatting");
    for count in [8usize, 32, 128] {
        let values = (0..count)
            .map(|index| 100.0 + index as f64 * 0.125)
            .collect::<Vec<_>>();
        let fallback = vec![String::new(); count];
        let batch = ChartFormatters::new().with_tickmarks_price_formatter(1, |values| {
            values.iter().map(|value| format!("{value:.2}")).collect()
        });
        let single = ChartFormatters::new().with_price_formatter(1, |value| format!("{value:.2}"));
        group.bench_with_input(
            BenchmarkId::new("batch_callback", count),
            &values,
            |b, values| {
                b.iter(|| black_box(batch.format_price_labels(black_box(values), false, &fallback)))
            },
        );
        group.bench_with_input(
            BenchmarkId::new("single_callback_fallback_loop", count),
            &values,
            |b, values| {
                b.iter(|| {
                    black_box(single.format_price_labels(black_box(values), false, &fallback))
                })
            },
        );
        group.bench_with_input(
            BenchmarkId::new("fallback_labels_copy", count),
            &values,
            |b, values| {
                b.iter(|| {
                    black_box(ChartFormatters::new().format_price_labels(
                        black_box(values),
                        false,
                        &fallback,
                    ))
                })
            },
        );
    }
    group.finish();
}

fn benchmark_time_formatting(c: &mut Criterion) {
    let fallback = ChartFormatters::new();
    let callback =
        ChartFormatters::new().with_time_formatter(1, |timestamp| format!("{timestamp}"));
    let localization =
        candela_chart::ChartLocalization::new(candela_chart::LocalizationOptions::default())
            .unwrap();
    let timestamp = 1_735_689_600_000i64;
    let mut group = c.benchmark_group("runtime_time_formatting");
    group.bench_function("host_callback", |b| {
        b.iter(|| {
            black_box(
                callback
                    .format_time(black_box(timestamp), &localization)
                    .unwrap(),
            )
        })
    });
    group.bench_function("icu_localization_fallback", |b| {
        b.iter(|| {
            black_box(
                fallback
                    .format_time(black_box(timestamp), &localization)
                    .unwrap(),
            )
        })
    });
    group.finish();
}

fn benchmark_interaction_dispatch(c: &mut Criterion) {
    let mut controller = InteractionController::new(1280.0, 720.0);
    let mut model = ChartModel::new();
    let event = InteractionEvent::PointerMove(PointerMoveEvent { x: 640.0, y: 360.0 });
    c.bench_function("interaction_dispatch/pointer_move", |b| {
        b.iter(|| black_box(controller.on_event(black_box(&mut model), 1_000, black_box(&event))))
    });
}

fn benchmark_invalidation_merge(c: &mut Criterion) {
    let levels = [
        InvalidationReason::CursorOnly,
        InvalidationReason::Overlay,
        InvalidationReason::SeriesData,
        InvalidationReason::ScaleLayout,
        InvalidationReason::Full,
    ];
    let masks = levels.map(|level| InvalidationMask { level });
    let mut group = c.benchmark_group("invalidation_mask_merge");
    for count in [2usize, 4, 5] {
        group.bench_with_input(
            BenchmarkId::new("merge_chain", count),
            &count,
            |b, &count| {
                b.iter(|| {
                    let input = black_box(&masks[..count]);
                    let result = input
                        .iter()
                        .copied()
                        .fold(InvalidationMask::none(), InvalidationMask::merge);
                    black_box(result)
                })
            },
        );
    }
    group.finish();
}

fn benchmark_marker_text_layout(c: &mut Criterion) {
    let mut group = c.benchmark_group("series_marker_text_layout");
    for marker_count in [100usize, 1_000, 10_000] {
        let candle_id = SeriesId::new(1);
        let histogram_id = SeriesId::new(2);
        let mut candles = CandlestickSeries::new(candle_id);
        candles
            .replace_all((0..marker_count).map(|index| {
                let timestamp = index as i64 * 60_000;
                let time = TimePoint::new(timestamp, timestamp + 60_000, 60_000).unwrap();
                let price = 100.0 + index as f64 * 0.01;
                CandlestickPoint::new(time, price, price + 1.0, price - 1.0, price + 0.25).unwrap()
            }))
            .unwrap();
        let mut histogram = HistogramSeries::new(histogram_id);
        histogram
            .replace_all((0..marker_count).map(|index| {
                let timestamp = index as i64 * 60_000;
                let time = TimePoint::new(timestamp, timestamp + 60_000, 60_000).unwrap();
                HistogramPoint::new(time, 100.0 + (index % 100) as f64).unwrap()
            }))
            .unwrap();
        let markers = (0..marker_count)
            .map(|index| {
                let timestamp = index as i64 * 60_000;
                SeriesMarker::new(
                    timestamp,
                    SeriesMarkerPosition::AboveBar,
                    SeriesMarkerShape::Circle,
                    RenderColor::GREEN,
                    None,
                )
                .unwrap()
                .with_text(format!("marker-{index}"))
            })
            .collect::<Vec<_>>();
        let mut model = ChartModel::new();
        model.add_series(candles).unwrap();
        model.add_histogram_series(histogram).unwrap();
        model.set_series_markers(candle_id, markers).unwrap();
        let scene =
            ChartScene::from_model(&model, candle_id, histogram_id, ChartSceneConfig::default())
                .unwrap();
        let layout = ChartLayout::compute(1280.0, 720.0);
        group.bench_with_input(
            BenchmarkId::new("measure_and_compose", marker_count),
            &scene,
            |b, scene| {
                b.iter(|| {
                    black_box(
                        scene.build_series_marker_layer_with_text_metrics(&layout, |text| {
                            SeriesMarkerTextMetrics {
                                width: text.chars().count() as f32 * 7.0,
                                height: 12.0,
                            }
                        }),
                    )
                })
            },
        );
    }
    group.finish();
}

criterion_group!(
    benches,
    benchmark_price_formatting,
    benchmark_time_formatting,
    benchmark_interaction_dispatch,
    benchmark_invalidation_merge,
    benchmark_marker_text_layout
);
criterion_main!(benches);
