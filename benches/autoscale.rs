use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use std::hint::black_box;

use candela_chart::autoscale::{
    CandlestickAutoscaleMode, calculate_visible_price_range_for_chart_model,
};
use candela_chart::chart_model::ChartModel;
use candela_chart::histogram::{HistogramPoint, HistogramSeries};
use candela_chart::logical_range::LogicalRange;
use candela_chart::price_scale::{PriceScale, PriceScaleId};
use candela_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use candela_chart::time_point::TimePoint;

const CANDLESTICK_SERIES_ID: SeriesId = SeriesId::new(1);
const HISTOGRAM_SERIES_ID: SeriesId = SeriesId::new(2);
const PRICE_SCALE_ID: PriceScaleId = PriceScaleId::new(1);

fn build_model(point_count: usize) -> ChartModel {
    let mut candlesticks = CandlestickSeries::new(CANDLESTICK_SERIES_ID);
    let mut histograms = HistogramSeries::new(HISTOGRAM_SERIES_ID);
    let candle_points = (0..point_count).map(|index| {
        let timestamp_ms = index as i64 * 60_000;
        let time =
            TimePoint::new(timestamp_ms, timestamp_ms + 60_000, 60_000).expect("timestamp válido");
        let close = 50_000.0 + (index as f64 * 0.01).sin() * 500.0;
        CandlestickPoint::new(time, close, close + 8.0, close - 8.0, close + 2.0)
            .expect("vela válida")
    });
    let histogram_points = (0..point_count).map(|index| {
        let timestamp_ms = index as i64 * 60_000;
        let time =
            TimePoint::new(timestamp_ms, timestamp_ms + 60_000, 60_000).expect("timestamp válido");
        HistogramPoint::new(time, 100.0 + (index % 1_000) as f64).expect("histograma válido")
    });

    candlesticks
        .replace_all(candle_points)
        .expect("serie OHLC válida");
    histograms
        .replace_all(histogram_points)
        .expect("serie de histograma válida");

    let mut model = ChartModel::new();
    model
        .add_series(candlesticks)
        .expect("identidad OHLC única");
    model
        .add_histogram_series(histograms)
        .expect("identidad de histograma única");
    model
        .add_price_scale(PriceScale::new(PRICE_SCALE_ID))
        .expect("identidad de escala única");
    model
        .assign_series_to_scale(CANDLESTICK_SERIES_ID, PRICE_SCALE_ID)
        .expect("asignación OHLC válida");
    model
        .assign_series_to_scale(HISTOGRAM_SERIES_ID, PRICE_SCALE_ID)
        .expect("asignación de histograma válida");
    model
}

fn benchmark_autoscale(c: &mut Criterion) {
    let mut group = c.benchmark_group("native_autoscale");

    for point_count in [1_000usize, 10_000, 100_000] {
        let model = build_model(point_count);

        for visible_fraction in [1.0_f64, 0.05] {
            let visible_point_count =
                ((point_count as f64 * visible_fraction).ceil() as usize).clamp(1, point_count);
            let first_visible_index = (point_count - visible_point_count) / 2;
            let last_visible_index = first_visible_index + visible_point_count - 1;
            let visible_range =
                LogicalRange::new(first_visible_index as f64, last_visible_index as f64)
                    .expect("valid logical range");
            let benchmark_id = BenchmarkId::new(
                format!("{point_count}_points"),
                format!("{:.0}_percent_visible", visible_fraction * 100.0),
            );

            group.bench_function(benchmark_id, |b| {
                b.iter(|| {
                    let result = calculate_visible_price_range_for_chart_model(
                        black_box(&model),
                        PRICE_SCALE_ID,
                        black_box(visible_range),
                        CandlestickAutoscaleMode::HighLow,
                        None,
                    )
                    .expect("valid autoscale result");
                    black_box(result);
                });
            });
        }
    }

    group.finish();
}

criterion_group!(benches, benchmark_autoscale);
criterion_main!(benches);
