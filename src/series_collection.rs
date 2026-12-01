//! Typed series registry and shared time-scale indexing.

use crate::histogram::HistogramSeries;
use crate::price_format::PriceFormat;
use crate::series::{CandlestickPoint, CandlestickSeries, SeriesError, SeriesId};
use crate::time_scale::TimeScale;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Errors returned when managing typed series and synchronized observations.
#[allow(missing_docs)]
pub enum SeriesCollectionError {
    DuplicateSeriesId(SeriesId),
    UnknownSeriesId(SeriesId),
    MismatchedPointTimestamps {
        candlestick_timestamp_ms: i64,
        histogram_timestamp_ms: i64,
    },
    MismatchedPairedSeriesTimestamps {
        candlestick_timestamp_ms: Option<i64>,
        histogram_timestamp_ms: Option<i64>,
    },
    Series(SeriesError),
    WhitespacePointsOutOfOrder {
        previous_timestamp_ms: i64,
        incoming_timestamp_ms: i64,
    },
    WhitespaceTimestampConflictsWithData(i64),
}

impl From<SeriesError> for SeriesCollectionError {
    fn from(error: SeriesError) -> Self {
        Self::Series(error)
    }
}

#[derive(Debug, Clone, PartialEq)]
/// A typed chart series stored by the chart model.
#[allow(missing_docs)]
pub enum ChartSeries {
    Candlestick(CandlestickSeries),
    Histogram(HistogramSeries),
}

impl ChartSeries {
    /// Returns the stable identity of this chart series.
    pub const fn id(&self) -> SeriesId {
        match self {
            Self::Candlestick(series) => series.id(),
            Self::Histogram(series) => series.id(),
        }
    }

    fn timestamps(&self) -> impl Iterator<Item = i64> + '_ {
        match self {
            Self::Candlestick(series) => SeriesTimestamps::Candlestick(series.points().iter()),
            Self::Histogram(series) => SeriesTimestamps::Histogram(series.points().iter()),
        }
    }
}

