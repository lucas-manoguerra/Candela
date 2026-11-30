use crate::price_format::PriceFormat;
use crate::time_point::TimePoint;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SeriesId(u64);

impl SeriesId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn value(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandlestickPointError {
    NonFiniteValue,
    InvalidHighLow,
    OpenOutsideRange,
    CloseOutsideRange,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CandlestickPoint {
    time: TimePoint,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
}

impl CandlestickPoint {
    pub fn new(
        time: TimePoint,
        open: f64,
        high: f64,
        low: f64,
        close: f64,
    ) -> Result<Self, CandlestickPointError> {
        if !open.is_finite() || !high.is_finite() || !low.is_finite() || !close.is_finite() {
            return Err(CandlestickPointError::NonFiniteValue);
        }
        if low > high {
            return Err(CandlestickPointError::InvalidHighLow);
        }
        if open < low || open > high {
            return Err(CandlestickPointError::OpenOutsideRange);
        }
        if close < low || close > high {
            return Err(CandlestickPointError::CloseOutsideRange);
        }
        Ok(Self {
            time,
            open,
            high,
            low,
            close,
        })
    }

    pub const fn time(self) -> TimePoint {
        self.time
    }

    pub const fn timestamp_ms(self) -> i64 {
        self.time.open_time_ms()
    }

    pub const fn open(self) -> f64 {
        self.open
    }

    pub const fn high(self) -> f64 {
        self.high
    }

    pub const fn low(self) -> f64 {
        self.low
    }

    pub const fn close(self) -> f64 {
        self.close
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesError {
    DuplicateTimestamp(i64),
    OutOfOrderUpdate {
        last_timestamp_ms: i64,
        incoming_timestamp_ms: i64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct CandlestickSeries {
    id: SeriesId,
    points: Vec<CandlestickPoint>,
    price_format: PriceFormat,
}

impl CandlestickSeries {
    pub fn new(id: SeriesId) -> Self {
        Self {
            id,
            points: Vec::new(),
            price_format: PriceFormat::default(),
        }
    }

    pub const fn price_format(&self) -> PriceFormat {
        self.price_format
    }

    pub fn set_price_format(&mut self, price_format: PriceFormat) {
        self.price_format = price_format;
    }

    pub const fn id(&self) -> SeriesId {
        self.id
    }

    pub fn points(&self) -> &[CandlestickPoint] {
        &self.points
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn replace_all<I>(&mut self, points: I) -> Result<(), SeriesError>
    where
        I: IntoIterator<Item = CandlestickPoint>,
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

    pub fn upsert(&mut self, point: CandlestickPoint) {
        let timestamp_ms = point.timestamp_ms();
        match self
            .points
            .binary_search_by_key(&timestamp_ms, |existing| existing.timestamp_ms())
        {
            Ok(index) => self.points[index] = point,
            Err(index) => self.points.insert(index, point),
        }
    }

    pub fn update_last(&mut self, point: CandlestickPoint) -> Result<(), SeriesError> {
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

    fn point(timestamp_ms: i64, close: f64) -> CandlestickPoint {
        let time = TimePoint::new(timestamp_ms, timestamp_ms + 60_000, 60_000).unwrap();
        CandlestickPoint::new(time, close - 1.0, close + 1.0, close - 2.0, close).unwrap()
    }

    #[test]
    fn series_price_format_is_owned_and_mutable_per_series() {
        let mut series = CandlestickSeries::new(SeriesId::new(1));
        assert_eq!(series.price_format(), PriceFormat::default());
        let format = PriceFormat::new(
            crate::price_format::PriceFormatKind::Price,
            Some(4),
            0.0001,
            None,
        )
        .unwrap();
        series.set_price_format(format);
        assert_eq!(series.price_format(), format);
    }

    #[test]
    fn series_id_preserves_caller_identity() {
        let id = SeriesId::new(42);
        let series = CandlestickSeries::new(id);

        assert_eq!(series.id(), id);
        assert_eq!(series.id().value(), 42);
    }

    #[test]
    fn point_rejects_non_finite_values() {
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();

        assert_eq!(
            CandlestickPoint::new(time, f64::NAN, 2.0, 0.0, 1.0),
            Err(CandlestickPointError::NonFiniteValue)
        );
        assert_eq!(
            CandlestickPoint::new(time, 1.0, f64::INFINITY, 0.0, 1.0),
            Err(CandlestickPointError::NonFiniteValue)
        );
    }

    #[test]
    fn point_rejects_incoherent_ohlc_values() {
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();

        assert_eq!(
            CandlestickPoint::new(time, 1.0, 0.0, 2.0, 1.0),
            Err(CandlestickPointError::InvalidHighLow)
        );
        assert_eq!(
            CandlestickPoint::new(time, 5.0, 4.0, 1.0, 2.0),
            Err(CandlestickPointError::OpenOutsideRange)
        );
        assert_eq!(
            CandlestickPoint::new(time, 2.0, 4.0, 1.0, 0.0),
            Err(CandlestickPointError::CloseOutsideRange)
        );
    }

    #[test]
    fn replace_all_sorts_points_and_preserves_gaps() {
        let mut series = CandlestickSeries::new(SeriesId::new(1));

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
        assert_eq!(series.len(), 3);
    }

    #[test]
    fn replace_all_rejects_duplicates_without_mutating_existing_data() {
        let mut series = CandlestickSeries::new(SeriesId::new(1));
        series.replace_all([point(0, 1.0)]).unwrap();

        assert_eq!(
            series.replace_all([point(60_000, 2.0), point(60_000, 3.0)]),
            Err(SeriesError::DuplicateTimestamp(60_000))
        );
        assert_eq!(series.points(), &[point(0, 1.0)]);
    }

    #[test]
    fn upsert_replaces_existing_points_and_inserts_historical_points() {
        let mut series = CandlestickSeries::new(SeriesId::new(1));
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
        let mut series = CandlestickSeries::new(SeriesId::new(1));
        series.update_last(point(0, 1.0)).unwrap();
        series.update_last(point(60_000, 2.0)).unwrap();
        series.update_last(point(60_000, 3.0)).unwrap();

        assert_eq!(series.len(), 2);
        assert_eq!(series.points()[1], point(60_000, 3.0));
    }

    #[test]
    fn update_last_rejects_historical_timestamps_without_mutation() {
        let mut series = CandlestickSeries::new(SeriesId::new(1));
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
