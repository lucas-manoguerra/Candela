use candela_chart::autoscale::{
    AutoscaleResult, CandlestickAutoscaleMode, calculate_visible_candlestick_price_range,
};
use candela_chart::histogram::{HistogramPoint, HistogramSeries};
use candela_chart::logical_range::LogicalRange;
use candela_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use candela_chart::time_point::TimePoint;
use candela_chart::{ChartModel, ChartSeriesRef};

fn time(timestamp_ms: i64) -> TimePoint {
    TimePoint::new(timestamp_ms, timestamp_ms + 60_000, 60_000).unwrap()
}

fn candle(timestamp_ms: i64, close: f64) -> CandlestickPoint {
    CandlestickPoint::new(
        time(timestamp_ms),
        close - 1.0,
        close + 2.0,
        close - 2.0,
        close,
    )
    .unwrap()
}

fn histogram(timestamp_ms: i64, value: f64) -> HistogramPoint {
    HistogramPoint::new(time(timestamp_ms), value).unwrap()
}

#[test]
fn public_model_access_tracks_series_mutations_and_shared_time_scale() {
    let candle_id = SeriesId::new(1);
    let histogram_id = SeriesId::new(2);
    let mut model = ChartModel::new();
    model.add_series(CandlestickSeries::new(candle_id)).unwrap();
    model
        .add_histogram_series(HistogramSeries::new(histogram_id))
        .unwrap();

    model
        .replace_candlestick_points(candle_id, [candle(60_000, 10.0), candle(180_000, 12.0)])
        .unwrap();
    model
        .replace_histogram_points(
            histogram_id,
            [histogram(120_000, 4.0), histogram(180_000, 6.0)],
        )
        .unwrap();
    model
        .upsert_candlestick_point(candle_id, candle(240_000, 13.0))
        .unwrap();
    model
        .upsert_histogram_point(histogram_id, histogram(240_000, 8.0))
        .unwrap();
    model
        .update_last_candlestick_point(candle_id, candle(240_000, 14.0))
        .unwrap();
    model
        .update_last_histogram_point(histogram_id, histogram(240_000, 9.0))
        .unwrap();

    assert_eq!(model.series_by_id(candle_id).unwrap().id(), candle_id);
    assert_eq!(model.series_by_id(histogram_id).unwrap().id(), histogram_id);
    assert!(
        matches!(model.series_by_id(candle_id), Some(ChartSeriesRef::Candlestick(series)) if series.points().len() == 3 && series.points()[2].close() == 14.0)
    );
    assert!(
        matches!(model.series_by_id(histogram_id), Some(ChartSeriesRef::Histogram(series)) if series.points().len() == 3 && series.points()[2].value() == 9.0)
    );
    assert_eq!(model.iter_series().count(), 2);
    assert_eq!(
        model.time_scale().timestamps(),
        &[60_000, 120_000, 180_000, 240_000]
    );
    assert_eq!(model.time_scale().time_to_logical(120_000), Some(1.0));
}

#[test]
fn public_model_access_handles_empty_and_unknown_series_ids() {
    let mut model = ChartModel::new();
    assert!(model.series_by_id(SeriesId::new(999)).is_none());
    assert_eq!(model.iter_series().count(), 0);
    assert!(model.time_scale().is_empty());
    assert!(
        model
            .replace_candlestick_points(SeriesId::new(999), [candle(60_000, 10.0)])
            .is_err()
    );
}

#[test]
fn public_model_autoscale_uses_only_candlestick_observations() {
    let mut candles = CandlestickSeries::new(SeriesId::new(10));
    candles.replace_all([candle(60_000, 10.0)]).unwrap();
    let mut histogram_series = HistogramSeries::new(SeriesId::new(11));
    histogram_series
        .replace_all([histogram(60_000, 50_000.0)])
        .unwrap();

    let mut model = ChartModel::new();
    model.add_series(candles).unwrap();
    model.add_histogram_series(histogram_series).unwrap();

    let result = calculate_visible_candlestick_price_range(
        &model,
        LogicalRange::new(0.0, 0.0).unwrap(),
        CandlestickAutoscaleMode::HighLow,
    )
    .unwrap();
    let range = match result {
        AutoscaleResult::Range(range) => range,
        AutoscaleResult::Empty => panic!("expected candlestick range"),
    };
    assert_eq!((range.min(), range.max()), (8.0, 12.0));
}
