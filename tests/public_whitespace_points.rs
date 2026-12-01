use candela_chart::ChartModel;
use candela_chart::histogram::{HistogramPoint, HistogramSeries};
use candela_chart::layout::ChartLayout;
use candela_chart::scene::{ChartScene, ChartSceneConfig};
use candela_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use candela_chart::time_point::TimePoint;

const DAY: i64 = 86_400_000;

fn time(timestamp_ms: i64) -> TimePoint {
    TimePoint::new(timestamp_ms, timestamp_ms + DAY, DAY).unwrap()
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

fn model_with_sparse_series() -> (ChartModel, SeriesId, SeriesId) {
    let candle_id = SeriesId::new(101);
    let histogram_id = SeriesId::new(102);
    let mut candles = CandlestickSeries::new(candle_id);
    candles
        .replace_all([candle(0, 10.0), candle(4 * DAY, 14.0)])
        .unwrap();
    let mut histogram_series = HistogramSeries::new(histogram_id);
    histogram_series
        .replace_all([histogram(2 * DAY, 5.0)])
        .unwrap();
    let mut model = ChartModel::new();
    model.add_series(candles).unwrap();
    model.add_histogram_series(histogram_series).unwrap();
    (model, candle_id, histogram_id)
}

#[test]
fn whitespace_points_join_sparse_series_in_shared_time_domain_and_scene() {
    let (mut model, candle_id, histogram_id) = model_with_sparse_series();
    model
        .set_series_whitespace_points(candle_id, [DAY, 3 * DAY])
        .unwrap();
    model
        .set_series_whitespace_points(histogram_id, [5 * DAY])
        .unwrap();

    assert_eq!(
        model.series_whitespace_points(candle_id),
        Some(&[DAY, 3 * DAY][..])
    );
    assert_eq!(
        model.series_whitespace_points(histogram_id),
        Some(&[5 * DAY][..])
    );
    assert_eq!(
        model.time_scale().timestamps(),
        &[0, DAY, 2 * DAY, 3 * DAY, 4 * DAY, 5 * DAY]
    );
    assert_eq!(model.time_scale().len(), 6);

    let scene = ChartScene::from_model(
        &model,
        candle_id,
        histogram_id,
        ChartSceneConfig {
            screen_width: 1_000.0,
            screen_height: 600.0,
            ..ChartSceneConfig::default()
        },
    )
    .unwrap();
    let layer = scene.build_overlay_layer(&ChartLayout::compute(1_000.0, 600.0));
    assert!(!layer.time_axis_labels.is_empty());
}

#[test]
fn whitespace_points_validate_order_and_concrete_timestamp_conflicts_atomically() {
    let (mut model, candle_id, _) = model_with_sparse_series();
    model
        .set_series_whitespace_points(candle_id, [DAY, 3 * DAY])
        .unwrap();

    assert!(
        model
            .set_series_whitespace_points(candle_id, [3 * DAY, DAY])
            .is_err()
    );
    assert!(
        model
            .set_series_whitespace_points(candle_id, [4 * DAY])
            .is_err()
    );
    assert_eq!(
        model.series_whitespace_points(candle_id),
        Some(&[DAY, 3 * DAY][..])
    );
    assert!(
        model
            .set_series_whitespace_points(SeriesId::new(999), [DAY])
            .is_err()
    );
}

#[test]
fn concrete_data_replaces_whitespace_at_the_same_series_timestamp() {
    let (mut model, candle_id, _) = model_with_sparse_series();
    model
        .set_series_whitespace_points(candle_id, [DAY, 3 * DAY])
        .unwrap();
    model
        .upsert_candlestick_point(candle_id, candle(DAY, 11.0))
        .unwrap();

    assert_eq!(
        model.series_whitespace_points(candle_id),
        Some(&[3 * DAY][..])
    );
    assert_eq!(
        model.time_scale().timestamps(),
        &[0, DAY, 2 * DAY, 3 * DAY, 4 * DAY]
    );
}

#[test]
fn replacing_or_removing_series_rebuilds_time_scale_without_stale_whitespace() {
    let (mut model, candle_id, histogram_id) = model_with_sparse_series();
    model
        .set_series_whitespace_points(candle_id, [DAY, 3 * DAY])
        .unwrap();
    model
        .replace_candlestick_points(candle_id, [candle(0, 10.0), candle(DAY, 11.0)])
        .unwrap();
    assert_eq!(
        model.series_whitespace_points(candle_id),
        Some(&[3 * DAY][..])
    );
    assert_eq!(model.time_scale().timestamps(), &[0, DAY, 2 * DAY, 3 * DAY]);

    model.remove_series(candle_id).unwrap();
    assert_eq!(model.series_whitespace_points(candle_id), None);
    assert_eq!(model.time_scale().timestamps(), &[2 * DAY]);

    model.remove_series(histogram_id).unwrap();
    assert!(model.time_scale().is_empty());
}

#[test]
fn histogram_data_promotes_its_whitespace_timestamp_to_a_value() {
    let (mut model, _, histogram_id) = model_with_sparse_series();
    model
        .set_series_whitespace_points(histogram_id, [DAY])
        .unwrap();
    model
        .upsert_histogram_point(histogram_id, histogram(DAY, 7.0))
        .unwrap();

    assert_eq!(model.series_whitespace_points(histogram_id), None);
    assert_eq!(model.time_scale().timestamps(), &[0, DAY, 2 * DAY, 4 * DAY]);
}

#[test]
fn empty_whitespace_replacement_clears_only_that_series_anchors() {
    let (mut model, candle_id, _) = model_with_sparse_series();
    model
        .set_series_whitespace_points(candle_id, [DAY, 3 * DAY])
        .unwrap();
    model.set_series_whitespace_points(candle_id, []).unwrap();

    assert_eq!(model.series_whitespace_points(candle_id), None);
    assert_eq!(model.time_scale().timestamps(), &[0, 2 * DAY, 4 * DAY]);
}