enum SeriesTimestamps<'a> {
    Candlestick(std::slice::Iter<'a, CandlestickPoint>),
    Histogram(std::slice::Iter<'a, crate::histogram::HistogramPoint>),
}

impl Iterator for SeriesTimestamps<'_> {
    type Item = i64;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Candlestick(points) => points.next().map(|point| point.timestamp_ms()),
            Self::Histogram(points) => points.next().map(|point| point.timestamp_ms()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Borrowed view of a typed series registered in a chart model.
pub enum ChartSeriesRef<'a> {
    /// A candlestick series.
    Candlestick(&'a CandlestickSeries),
    /// A histogram series.
    Histogram(&'a HistogramSeries),
}

impl ChartSeriesRef<'_> {
    /// Returns the price format configured for this series.
    pub const fn price_format(self) -> PriceFormat {
        match self {
            Self::Candlestick(series) => series.price_format(),
            Self::Histogram(series) => series.price_format(),
        }
    }

    /// Returns the stable identity of this chart series.
    pub const fn id(self) -> SeriesId {
        match self {
            Self::Candlestick(series) => series.id(),
            Self::Histogram(series) => series.id(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeriesCollection {
    series: Vec<ChartSeries>,
    time_scale: TimeScale,
    whitespace_points: BTreeMap<SeriesId, Vec<i64>>,
}

impl SeriesCollection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_series(&mut self, series: CandlestickSeries) -> Result<(), SeriesCollectionError> {
        self.add_chart_series(ChartSeries::Candlestick(series))
    }

    pub fn add_histogram_series(
        &mut self,
        series: HistogramSeries,
    ) -> Result<(), SeriesCollectionError> {
        self.add_chart_series(ChartSeries::Histogram(series))
    }

    pub fn add_chart_series(&mut self, series: ChartSeries) -> Result<(), SeriesCollectionError> {
        let id = series.id();
        if self.series.iter().any(|existing| existing.id() == id) {
            return Err(SeriesCollectionError::DuplicateSeriesId(id));
        }

        self.series.push(series);
        self.rebuild_time_scale();
        Ok(())
    }

    pub fn remove_series(&mut self, id: SeriesId) -> Option<ChartSeries> {
        let index = self.series.iter().position(|series| series.id() == id)?;
        let removed = self.series.remove(index);
        self.whitespace_points.remove(&id);
        self.rebuild_time_scale();
        Some(removed)
    }

    pub fn set_series_order(&mut self, id: SeriesId, order: usize) -> bool {
        let Some(current_index) = self.series.iter().position(|series| series.id() == id) else {
            return false;
        };
        let series = self.series.remove(current_index);
        let target_index = order.min(self.series.len());
        self.series.insert(target_index, series);
        self.rebuild_time_scale();
        true
    }

    pub fn series_order(&self, id: SeriesId) -> Option<usize> {
        self.series.iter().position(|series| series.id() == id)
    }

    pub fn set_price_format(
        &mut self,
        id: SeriesId,
        price_format: PriceFormat,
    ) -> Result<(), SeriesCollectionError> {
        let series = self
            .series
            .iter_mut()
            .find(|series| series.id() == id)
            .ok_or(SeriesCollectionError::UnknownSeriesId(id))?;
        match series {
            ChartSeries::Candlestick(series) => series.set_price_format(price_format),
            ChartSeries::Histogram(series) => series.set_price_format(price_format),
        }
        Ok(())
    }
    pub fn series(&self, id: SeriesId) -> Option<ChartSeriesRef<'_>> {
        self.series
            .iter()
            .find(|series| series.id() == id)
            .map(|series| match series {
                ChartSeries::Candlestick(series) => ChartSeriesRef::Candlestick(series),
                ChartSeries::Histogram(series) => ChartSeriesRef::Histogram(series),
            })
    }

    pub fn iter(&self) -> impl Iterator<Item = ChartSeriesRef<'_>> {
        self.series.iter().map(|series| match series {
            ChartSeries::Candlestick(series) => ChartSeriesRef::Candlestick(series),
            ChartSeries::Histogram(series) => ChartSeriesRef::Histogram(series),
        })
    }

    pub fn len(&self) -> usize {
        self.series.len()
    }

    pub fn is_empty(&self) -> bool {
        self.series.is_empty()
    }

    /// Returns the ordered whitespace timestamps registered for one series.
    pub fn whitespace_points(&self, id: SeriesId) -> Option<&[i64]> {
        self.whitespace_points.get(&id).map(Vec::as_slice)
    }

    /// Replaces the whitespace timestamps for a registered series.
    /// Timestamps must be strictly increasing and cannot duplicate concrete observations.
    pub fn set_whitespace_points<I>(
        &mut self,
        id: SeriesId,
        timestamps: I,
    ) -> Result<(), SeriesCollectionError>
    where
        I: IntoIterator<Item = i64>,
    {
        let series = self
            .series(id)
            .ok_or(SeriesCollectionError::UnknownSeriesId(id))?;
        let mut points = Vec::new();
        let mut previous = None;
        for timestamp_ms in timestamps {
            if let Some(previous_timestamp_ms) =
                previous.filter(|previous| timestamp_ms <= *previous)
            {
                return Err(SeriesCollectionError::WhitespacePointsOutOfOrder {
                    previous_timestamp_ms,
                    incoming_timestamp_ms: timestamp_ms,
                });
            }
            let conflicts = match series {
                ChartSeriesRef::Candlestick(series) => series
                    .points()
                    .iter()
                    .any(|point| point.timestamp_ms() == timestamp_ms),
                ChartSeriesRef::Histogram(series) => series
                    .points()
                    .iter()
                    .any(|point| point.timestamp_ms() == timestamp_ms),
            };
            if conflicts {
                return Err(SeriesCollectionError::WhitespaceTimestampConflictsWithData(
                    timestamp_ms,
                ));
            }
            points.push(timestamp_ms);
            previous = Some(timestamp_ms);
        }
        if points.is_empty() {
            self.whitespace_points.remove(&id);
        } else {
            self.whitespace_points.insert(id, points);
        }
        self.rebuild_time_scale();
        Ok(())
    }
    pub fn time_scale(&self) -> &TimeScale {
        &self.time_scale
    }

    pub fn clear(&mut self) -> bool {
        if self.series.is_empty() {
            return false;
        }
        self.series.clear();
        self.whitespace_points.clear();
        self.time_scale = TimeScale::default();
        true
    }

    pub fn upsert_paired_points(
        &mut self,
        candlestick_id: SeriesId,
        candlestick_point: CandlestickPoint,
        histogram_id: SeriesId,
        histogram_point: crate::histogram::HistogramPoint,
    ) -> Result<(), SeriesCollectionError> {
        let candlestick_timestamp_ms = candlestick_point.timestamp_ms();
        let histogram_timestamp_ms = histogram_point.timestamp_ms();
        if candlestick_timestamp_ms != histogram_timestamp_ms {
            return Err(SeriesCollectionError::MismatchedPointTimestamps {
                candlestick_timestamp_ms,
                histogram_timestamp_ms,
            });
        }
        let timestamp_exists = self
            .time_scale
            .timestamps()
            .binary_search(&candlestick_timestamp_ms)
            .is_ok();
        let last_shared_timestamp = self.time_scale.timestamps().last().copied();

        let candlestick_index = self
            .series
            .iter()
            .position(|entry| matches!(entry, ChartSeries::Candlestick(series) if series.id() == candlestick_id))
            .ok_or(SeriesCollectionError::UnknownSeriesId(candlestick_id))?;
        let histogram_index = self
            .series
            .iter()
            .position(|entry| matches!(entry, ChartSeries::Histogram(series) if series.id() == histogram_id))
            .ok_or(SeriesCollectionError::UnknownSeriesId(histogram_id))?;

        if let ChartSeries::Candlestick(series) = &mut self.series[candlestick_index] {
            series.upsert(candlestick_point);
        }
        if let ChartSeries::Histogram(series) = &mut self.series[histogram_index] {
            series.upsert(histogram_point);
        }
        self.remove_whitespace_overlapping_data(candlestick_id);

        self.remove_whitespace_overlapping_data(histogram_id);

        self.update_shared_time_scale(
            candlestick_timestamp_ms,
            timestamp_exists,
            last_shared_timestamp,
        );
        Ok(())
    }

    pub fn update_last_paired_points(
        &mut self,
        candlestick_id: SeriesId,
        candlestick_point: CandlestickPoint,
        histogram_id: SeriesId,
        histogram_point: crate::histogram::HistogramPoint,
    ) -> Result<(), SeriesCollectionError> {
        let candlestick_timestamp_ms = candlestick_point.timestamp_ms();
        let histogram_timestamp_ms = histogram_point.timestamp_ms();
        if candlestick_timestamp_ms != histogram_timestamp_ms {
            return Err(SeriesCollectionError::MismatchedPointTimestamps {
                candlestick_timestamp_ms,
                histogram_timestamp_ms,
            });
        }
        let timestamp_exists = self
            .time_scale
            .timestamps()
            .binary_search(&candlestick_timestamp_ms)
            .is_ok();
        let last_shared_timestamp = self.time_scale.timestamps().last().copied();

        let candlestick_index = self
            .series
            .iter()
            .position(|entry| matches!(entry, ChartSeries::Candlestick(series) if series.id() == candlestick_id))
            .ok_or(SeriesCollectionError::UnknownSeriesId(candlestick_id))?;
        let histogram_index = self
            .series
            .iter()
            .position(|entry| matches!(entry, ChartSeries::Histogram(series) if series.id() == histogram_id))
            .ok_or(SeriesCollectionError::UnknownSeriesId(histogram_id))?;

        let candlestick_last = match &self.series[candlestick_index] {
            ChartSeries::Candlestick(series) => {
                series.points().last().map(|point| point.timestamp_ms())
            }
            ChartSeries::Histogram(_) => None,
        };
        let histogram_last = match &self.series[histogram_index] {
            ChartSeries::Histogram(series) => {
                series.points().last().map(|point| point.timestamp_ms())
            }
            ChartSeries::Candlestick(_) => None,
        };

        for last_timestamp_ms in [candlestick_last, histogram_last].into_iter().flatten() {
            if candlestick_timestamp_ms < last_timestamp_ms {
                return Err(SeriesCollectionError::Series(
                    SeriesError::OutOfOrderUpdate {
                        last_timestamp_ms,
                        incoming_timestamp_ms: candlestick_timestamp_ms,
                    },
                ));
            }
        }

        if let ChartSeries::Candlestick(series) = &mut self.series[candlestick_index] {
            series.update_last(candlestick_point)?;
        }
        if let ChartSeries::Histogram(series) = &mut self.series[histogram_index] {
            series.update_last(histogram_point)?;
        }
        self.remove_whitespace_overlapping_data(candlestick_id);

        self.remove_whitespace_overlapping_data(histogram_id);

        self.update_shared_time_scale(
            candlestick_timestamp_ms,
            timestamp_exists,
            last_shared_timestamp,
        );
        Ok(())
    }

    pub fn replace_paired_points<C, H>(
        &mut self,
        candlestick_id: SeriesId,
        candlestick_points: C,
        histogram_id: SeriesId,
        histogram_points: H,
    ) -> Result<(), SeriesCollectionError>
    where
        C: IntoIterator<Item = CandlestickPoint>,
        H: IntoIterator<Item = crate::histogram::HistogramPoint>,
    {
        let candlestick_index = self
            .series
            .iter()
            .position(|entry| matches!(entry, ChartSeries::Candlestick(series) if series.id() == candlestick_id))
            .ok_or(SeriesCollectionError::UnknownSeriesId(candlestick_id))?;
        let histogram_index = self
            .series
            .iter()
            .position(|entry| matches!(entry, ChartSeries::Histogram(series) if series.id() == histogram_id))
            .ok_or(SeriesCollectionError::UnknownSeriesId(histogram_id))?;

        let mut candlestick_replacement = match &self.series[candlestick_index] {
            ChartSeries::Candlestick(series) => series.clone(),
            ChartSeries::Histogram(_) => {
                return Err(SeriesCollectionError::UnknownSeriesId(candlestick_id));
            }
        };
        let mut histogram_replacement = match &self.series[histogram_index] {
            ChartSeries::Histogram(series) => series.clone(),
            ChartSeries::Candlestick(_) => {
                return Err(SeriesCollectionError::UnknownSeriesId(histogram_id));
            }
        };

        candlestick_replacement.replace_all(candlestick_points)?;
        histogram_replacement.replace_all(histogram_points)?;

        let candlestick_timestamps = candlestick_replacement
            .points()
            .iter()
            .map(|point| point.timestamp_ms());
        let histogram_timestamps = histogram_replacement
            .points()
            .iter()
            .map(|point| point.timestamp_ms());
        let mut paired_timestamps = candlestick_timestamps.zip(histogram_timestamps);
        if let Some((candlestick_timestamp_ms, histogram_timestamp_ms)) =
            paired_timestamps.find(|(candlestick, histogram)| candlestick != histogram)
        {
            return Err(SeriesCollectionError::MismatchedPairedSeriesTimestamps {
                candlestick_timestamp_ms: Some(candlestick_timestamp_ms),
                histogram_timestamp_ms: Some(histogram_timestamp_ms),
            });
        }

        let candlestick_len = candlestick_replacement.len();
        let histogram_len = histogram_replacement.len();
        if candlestick_len != histogram_len {
            return Err(SeriesCollectionError::MismatchedPairedSeriesTimestamps {
                candlestick_timestamp_ms: candlestick_replacement
                    .points()
                    .get(histogram_len)
                    .map(|point| point.timestamp_ms()),
                histogram_timestamp_ms: histogram_replacement
                    .points()
                    .get(candlestick_len)
                    .map(|point| point.timestamp_ms()),
            });
        }

        self.series[candlestick_index] = ChartSeries::Candlestick(candlestick_replacement);
        self.series[histogram_index] = ChartSeries::Histogram(histogram_replacement);
        self.remove_whitespace_overlapping_data(candlestick_id);
        self.remove_whitespace_overlapping_data(histogram_id);
        self.rebuild_time_scale();
        Ok(())
    }

    pub fn replace_series_points<I>(
        &mut self,
        id: SeriesId,
        points: I,
    ) -> Result<(), SeriesCollectionError>
    where
        I: IntoIterator<Item = CandlestickPoint>,
    {
        self.replace_candlestick_points(id, points)
    }

    pub fn replace_candlestick_points<I>(
        &mut self,
        id: SeriesId,
        points: I,
    ) -> Result<(), SeriesCollectionError>
    where
        I: IntoIterator<Item = CandlestickPoint>,
    {
        let series = self
            .series
            .iter_mut()
            .find_map(|entry| match entry {
                ChartSeries::Candlestick(series) if series.id() == id => Some(series),
                _ => None,
            })
            .ok_or(SeriesCollectionError::UnknownSeriesId(id))?;
        series.replace_all(points)?;
        self.remove_whitespace_overlapping_data(id);
        self.rebuild_time_scale();
        Ok(())
    }

    pub fn replace_histogram_points<I>(
        &mut self,
        id: SeriesId,
        points: I,
    ) -> Result<(), SeriesCollectionError>
    where
        I: IntoIterator<Item = crate::histogram::HistogramPoint>,
    {
        let series = self
            .series
            .iter_mut()
            .find_map(|entry| match entry {
                ChartSeries::Histogram(series) if series.id() == id => Some(series),
                _ => None,
            })
            .ok_or(SeriesCollectionError::UnknownSeriesId(id))?;
        series.replace_all(points)?;
        self.remove_whitespace_overlapping_data(id);
        self.rebuild_time_scale();
        Ok(())
    }

    pub fn upsert_point(
        &mut self,
        id: SeriesId,
        point: CandlestickPoint,
    ) -> Result<(), SeriesCollectionError> {
        self.upsert_candlestick_point(id, point)
    }

    pub fn upsert_candlestick_point(
        &mut self,
        id: SeriesId,
        point: CandlestickPoint,
    ) -> Result<(), SeriesCollectionError> {
        let timestamp_ms = point.timestamp_ms();
        let timestamp_exists = self
            .time_scale
            .timestamps()
            .binary_search(&timestamp_ms)
            .is_ok();
        let series = self
            .series
            .iter_mut()
            .find_map(|entry| match entry {
                ChartSeries::Candlestick(series) if series.id() == id => Some(series),
                _ => None,
            })
            .ok_or(SeriesCollectionError::UnknownSeriesId(id))?;
        series.upsert(point);
        self.remove_whitespace_overlapping_data(id);
        if !timestamp_exists {
            self.rebuild_time_scale();
        }
        Ok(())
    }

    pub fn upsert_histogram_point(
        &mut self,
        id: SeriesId,
        point: crate::histogram::HistogramPoint,
    ) -> Result<(), SeriesCollectionError> {
        let timestamp_ms = point.timestamp_ms();
        let timestamp_exists = self
            .time_scale
            .timestamps()
            .binary_search(&timestamp_ms)
            .is_ok();
        let series = self
            .series
            .iter_mut()
            .find_map(|entry| match entry {
                ChartSeries::Histogram(series) if series.id() == id => Some(series),
                _ => None,
            })
            .ok_or(SeriesCollectionError::UnknownSeriesId(id))?;
        series.upsert(point);
        self.remove_whitespace_overlapping_data(id);
        if !timestamp_exists {
            self.rebuild_time_scale();
        }
        Ok(())
    }

    pub fn update_last(
        &mut self,
        id: SeriesId,
        point: CandlestickPoint,
    ) -> Result<(), SeriesCollectionError> {
        self.update_last_candlestick_point(id, point)
    }

    pub fn update_last_candlestick_point(
        &mut self,
        id: SeriesId,
        point: CandlestickPoint,
    ) -> Result<(), SeriesCollectionError> {
        let timestamp_ms = point.timestamp_ms();
        let timestamp_exists = self
            .time_scale
            .timestamps()
            .binary_search(&timestamp_ms)
            .is_ok();
        let last_shared_timestamp = self.time_scale.timestamps().last().copied();
        let series = self
            .series
            .iter_mut()
            .find_map(|entry| match entry {
                ChartSeries::Candlestick(series) if series.id() == id => Some(series),
                _ => None,
            })
            .ok_or(SeriesCollectionError::UnknownSeriesId(id))?;
        series.update_last(point)?;
        self.remove_whitespace_overlapping_data(id);
        self.update_shared_time_scale(timestamp_ms, timestamp_exists, last_shared_timestamp);
        Ok(())
    }

    pub fn update_last_histogram_point(
        &mut self,
        id: SeriesId,
        point: crate::histogram::HistogramPoint,
    ) -> Result<(), SeriesCollectionError> {
        let timestamp_ms = point.timestamp_ms();
        let timestamp_exists = self
            .time_scale
            .timestamps()
            .binary_search(&timestamp_ms)
            .is_ok();
        let last_shared_timestamp = self.time_scale.timestamps().last().copied();
        let series = self
            .series
            .iter_mut()
            .find_map(|entry| match entry {
                ChartSeries::Histogram(series) if series.id() == id => Some(series),
                _ => None,
            })
            .ok_or(SeriesCollectionError::UnknownSeriesId(id))?;
        series.update_last(point)?;
        self.remove_whitespace_overlapping_data(id);
        self.update_shared_time_scale(timestamp_ms, timestamp_exists, last_shared_timestamp);
        Ok(())
    }

    fn update_shared_time_scale(
        &mut self,
        timestamp_ms: i64,
        timestamp_exists: bool,
        last_shared_timestamp: Option<i64>,
    ) {
        if timestamp_exists {
            return;
        }
        if last_shared_timestamp.is_none_or(|last| timestamp_ms > last) {
            self.time_scale.push(timestamp_ms);
        } else {
            self.rebuild_time_scale();
        }
    }

    fn remove_whitespace_overlapping_data(&mut self, id: SeriesId) {
        let data_timestamps = match self.series(id) {
            Some(ChartSeriesRef::Candlestick(series)) => series
                .points()
                .iter()
                .map(|point| point.timestamp_ms())
                .collect::<BTreeSet<_>>(),
            Some(ChartSeriesRef::Histogram(series)) => series
                .points()
                .iter()
                .map(|point| point.timestamp_ms())
                .collect::<BTreeSet<_>>(),
            None => return,
        };
        if let Some(whitespace) = self.whitespace_points.get_mut(&id) {
            whitespace.retain(|timestamp_ms| !data_timestamps.contains(timestamp_ms));
            if whitespace.is_empty() {
                self.whitespace_points.remove(&id);
            }
        }
    }
    fn rebuild_time_scale(&mut self) {
        self.time_scale.rebuild(
            self.series
                .iter()
                .flat_map(ChartSeries::timestamps)
                .chain(self.whitespace_points.values().flatten().copied()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::histogram::HistogramPoint;
    use crate::time_point::TimePoint;

    fn candle_point(timestamp_ms: i64, close: f64) -> CandlestickPoint {
        let time = TimePoint::new(timestamp_ms, timestamp_ms + 60_000, 60_000).unwrap();
        CandlestickPoint::new(time, close - 1.0, close + 1.0, close - 2.0, close).unwrap()
    }

    fn histogram_point(timestamp_ms: i64, value: f64) -> HistogramPoint {
        let time = TimePoint::new(timestamp_ms, timestamp_ms + 60_000, 60_000).unwrap();
        HistogramPoint::new(time, value).unwrap()
    }

    fn candlestick_series(id: u64, points: &[(i64, f64)]) -> CandlestickSeries {
        let mut series = CandlestickSeries::new(SeriesId::new(id));
        series
            .replace_all(
                points
                    .iter()
                    .map(|(timestamp, close)| candle_point(*timestamp, *close)),
            )
            .unwrap();
        series
    }

    fn histogram_series(id: u64, points: &[(i64, f64)]) -> HistogramSeries {
        let mut series = HistogramSeries::new(SeriesId::new(id));
        series
            .replace_all(
                points
                    .iter()
                    .map(|(timestamp, value)| histogram_point(*timestamp, *value)),
            )
            .unwrap();
        series
    }

    #[test]
    fn paired_replacement_replaces_both_series_and_rebuilds_shared_time_scale() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 10.0), (60_000, 11.0)]))
            .unwrap();
        collection
            .add_histogram_series(histogram_series(2, &[(0, 100.0), (60_000, 110.0)]))
            .unwrap();

        collection
            .replace_paired_points(
                SeriesId::new(1),
                [candle_point(120_000, 12.0), candle_point(180_000, 13.0)],
                SeriesId::new(2),
                [
                    histogram_point(120_000, 120.0),
                    histogram_point(180_000, 130.0),
                ],
            )
            .unwrap();

        assert_eq!(collection.time_scale().timestamps(), &[120_000, 180_000]);
        match collection.series(SeriesId::new(1)).unwrap() {
            ChartSeriesRef::Candlestick(series) => {
                assert_eq!(series.points().len(), 2);
                assert_eq!(series.points()[0].close(), 12.0);
            }
            ChartSeriesRef::Histogram(_) => panic!("unexpected series type"),
        }
        match collection.series(SeriesId::new(2)).unwrap() {
            ChartSeriesRef::Histogram(series) => {
                assert_eq!(series.points().len(), 2);
                assert_eq!(series.points()[0].value(), 120.0);
            }
            ChartSeriesRef::Candlestick(_) => panic!("unexpected series type"),
        }
    }

    #[test]
    fn paired_replacement_rejects_misaligned_timestamps_and_lengths_without_mutation() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 10.0)]))
            .unwrap();
        collection
            .add_histogram_series(histogram_series(2, &[(0, 100.0)]))
            .unwrap();
        let before = collection.clone();

        assert_eq!(
            collection.replace_paired_points(
                SeriesId::new(1),
                [candle_point(60_000, 11.0), candle_point(120_000, 12.0)],
                SeriesId::new(2),
                [
                    histogram_point(60_000, 110.0),
                    histogram_point(180_000, 130.0)
                ],
            ),
            Err(SeriesCollectionError::MismatchedPairedSeriesTimestamps {
                candlestick_timestamp_ms: Some(120_000),
                histogram_timestamp_ms: Some(180_000),
            })
        );
        assert_eq!(collection, before);

        assert_eq!(
            collection.replace_paired_points(
                SeriesId::new(1),
                [candle_point(60_000, 11.0), candle_point(120_000, 12.0)],
                SeriesId::new(2),
                [histogram_point(60_000, 110.0)],
            ),
            Err(SeriesCollectionError::MismatchedPairedSeriesTimestamps {
                candlestick_timestamp_ms: Some(120_000),
                histogram_timestamp_ms: None,
            })
        );
        assert_eq!(collection, before);
    }

    #[test]
    fn paired_replacement_is_atomic_when_histogram_contains_duplicate_timestamps() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 10.0)]))
            .unwrap();
        collection
            .add_histogram_series(histogram_series(2, &[(0, 100.0)]))
            .unwrap();
        let before = collection.clone();

        assert_eq!(
            collection.replace_paired_points(
                SeriesId::new(1),
                [candle_point(60_000, 11.0)],
                SeriesId::new(2),
                [
                    histogram_point(60_000, 110.0),
                    histogram_point(60_000, 120.0)
                ],
            ),
            Err(SeriesCollectionError::Series(
                SeriesError::DuplicateTimestamp(60_000)
            ))
        );
        assert_eq!(collection, before);
    }

    #[test]
    fn paired_replacement_rejects_wrong_series_types_without_mutation() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 10.0)]))
            .unwrap();
        collection
            .add_histogram_series(histogram_series(2, &[(0, 100.0)]))
            .unwrap();
        let before = collection.clone();

        assert_eq!(
            collection.replace_paired_points(
                SeriesId::new(1),
                [candle_point(60_000, 11.0)],
                SeriesId::new(1),
                [histogram_point(60_000, 110.0)],
            ),
            Err(SeriesCollectionError::UnknownSeriesId(SeriesId::new(1)))
        );
        assert_eq!(collection, before);
    }

    #[test]
    fn paired_upsert_updates_both_series_with_one_shared_timestamp() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 10.0)]))
            .unwrap();
        collection
            .add_histogram_series(histogram_series(2, &[(0, 100.0)]))
            .unwrap();

        collection
            .upsert_paired_points(
                SeriesId::new(1),
                candle_point(60_000, 11.0),
                SeriesId::new(2),
                histogram_point(60_000, 110.0),
            )
            .unwrap();

        assert_eq!(collection.time_scale().timestamps(), &[0, 60_000]);
        match collection.series(SeriesId::new(1)).unwrap() {
            ChartSeriesRef::Candlestick(series) => assert_eq!(series.points()[1].close(), 11.0),
            ChartSeriesRef::Histogram(_) => panic!("unexpected series type"),
        }
        match collection.series(SeriesId::new(2)).unwrap() {
            ChartSeriesRef::Histogram(series) => assert_eq!(series.points()[1].value(), 110.0),
            ChartSeriesRef::Candlestick(_) => panic!("unexpected series type"),
        }
    }

    #[test]
    fn paired_updates_reject_mismatched_timestamps_without_mutation() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 10.0)]))
            .unwrap();
        collection
            .add_histogram_series(histogram_series(2, &[(0, 100.0)]))
            .unwrap();
        let before = collection.clone();

        assert_eq!(
            collection.upsert_paired_points(
                SeriesId::new(1),
                candle_point(60_000, 11.0),
                SeriesId::new(2),
                histogram_point(120_000, 110.0),
            ),
            Err(SeriesCollectionError::MismatchedPointTimestamps {
                candlestick_timestamp_ms: 60_000,
                histogram_timestamp_ms: 120_000,
            })
        );
        assert_eq!(collection, before);
    }

    #[test]
    fn paired_realtime_update_is_atomic_when_either_series_rejects_order() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 10.0), (120_000, 12.0)]))
            .unwrap();
        collection
            .add_histogram_series(histogram_series(2, &[(0, 100.0), (240_000, 110.0)]))
            .unwrap();
        let before = collection.clone();

        assert_eq!(
            collection.update_last_paired_points(
                SeriesId::new(1),
                candle_point(180_000, 13.0),
                SeriesId::new(2),
                histogram_point(180_000, 120.0),
            ),
            Err(SeriesCollectionError::Series(
                SeriesError::OutOfOrderUpdate {
                    last_timestamp_ms: 240_000,
                    incoming_timestamp_ms: 180_000,
                }
            ))
        );
        assert_eq!(collection, before);
    }

    #[test]
    fn paired_realtime_update_appends_and_replaces_both_series() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 10.0)]))
            .unwrap();
        collection
            .add_histogram_series(histogram_series(2, &[(0, 100.0)]))
            .unwrap();

        collection
            .update_last_paired_points(
                SeriesId::new(1),
                candle_point(60_000, 11.0),
                SeriesId::new(2),
                histogram_point(60_000, 110.0),
            )
            .unwrap();
        collection
            .update_last_paired_points(
                SeriesId::new(1),
                candle_point(60_000, 12.0),
                SeriesId::new(2),
                histogram_point(60_000, 120.0),
            )
            .unwrap();

        assert_eq!(collection.time_scale().timestamps(), &[0, 60_000]);
        match collection.series(SeriesId::new(1)).unwrap() {
            ChartSeriesRef::Candlestick(series) => assert_eq!(series.points()[1].close(), 12.0),
            ChartSeriesRef::Histogram(_) => panic!("unexpected series type"),
        }
        match collection.series(SeriesId::new(2)).unwrap() {
            ChartSeriesRef::Histogram(series) => assert_eq!(series.points()[1].value(), 120.0),
            ChartSeriesRef::Candlestick(_) => panic!("unexpected series type"),
        }
    }

    #[test]
    fn clear_removes_all_series_and_shared_time_coordinates() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 10.0)]))
            .unwrap();
        collection
            .add_histogram_series(histogram_series(2, &[(60_000, 100.0)]))
            .unwrap();

        assert!(collection.clear());
        assert!(!collection.clear());
        assert!(collection.is_empty());
        assert!(collection.time_scale().is_empty());
    }

    #[test]
    fn shared_time_scale_is_the_sorted_union_of_all_candlestick_series() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 1.0), (120_000, 3.0)]))
            .unwrap();
        collection
            .add_series(candlestick_series(
                2,
                &[(60_000, 2.0), (120_000, 4.0), (180_000, 5.0)],
            ))
            .unwrap();

        assert_eq!(
            collection.time_scale().timestamps(),
            &[0, 60_000, 120_000, 180_000]
        );
        assert_eq!(collection.time_scale().logical_index(120_000), Some(2));
    }

    #[test]
    fn shared_time_scale_unions_candlestick_and_histogram_timestamps() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 1.0), (120_000, 3.0)]))
            .unwrap();
        collection
            .add_histogram_series(histogram_series(
                2,
                &[(60_000, 10.0), (120_000, 12.0), (180_000, 15.0)],
            ))
            .unwrap();

        assert_eq!(
            collection.time_scale().timestamps(),
            &[0, 60_000, 120_000, 180_000]
        );
        assert!(matches!(
            collection.series(SeriesId::new(1)),
            Some(ChartSeriesRef::Candlestick(_))
        ));
        assert!(matches!(
            collection.series(SeriesId::new(2)),
            Some(ChartSeriesRef::Histogram(_))
        ));
        assert_eq!(collection.iter().count(), 2);
    }

    #[test]
    fn duplicate_identity_is_rejected_across_different_series_types() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 1.0)]))
            .unwrap();

        assert_eq!(
            collection.add_histogram_series(histogram_series(1, &[(60_000, 2.0)])),
            Err(SeriesCollectionError::DuplicateSeriesId(SeriesId::new(1)))
        );
        assert_eq!(collection.len(), 1);
        assert_eq!(collection.time_scale().timestamps(), &[0]);
    }

    #[test]
    fn removing_either_series_type_rebuilds_the_shared_time_scale() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 1.0), (60_000, 2.0)]))
            .unwrap();
        collection
            .add_histogram_series(histogram_series(2, &[(60_000, 3.0), (120_000, 4.0)]))
            .unwrap();

        assert!(matches!(
            collection.remove_series(SeriesId::new(2)),
            Some(ChartSeries::Histogram(_))
        ));
        assert_eq!(collection.time_scale().timestamps(), &[0, 60_000]);

        assert!(matches!(
            collection.remove_series(SeriesId::new(1)),
            Some(ChartSeries::Candlestick(_))
        ));
        assert!(collection.time_scale().is_empty());
    }

    #[test]
    fn replacing_histogram_points_rebuilds_the_shared_time_scale() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 1.0)]))
            .unwrap();
        collection
            .add_histogram_series(histogram_series(2, &[(60_000, 2.0), (120_000, 3.0)]))
            .unwrap();

        collection
            .replace_histogram_points(SeriesId::new(2), [histogram_point(180_000, 4.0)])
            .unwrap();

        assert_eq!(collection.time_scale().timestamps(), &[0, 180_000]);
    }

    #[test]
    fn histogram_upsert_and_realtime_updates_keep_one_shared_time_scale() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 1.0), (60_000, 2.0)]))
            .unwrap();
        collection
            .add_histogram_series(histogram_series(2, &[(60_000, 3.0), (120_000, 4.0)]))
            .unwrap();

        collection
            .upsert_histogram_point(SeriesId::new(2), histogram_point(90_000, 3.5))
            .unwrap();
        assert_eq!(
            collection.time_scale().timestamps(),
            &[0, 60_000, 90_000, 120_000]
        );

        collection
            .update_last_histogram_point(SeriesId::new(2), histogram_point(180_000, 5.0))
            .unwrap();
        assert_eq!(
            collection.time_scale().timestamps(),
            &[0, 60_000, 90_000, 120_000, 180_000]
        );

        collection
            .update_last_candlestick_point(SeriesId::new(1), candle_point(180_000, 6.0))
            .unwrap();
        assert_eq!(
            collection.time_scale().timestamps(),
            &[0, 60_000, 90_000, 120_000, 180_000]
        );
    }

    #[test]
    fn updating_unknown_or_wrong_type_series_returns_an_error() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 1.0)]))
            .unwrap();

        assert_eq!(
            collection.upsert_histogram_point(SeriesId::new(1), histogram_point(60_000, 2.0)),
            Err(SeriesCollectionError::UnknownSeriesId(SeriesId::new(1)))
        );
        assert_eq!(
            collection.upsert_point(SeriesId::new(2), candle_point(60_000, 2.0)),
            Err(SeriesCollectionError::UnknownSeriesId(SeriesId::new(2)))
        );
        assert_eq!(collection.time_scale().timestamps(), &[0]);
    }

    #[test]
    fn existing_candlestick_collection_updates_remain_supported() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(candlestick_series(1, &[(0, 1.0)]))
            .unwrap();
        collection
            .add_series(candlestick_series(2, &[(60_000, 2.0)]))
            .unwrap();

        collection
            .upsert_point(SeriesId::new(1), candle_point(120_000, 3.0))
            .unwrap();
        assert_eq!(collection.time_scale().timestamps(), &[0, 60_000, 120_000]);

        collection
            .replace_series_points(SeriesId::new(1), [candle_point(180_000, 4.0)])
            .unwrap();
        assert_eq!(collection.time_scale().timestamps(), &[60_000, 180_000]);

        collection
            .update_last(SeriesId::new(2), candle_point(120_000, 5.0))
            .unwrap();
        assert_eq!(
            collection.time_scale().timestamps(),
            &[60_000, 120_000, 180_000]
        );
    }
}
