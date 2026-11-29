use crate::logical_range::LogicalRange;
use crate::price_scale::{PriceScaleRange, PriceScaleRangeError};
use crate::series_collection::{ChartSeriesRef, SeriesCollection};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CandlestickAutoscaleMode {
    #[default]
    HighLow,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AutoscaleResult {
    Range(PriceScaleRange),
    Empty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoscaleError {
    NonFiniteHistogramBaseline,
    RangeOverflow,
    InvalidRange(PriceScaleRangeError),
}

impl From<PriceScaleRangeError> for AutoscaleError {
    fn from(error: PriceScaleRangeError) -> Self {
        Self::InvalidRange(error)
    }
}

pub fn calculate_visible_price_range(
    collection: &SeriesCollection,
    visible_range: LogicalRange,
    candlestick_mode: CandlestickAutoscaleMode,
    histogram_baseline: Option<f64>,
) -> Result<AutoscaleResult, AutoscaleError> {
    if histogram_baseline.is_some_and(|baseline| !baseline.is_finite()) {
        return Err(AutoscaleError::NonFiniteHistogramBaseline);
    }

    let Some(indices) = visible_range.strict_indices(collection.time_scale().len()) else {
        return Ok(AutoscaleResult::Empty);
    };

    let first_index = *indices.start();
    let last_index = *indices.end();
    let mut bounds: Option<(f64, f64)> = None;

    for series in collection.iter() {
        match series {
            ChartSeriesRef::Candlestick(series) => {
                for point in series.points() {
                    if !is_in_logical_range(
                        collection,
                        point.timestamp_ms(),
                        first_index,
                        last_index,
                    ) {
                        continue;
                    }
                    let (min, max) = match candlestick_mode {
                        CandlestickAutoscaleMode::HighLow => (point.low(), point.high()),
                        CandlestickAutoscaleMode::Close => (point.close(), point.close()),
                    };
                    include_value(&mut bounds, min, max);
                }
            }
            ChartSeriesRef::Histogram(series) => {
                for point in series.points() {
                    if !is_in_logical_range(
                        collection,
                        point.timestamp_ms(),
                        first_index,
                        last_index,
                    ) {
                        continue;
                    }
                    include_value(&mut bounds, point.value(), point.value());
                    if let Some(baseline) = histogram_baseline {
                        include_value(&mut bounds, baseline, baseline);
                    }
                }
            }
        }
    }

    let Some((min, max)) = bounds else {
        return Ok(AutoscaleResult::Empty);
    };

    if !(max - min).is_finite() {
        return Err(AutoscaleError::RangeOverflow);
    }

    Ok(AutoscaleResult::Range(PriceScaleRange::new(min, max)?))
}

fn is_in_logical_range(
    collection: &SeriesCollection,
    timestamp_ms: i64,
    first_index: usize,
    last_index: usize,
) -> bool {
    collection
        .time_scale()
        .logical_index(timestamp_ms)
        .is_some_and(|index| (first_index..=last_index).contains(&index))
}

fn include_value(bounds: &mut Option<(f64, f64)>, min: f64, max: f64) {
    *bounds = Some(match *bounds {
        Some((current_min, current_max)) => (current_min.min(min), current_max.max(max)),
        None => (min, max),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::histogram::{HistogramPoint, HistogramSeries};
    use crate::series::{CandlestickPoint, CandlestickSeries, SeriesId};
    use crate::time_point::TimePoint;

    fn time(timestamp_ms: i64) -> TimePoint {
        TimePoint::new(timestamp_ms, timestamp_ms + 1, 1).unwrap()
    }

    fn candle(timestamp_ms: i64, open: f64, high: f64, low: f64, close: f64) -> CandlestickPoint {
        CandlestickPoint::new(time(timestamp_ms), open, high, low, close).unwrap()
    }

    fn histogram(timestamp_ms: i64, value: f64) -> HistogramPoint {
        HistogramPoint::new(time(timestamp_ms), value).unwrap()
    }

    fn collection_with_candles(points: Vec<CandlestickPoint>) -> SeriesCollection {
        let mut series = CandlestickSeries::new(SeriesId::new(1));
        series.replace_all(points).unwrap();
        let mut collection = SeriesCollection::new();
        collection.add_series(series).unwrap();
        collection
    }

    #[test]
    fn high_low_mode_includes_visible_candle_wicks() {
        let collection = collection_with_candles(vec![
            candle(0, 100.0, 130.0, 90.0, 110.0),
            candle(1, 110.0, 125.0, 95.0, 105.0),
        ]);
        let range = LogicalRange::new(0.0, 1.0).unwrap();

        assert_eq!(
            calculate_visible_price_range(
                &collection,
                range,
                CandlestickAutoscaleMode::HighLow,
                None
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(90.0, 130.0).unwrap()
            ))
        );
    }

    #[test]
    fn close_mode_ignores_wicks_outside_visible_closes() {
        let collection = collection_with_candles(vec![
            candle(0, 100.0, 130.0, 90.0, 110.0),
            candle(1, 110.0, 125.0, 95.0, 105.0),
        ]);
        let range = LogicalRange::new(0.0, 1.0).unwrap();

        assert_eq!(
            calculate_visible_price_range(
                &collection,
                range,
                CandlestickAutoscaleMode::Close,
                None
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(105.0, 110.0).unwrap()
            ))
        );
    }

    #[test]
    fn sparse_series_use_the_shared_time_scale_logical_indices() {
        let mut candles = CandlestickSeries::new(SeriesId::new(1));
        candles
            .replace_all([
                candle(0, 10.0, 11.0, 9.0, 10.0),
                candle(30, 30.0, 31.0, 29.0, 30.0),
            ])
            .unwrap();
        let mut histogram_series = HistogramSeries::new(SeriesId::new(2));
        histogram_series
            .replace_all([histogram(10, 4.0), histogram(20, 6.0), histogram(40, 8.0)])
            .unwrap();

        let mut collection = SeriesCollection::new();
        collection.add_series(candles).unwrap();
        collection.add_histogram_series(histogram_series).unwrap();

        assert_eq!(collection.time_scale().timestamps(), &[0, 10, 20, 30, 40]);
        assert_eq!(
            calculate_visible_price_range(
                &collection,
                LogicalRange::new(1.2, 3.1).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(4.0, 31.0).unwrap()
            ))
        );
    }

    #[test]
    fn narrow_fractional_ranges_include_adjacent_logical_points() {
        let collection = collection_with_candles(vec![
            candle(0, 10.0, 11.0, 9.0, 10.0),
            candle(1, 20.0, 21.0, 19.0, 20.0),
            candle(2, 30.0, 31.0, 29.0, 30.0),
        ]);

        assert_eq!(
            calculate_visible_price_range(
                &collection,
                LogicalRange::new(1.2, 1.8).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(19.0, 31.0).unwrap()
            ))
        );
    }

    #[test]
    fn histogram_baseline_is_included_only_when_explicitly_supplied() {
        let mut series = HistogramSeries::new(SeriesId::new(2));
        series
            .replace_all([histogram(0, 4.0), histogram(1, 8.0)])
            .unwrap();
        let mut collection = SeriesCollection::new();
        collection.add_histogram_series(series).unwrap();
        let visible = LogicalRange::new(0.0, 1.0).unwrap();

        assert_eq!(
            calculate_visible_price_range(
                &collection,
                visible,
                CandlestickAutoscaleMode::HighLow,
                None
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(4.0, 8.0).unwrap()
            ))
        );
        assert_eq!(
            calculate_visible_price_range(
                &collection,
                visible,
                CandlestickAutoscaleMode::HighLow,
                Some(-2.0)
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(-2.0, 8.0).unwrap()
            ))
        );
    }

    #[test]
    fn empty_visible_data_returns_an_explicit_empty_result() {
        let collection = collection_with_candles(Vec::new());

        assert_eq!(
            calculate_visible_price_range(
                &collection,
                LogicalRange::new(0.0, 2.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None
            ),
            Ok(AutoscaleResult::Empty)
        );
    }

    #[test]
    fn invalid_baselines_and_overflow_are_reported() {
        let collection = collection_with_candles(Vec::new());
        assert_eq!(
            calculate_visible_price_range(
                &collection,
                LogicalRange::new(0.0, 1.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                Some(f64::NAN)
            ),
            Err(AutoscaleError::NonFiniteHistogramBaseline)
        );

        let extreme = collection_with_candles(vec![candle(0, 0.0, f64::MAX, -f64::MAX, 0.0)]);
        assert_eq!(
            calculate_visible_price_range(
                &extreme,
                LogicalRange::new(0.0, 0.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None
            ),
            Err(AutoscaleError::RangeOverflow)
        );
    }

    #[test]
    fn out_of_data_visible_ranges_return_empty() {
        let collection = collection_with_candles(vec![candle(0, 10.0, 11.0, 9.0, 10.0)]);

        assert_eq!(
            calculate_visible_price_range(
                &collection,
                LogicalRange::new(2.0, 4.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None
            ),
            Ok(AutoscaleResult::Empty)
        );
    }
}
