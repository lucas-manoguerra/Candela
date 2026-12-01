//! Histogram observations and series storage.

use crate::price_format::PriceFormat;
use crate::series::{SeriesError, SeriesId};
use crate::time_point::TimePoint;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Validation failures for histogram observations.
/// Validation failures for histogram observations.
#[allow(missing_docs)]
pub enum HistogramPointError {
    NonFiniteValue,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// One finite histogram value associated with a time interval.
pub struct HistogramPoint {
    time: TimePoint,
    value: f64,
}

impl HistogramPoint {
    /// Creates a histogram point and rejects non-finite values.
    pub fn new(time: TimePoint, value: f64) -> Result<Self, HistogramPointError> {
        if !value.is_finite() {
            return Err(HistogramPointError::NonFiniteValue);
        }
        Ok(Self { time, value })
    }

    /// Returns the time interval associated with this observation.
    pub const fn time(self) -> TimePoint {
        self.time
    }

    /// Returns the opening timestamp in UTC milliseconds.
    pub const fn timestamp_ms(self) -> i64 {
        self.time.open_time_ms()
    }

    /// Returns the histogram value.
    pub const fn value(self) -> f64 {
        self.value
    }
}

#[derive(Debug, Clone, PartialEq)]
/// Ordered histogram observations with an independent price format.
pub struct HistogramSeries {
    id: SeriesId,
    points: Vec<HistogramPoint>,
    price_format: PriceFormat,
    baseline: Option<f64>,
}

impl HistogramSeries {
    /// Creates an empty histogram series with the supplied identity.
    pub fn new(id: SeriesId) -> Self {
        Self {
            id,
            points: Vec::new(),
            price_format: PriceFormat::default(),
            baseline: None,
        }
    }

    /// Returns the price format configured for this series.
    pub const fn price_format(&self) -> PriceFormat {
        self.price_format
    }

    /// Replaces the price format used by this series.
    pub fn set_price_format(&mut self, price_format: PriceFormat) {
        self.price_format = price_format;
    }

    /// Returns the optional baseline used by rendering and histogram autoscaling.
    pub const fn baseline(&self) -> Option<f64> {
        self.baseline
    }

    /// Sets an explicit finite baseline; `None` restores the zero baseline for rendering.
    pub fn set_baseline(&mut self, baseline: Option<f64>) -> bool {
        if baseline.is_some_and(|value| !value.is_finite()) {
            return false;
        }
        self.baseline = baseline;
        true
    }

    /// Returns the stable identity of this series.
    pub const fn id(&self) -> SeriesId {
        self.id
    }

    /// Returns the ordered histogram observations.
    pub fn points(&self) -> &[HistogramPoint] {
        &self.points
    }

    /// Returns the number of stored observations.
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// Returns whether the series contains no observations.
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Atomically replaces all observations after validating timestamp uniqueness.
    pub fn replace_all<I>(&mut self, points: I) -> Result<(), SeriesError>
    where
        I: IntoIterator<Item = HistogramPoint>,
    {
        let mut replacement: Vec<_> = points.into_iter().collect();
        replacement.sort_by_key(|point| point.timestamp_ms());

        if let Some(pair) = replacement
            .windows(2)
            .find(|pair| pair[0].timestamp_ms() == pair[1].timestamp_ms())
        {
            return Err(SeriesError::DuplicateTimestamp(pair[0].timestamp_ms()));
        }

        self.points = replacement;
        Ok(())
    }

    /// Inserts or replaces an observation while preserving timestamp order.
    pub fn upsert(&mut self, point: HistogramPoint) {
        let timestamp_ms = point.timestamp_ms();
        match self
            .points
            .binary_search_by_key(&timestamp_ms, |existing| existing.timestamp_ms())
        {
            Ok(index) => self.points[index] = point,
            Err(index) => self.points.insert(index, point),
        }
    }

