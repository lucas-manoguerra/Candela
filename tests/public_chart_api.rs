use candela_chart::{
    CandlestickSeriesHandle, Chart, ChartError, HistogramSeriesHandle,
    histogram::HistogramPoint,
    series::{CandlestickPoint, SeriesError},
    time_point::TimePoint,
};

const MINUTE_MS: i64 = 60_000;

fn time(timestamp_ms: i64) -> TimePoint {
    TimePoint::new(timestamp_ms, timestamp_ms + MINUTE_MS, MINUTE_MS).unwrap()
}

fn candle(timestamp_ms: i64, close: f64) -> CandlestickPoint {
    CandlestickPoint::new(
        time(timestamp_ms),
        close - 1.0,
        close + 1.0,
        close - 2.0,
        close,
    )
    .unwrap()
}

fn histogram(timestamp_ms: i64, value: f64) -> HistogramPoint {
    HistogramPoint::new(time(timestamp_ms), value).unwrap()
}

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn facade_and_handles_are_send_and_sync() {
    assert_send_sync::<Chart>();
    assert_send_sync::<CandlestickSeriesHandle>();
    assert_send_sync::<HistogramSeriesHandle>();
}

#[test]
fn chart_allocates_series_ids_and_keeps_them_private() {
    let chart = Chart::new();
    let candles = chart.add_candlestick_series().unwrap();
    let volume = chart.add_histogram_series().unwrap();

    candles.update(candle(0, 10.0)).unwrap();
    volume.update(histogram(0, 100.0)).unwrap();

    assert_eq!(chart.series_count().unwrap(), 2);
    assert_eq!(candles.data().unwrap(), vec![candle(0, 10.0)]);
    assert_eq!(volume.data().unwrap(), vec![histogram(0, 100.0)]);
}

#[test]
fn set_data_sorts_observations_and_rejects_duplicates_atomically() {
    let chart = Chart::new();
    let candles = chart.add_candlestick_series().unwrap();

    candles
        .set_data([candle(120_000, 12.0), candle(0, 10.0), candle(60_000, 11.0)])
        .unwrap();
    assert_eq!(
        candles.data().unwrap(),
        vec![candle(0, 10.0), candle(60_000, 11.0), candle(120_000, 12.0)]
    );

    let before = candles.data().unwrap();
    let error = candles
        .set_data([candle(180_000, 13.0), candle(180_000, 14.0)])
        .unwrap_err();
    assert_eq!(
        error,
        ChartError::Model(candela_chart::ChartModelError::Series(
            candela_chart::SeriesCollectionError::Series(SeriesError::DuplicateTimestamp(180_000))
        ))
    );
    assert_eq!(candles.data().unwrap(), before);
}

#[test]
fn update_replaces_latest_or_appends_and_rejects_historical_points() {
    let chart = Chart::new();
    let candles = chart.add_candlestick_series().unwrap();

    candles.update(candle(0, 10.0)).unwrap();
    candles.update(candle(60_000, 11.0)).unwrap();
    candles.update(candle(60_000, 12.0)).unwrap();

    assert_eq!(
        candles.data().unwrap(),
        vec![candle(0, 10.0), candle(60_000, 12.0)]
    );

    let error = candles.update(candle(0, 9.0)).unwrap_err();
    assert_eq!(
        error,
        ChartError::Model(candela_chart::ChartModelError::Series(
            candela_chart::SeriesCollectionError::Series(SeriesError::OutOfOrderUpdate {
                last_timestamp_ms: 60_000,
                incoming_timestamp_ms: 0,
            })
        ))
    );
    assert_eq!(candles.len().unwrap(), 2);
}

#[test]
fn cloned_charts_share_state_and_handles() {
    let chart = Chart::new();
    let chart_clone = chart.clone();
    let candles = chart.add_candlestick_series().unwrap();
    let candles_clone = candles.clone();

    candles_clone.update(candle(0, 10.0)).unwrap();

    assert_eq!(chart_clone.series_count().unwrap(), 1);
    assert_eq!(candles.data().unwrap(), vec![candle(0, 10.0)]);
}

#[test]
fn removing_series_invalidates_all_cloned_handles() {
    let chart = Chart::new();
    let candles = chart.add_candlestick_series().unwrap();
    let clone = candles.clone();

    candles.remove().unwrap();

    assert_eq!(candles.len(), Err(ChartError::SeriesRemoved));
    assert_eq!(clone.data(), Err(ChartError::SeriesRemoved));
    assert_eq!(chart.series_count().unwrap(), 0);
}

#[test]
fn removing_chart_invalidates_handles_and_chart_clones() {
    let chart = Chart::new();
    let chart_clone = chart.clone();
    let candles = chart.add_candlestick_series().unwrap();

    chart.remove().unwrap();
    chart.remove().unwrap();

    assert_eq!(candles.len(), Err(ChartError::ChartRemoved));
    assert_eq!(chart_clone.series_count(), Err(ChartError::ChartRemoved));
}

#[test]
fn dropping_last_chart_owner_invalidates_handles() {
    let candles = {
        let chart = Chart::new();
        chart.add_candlestick_series().unwrap()
    };

    assert_eq!(candles.len(), Err(ChartError::ChartDropped));
}

#[test]
fn histogram_handle_uses_histogram_data_and_updates() {
    let chart = Chart::new();
    let volume = chart.add_histogram_series().unwrap();

    volume
        .set_data([histogram(60_000, 2.0), histogram(0, 1.0)])
        .unwrap();
    volume.update(histogram(60_000, 3.0)).unwrap();

    assert_eq!(
        volume.data().unwrap(),
        vec![histogram(0, 1.0), histogram(60_000, 3.0)]
    );
}

#[test]
fn prelude_exposes_the_initial_consumer_api() {
    use candela_chart::prelude::{
        CandlestickPoint as PreludeCandlestickPoint, Chart as PreludeChart,
        TimePoint as PreludeTimePoint,
    };

    let chart = PreludeChart::new();
    let series = chart.add_candlestick_series().unwrap();
    let interval = PreludeTimePoint::new(0, MINUTE_MS, MINUTE_MS).unwrap();
    let point = PreludeCandlestickPoint::new(interval, 9.0, 11.0, 8.0, 10.0).unwrap();

    series.set_data([point]).unwrap();
    assert_eq!(series.len().unwrap(), 1);
}

#[test]
fn cloned_handles_can_update_from_multiple_threads() {
    let chart = Chart::new();
    let series = chart.add_candlestick_series().unwrap();
    let left = series.clone();
    let right = series.clone();

    std::thread::scope(|scope| {
        scope.spawn(move || left.update(candle(0, 10.0)).unwrap());
        scope.spawn(move || right.update(candle(0, 11.0)).unwrap());
    });

    assert_eq!(series.len().unwrap(), 1);
    assert!(matches!(series.data().unwrap()[0].close(), 10.0 | 11.0));
}

#[test]
fn debug_output_does_not_expose_chart_or_series_identity() {
    let chart = Chart::new();
    let series = chart.add_candlestick_series().unwrap();

    let chart_debug = format!("{chart:?}");
    let series_debug = format!("{series:?}");

    assert_eq!(chart_debug, "Chart { .. }");
    assert_eq!(series_debug, "CandlestickSeriesHandle { .. }");
    assert!(!chart_debug.contains("SeriesId"));
    assert!(!series_debug.contains("SeriesId"));
}
