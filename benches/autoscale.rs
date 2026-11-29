use std::hint::black_box;
use std::time::Instant;

use apex_chart::autoscale::{
    AutoscaleResult, CandlestickAutoscaleMode, calculate_visible_price_range_for_chart_model,
};
use apex_chart::chart_model::ChartModel;
use apex_chart::histogram::{HistogramPoint, HistogramSeries};
use apex_chart::logical_range::LogicalRange;
use apex_chart::price_scale::{PriceScale, PriceScaleId};
use apex_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use apex_chart::time_point::TimePoint;

const CANDLESTICK_SERIES_ID: SeriesId = SeriesId::new(1);
const HISTOGRAM_SERIES_ID: SeriesId = SeriesId::new(2);
const PRICE_SCALE_ID: PriceScaleId = PriceScaleId::new(1);
const ITERATIONS: usize = 20;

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

fn benchmark_autoscale(point_count: usize, visible_fraction: f64) {
    let model = build_model(point_count);
    let visible_point_count =
        ((point_count as f64 * visible_fraction).ceil() as usize).clamp(1, point_count);
    let first_visible_index = (point_count - visible_point_count) / 2;
    let last_visible_index = first_visible_index + visible_point_count - 1;
    let visible_range = LogicalRange::new(first_visible_index as f64, last_visible_index as f64)
        .expect("rango lógico válido");
    let start = Instant::now();

    for _ in 0..ITERATIONS {
        let result = calculate_visible_price_range_for_chart_model(
            black_box(&model),
            PRICE_SCALE_ID,
            black_box(visible_range),
            CandlestickAutoscaleMode::HighLow,
            None,
        )
        .expect("autoscale válido");
        black_box(matches!(result, AutoscaleResult::Range(_)));
    }

    let elapsed = start.elapsed();
    let total_visible_points = visible_point_count.saturating_mul(2 * ITERATIONS);
    let nanos_per_visible_point = elapsed.as_nanos() / total_visible_points.max(1) as u128;
    let visible_percent = visible_fraction * 100.0;

    println!(
        "apex_chart_autoscale: {point_count} points per series, {visible_percent:.0}% visible ({visible_point_count} per series), {ITERATIONS} iterations in {elapsed:?} ({nanos_per_visible_point} ns/visible point)"
    );
}

fn main() {
    for point_count in [1_000, 10_000, 100_000] {
        benchmark_autoscale(point_count, 1.0);
        benchmark_autoscale(point_count, 0.05);
    }
}
