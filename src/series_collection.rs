use crate::series::{CandlestickPoint, CandlestickSeries, SeriesError, SeriesId};
use crate::time_scale::TimeScale;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesCollectionError {
    DuplicateSeriesId(SeriesId),
    UnknownSeriesId(SeriesId),
    Series(SeriesError),
}

impl From<SeriesError> for SeriesCollectionError {
    fn from(error: SeriesError) -> Self {
        Self::Series(error)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeriesCollection {
    series: Vec<CandlestickSeries>,
    time_scale: TimeScale,
}

impl SeriesCollection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_series(&mut self, series: CandlestickSeries) -> Result<(), SeriesCollectionError> {
        if self
            .series
            .iter()
            .any(|existing| existing.id() == series.id())
        {
            return Err(SeriesCollectionError::DuplicateSeriesId(series.id()));
        }

        self.series.push(series);
        self.rebuild_time_scale();
        Ok(())
    }

    pub fn remove_series(&mut self, id: SeriesId) -> Option<CandlestickSeries> {
        let index = self.series.iter().position(|series| series.id() == id)?;
        let removed = self.series.remove(index);
        self.rebuild_time_scale();
        Some(removed)
    }

    pub fn series(&self, id: SeriesId) -> Option<&CandlestickSeries> {
        self.series.iter().find(|series| series.id() == id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &CandlestickSeries> {
        self.series.iter()
    }

    pub fn len(&self) -> usize {
        self.series.len()
    }

    pub fn is_empty(&self) -> bool {
        self.series.is_empty()
    }

    pub fn time_scale(&self) -> &TimeScale {
        &self.time_scale
    }

    pub fn replace_series_points<I>(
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
            .find(|series| series.id() == id)
            .ok_or(SeriesCollectionError::UnknownSeriesId(id))?;
        series.replace_all(points)?;
        self.rebuild_time_scale();
        Ok(())
    }

    pub fn upsert_point(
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
            .find(|series| series.id() == id)
            .ok_or(SeriesCollectionError::UnknownSeriesId(id))?;
        series.upsert(point);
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
            .find(|series| series.id() == id)
            .ok_or(SeriesCollectionError::UnknownSeriesId(id))?;
        series.update_last(point)?;
        if timestamp_exists {
            return Ok(());
        }
        if last_shared_timestamp.is_none_or(|last| timestamp_ms > last) {
            self.time_scale.push(timestamp_ms);
        } else {
            self.rebuild_time_scale();
        }
        Ok(())
    }

    fn rebuild_time_scale(&mut self) {
        self.time_scale.rebuild_from_series(
            self.series
                .iter()
                .map(|series| series.points().iter().map(|point| point.timestamp_ms())),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time_point::TimePoint;

    fn point(timestamp_ms: i64, close: f64) -> CandlestickPoint {
        let time = TimePoint::new(timestamp_ms, timestamp_ms + 60_000, 60_000).unwrap();
        CandlestickPoint::new(time, close - 1.0, close + 1.0, close - 2.0, close).unwrap()
    }

    fn series(id: u64, points: &[(i64, f64)]) -> CandlestickSeries {
        let mut series = CandlestickSeries::new(SeriesId::new(id));
        series
            .replace_all(
                points
                    .iter()
                    .map(|(timestamp, close)| point(*timestamp, *close)),
            )
            .unwrap();
        series
    }

    #[test]
    fn shared_time_scale_is_the_sorted_union_of_all_series_timestamps() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(series(1, &[(0, 1.0), (120_000, 3.0)]))
            .unwrap();
        collection
            .add_series(series(2, &[(60_000, 2.0), (120_000, 4.0), (180_000, 5.0)]))
            .unwrap();

        assert_eq!(
            collection.time_scale().timestamps(),
            &[0, 60_000, 120_000, 180_000]
        );
        assert_eq!(collection.time_scale().logical_index(120_000), Some(2));
    }

    #[test]
    fn duplicate_series_identity_is_rejected_without_mutation() {
        let mut collection = SeriesCollection::new();
        collection.add_series(series(1, &[(0, 1.0)])).unwrap();

        assert_eq!(
            collection.add_series(series(1, &[(60_000, 2.0)])),
            Err(SeriesCollectionError::DuplicateSeriesId(SeriesId::new(1)))
        );
        assert_eq!(collection.len(), 1);
        assert_eq!(collection.time_scale().timestamps(), &[0]);
    }

    #[test]
    fn removing_a_series_rebuilds_the_shared_time_scale() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(series(1, &[(0, 1.0), (60_000, 2.0)]))
            .unwrap();
        collection
            .add_series(series(2, &[(60_000, 3.0), (120_000, 4.0)]))
            .unwrap();

        let removed = collection.remove_series(SeriesId::new(1)).unwrap();

        assert_eq!(removed.id(), SeriesId::new(1));
        assert_eq!(collection.time_scale().timestamps(), &[60_000, 120_000]);
        assert_eq!(collection.len(), 1);
    }

    #[test]
    fn removing_unknown_series_does_not_change_the_collection() {
        let mut collection = SeriesCollection::new();
        collection.add_series(series(1, &[(0, 1.0)])).unwrap();

        assert!(collection.remove_series(SeriesId::new(2)).is_none());
        assert_eq!(collection.time_scale().timestamps(), &[0]);
    }

    #[test]
    fn point_updates_rebuild_shared_time_scale_across_series() {
        let mut collection = SeriesCollection::new();
        collection.add_series(series(1, &[(0, 1.0)])).unwrap();
        collection.add_series(series(2, &[(60_000, 2.0)])).unwrap();

        collection
            .upsert_point(SeriesId::new(1), point(120_000, 3.0))
            .unwrap();
        assert_eq!(collection.time_scale().timestamps(), &[0, 60_000, 120_000]);

        collection
            .replace_series_points(SeriesId::new(1), [point(180_000, 4.0)])
            .unwrap();
        assert_eq!(collection.time_scale().timestamps(), &[60_000, 180_000]);

        collection
            .update_last(SeriesId::new(2), point(120_000, 5.0))
            .unwrap();
        assert_eq!(
            collection.time_scale().timestamps(),
            &[60_000, 120_000, 180_000]
        );
    }

    #[test]
    fn realtime_append_extends_the_shared_scale_incrementally_and_deduplicates() {
        let mut collection = SeriesCollection::new();
        collection
            .add_series(series(1, &[(0, 1.0), (60_000, 2.0)]))
            .unwrap();
        collection
            .add_series(series(2, &[(60_000, 3.0), (120_000, 4.0)]))
            .unwrap();

        collection
            .update_last(SeriesId::new(1), point(180_000, 5.0))
            .unwrap();
        assert_eq!(
            collection.time_scale().timestamps(),
            &[0, 60_000, 120_000, 180_000]
        );

        collection
            .update_last(SeriesId::new(2), point(180_000, 6.0))
            .unwrap();
        assert_eq!(
            collection.time_scale().timestamps(),
            &[0, 60_000, 120_000, 180_000]
        );
    }

    #[test]
    fn unknown_series_updates_return_an_error_without_changing_the_scale() {
        let mut collection = SeriesCollection::new();
        collection.add_series(series(1, &[(0, 1.0)])).unwrap();

        assert_eq!(
            collection.upsert_point(SeriesId::new(2), point(60_000, 2.0)),
            Err(SeriesCollectionError::UnknownSeriesId(SeriesId::new(2)))
        );
        assert_eq!(collection.time_scale().timestamps(), &[0]);
    }
}