    /// Appends or replaces the latest observation and rejects historical updates.
    pub fn update_last(&mut self, point: HistogramPoint) -> Result<(), SeriesError> {
        let incoming_timestamp_ms = point.timestamp_ms();
        let Some(last) = self.points.last() else {
            self.points.push(point);
            return Ok(());
        };

        let last_timestamp_ms = last.timestamp_ms();
        if incoming_timestamp_ms < last_timestamp_ms {
            return Err(SeriesError::OutOfOrderUpdate {
                last_timestamp_ms,
                incoming_timestamp_ms,
            });
        }

        if incoming_timestamp_ms == last_timestamp_ms {
            *self.points.last_mut().expect("last point exists") = point;
        } else {
            self.points.push(point);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(timestamp_ms: i64, value: f64) -> HistogramPoint {
        let time = TimePoint::new(timestamp_ms, timestamp_ms + 60_000, 60_000).unwrap();
        HistogramPoint::new(time, value).unwrap()
    }

    #[test]
    fn histogram_series_owns_an_independent_price_format() {
        let mut series = HistogramSeries::new(SeriesId::new(7));
        let format = PriceFormat::new(
            crate::price_format::PriceFormatKind::Volume,
            Some(1),
            1.0,
            None,
        )
        .unwrap();
        series.set_price_format(format);
        assert_eq!(series.price_format(), format);
    }

    #[test]
    fn histogram_series_accepts_optional_finite_baselines() {
        let mut series = HistogramSeries::new(SeriesId::new(9));
        assert_eq!(series.baseline(), None);
        assert!(series.set_baseline(Some(100.0)));
        assert_eq!(series.baseline(), Some(100.0));
        assert!(!series.set_baseline(Some(f64::NAN)));
        assert_eq!(series.baseline(), Some(100.0));
        assert!(series.set_baseline(None));
        assert_eq!(series.baseline(), None);
    }

    #[test]
    fn point_rejects_non_finite_values() {
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();

        assert_eq!(
            HistogramPoint::new(time, f64::NAN),
            Err(HistogramPointError::NonFiniteValue)
        );
        assert_eq!(
            HistogramPoint::new(time, f64::INFINITY),
            Err(HistogramPointError::NonFiniteValue)
        );
        assert_eq!(
            HistogramPoint::new(time, f64::NEG_INFINITY),
            Err(HistogramPointError::NonFiniteValue)
        );
    }

    #[test]
    fn point_preserves_zero_and_negative_values() {
        assert_eq!(point(0, 0.0).value(), 0.0);
        assert_eq!(point(60_000, -12.5).value(), -12.5);
    }

    #[test]
    fn replace_all_sorts_points_and_preserves_gaps() {
        let mut series = HistogramSeries::new(SeriesId::new(7));
        series
            .replace_all([point(180_000, 3.0), point(0, 1.0), point(60_000, 2.0)])
            .unwrap();

        assert_eq!(
            series
                .points()
                .iter()
                .map(|point| point.timestamp_ms())
                .collect::<Vec<_>>(),
            vec![0, 60_000, 180_000]
        );
        assert_eq!(
            series
                .points()
                .iter()
                .map(|point| point.value())
                .collect::<Vec<_>>(),
            vec![1.0, 2.0, 3.0]
        );
    }

    #[test]
    fn replace_all_rejects_duplicates_without_mutating_existing_data() {
        let mut series = HistogramSeries::new(SeriesId::new(1));
        series.replace_all([point(0, 1.0)]).unwrap();

        assert_eq!(
            series.replace_all([point(60_000, 2.0), point(60_000, 3.0)]),
            Err(SeriesError::DuplicateTimestamp(60_000))
        );
        assert_eq!(series.points(), &[point(0, 1.0)]);
    }

    #[test]
    fn upsert_replaces_existing_points_and_inserts_historical_points() {
        let mut series = HistogramSeries::new(SeriesId::new(1));
        series
            .replace_all([point(0, 1.0), point(120_000, 3.0)])
            .unwrap();

        series.upsert(point(120_000, 4.0));
        series.upsert(point(60_000, 2.0));

        assert_eq!(series.len(), 3);
        assert_eq!(series.points()[1], point(60_000, 2.0));
        assert_eq!(series.points()[2], point(120_000, 4.0));
    }

    #[test]
    fn update_last_appends_or_replaces_only_the_latest_point() {
        let mut series = HistogramSeries::new(SeriesId::new(1));
        series.update_last(point(0, 1.0)).unwrap();
        series.update_last(point(60_000, 2.0)).unwrap();
        series.update_last(point(60_000, 3.0)).unwrap();

        assert_eq!(series.len(), 2);
        assert_eq!(series.points()[1], point(60_000, 3.0));
    }

    #[test]
    fn update_last_rejects_historical_timestamps_without_mutation() {
        let mut series = HistogramSeries::new(SeriesId::new(1));
        series.update_last(point(60_000, 2.0)).unwrap();

        assert_eq!(
            series.update_last(point(0, 1.0)),
            Err(SeriesError::OutOfOrderUpdate {
                last_timestamp_ms: 60_000,
                incoming_timestamp_ms: 0,
            })
        );
        assert_eq!(series.points(), &[point(60_000, 2.0)]);
    }
}
