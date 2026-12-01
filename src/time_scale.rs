//! Shared sorted time index and logical coordinate conversion.

use crate::series::CandlestickPoint;
use crate::time::TickMarkWeight;
use crate::time::fill_tick_mark_weights_milliseconds;
use crate::time::tick_mark_weight_between_milliseconds;
use crate::time_point::TimePoint;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
/// Shared sorted timestamp index used to convert between time and logical coordinates.
pub struct TimeScale {
    timestamps_ms: Vec<i64>,
    tick_mark_weights: Vec<TickMarkWeight>,
}

impl TimeScale {
    /// Creates an empty time scale.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the scale contents with sorted unique timestamps.
    pub fn rebuild<I>(&mut self, timestamps: I)
    where
        I: IntoIterator<Item = i64>,
    {
        self.timestamps_ms = timestamps.into_iter().collect();
        self.timestamps_ms.sort_unstable();
        self.timestamps_ms.dedup();

        self.tick_mark_weights = fill_tick_mark_weights_milliseconds(&self.timestamps_ms, 0);
    }

    /// Appends a strictly increasing timestamp and its corresponding tick weight.
    pub fn push(&mut self, timestamp_ms: i64) -> bool {
        if self
            .timestamps_ms
            .last()
            .is_some_and(|last_timestamp| timestamp_ms <= *last_timestamp)
        {
            return false;
        }
        if let Some(previous) = self.timestamps_ms.last().copied() {
            self.tick_mark_weights
                .push(tick_mark_weight_between_milliseconds(
                    previous,
                    timestamp_ms,
                ));
        } else {
            self.tick_mark_weights.push(TickMarkWeight::LessThanSecond);
        }
        self.timestamps_ms.push(timestamp_ms);
        true
    }

    /// Returns the number of unique timestamps in the scale.
    pub fn len(&self) -> usize {
        self.timestamps_ms.len()
    }

    /// Returns whether the scale contains no timestamps.
    pub fn is_empty(&self) -> bool {
        self.timestamps_ms.is_empty()
    }

    /// Returns the ordered unique UTC timestamps.
    pub fn timestamps(&self) -> &[i64] {
        &self.timestamps_ms
    }

    /// Returns the tick granularity weight aligned with each timestamp.
    pub fn tick_mark_weights(&self) -> &[TickMarkWeight] {
        &self.tick_mark_weights
    }

    /// Returns the exact integer index of a timestamp when it exists.
    pub fn logical_index(&self, timestamp_ms: i64) -> Option<usize> {
        self.timestamps_ms.binary_search(&timestamp_ms).ok()
    }

    /// Rebuilds the shared scale from timestamp iterators belonging to multiple series.
    pub fn rebuild_from_series<I, S>(&mut self, series: I)
    where
        I: IntoIterator<Item = S>,
        S: IntoIterator<Item = i64>,
    {
        self.rebuild(series.into_iter().flatten());
    }

    /// Maps a timestamp range to the logical indices of existing data points.
    pub fn time_range_to_logical_range(
        &self,
        start_time_ms: i64,
        end_time_ms: i64,
    ) -> Option<(f64, f64)> {
        let first = *self.timestamps_ms.first()?;
        let last = *self.timestamps_ms.last()?;
        if start_time_ms > end_time_ms || end_time_ms < first || start_time_ms > last {
            return None;
        }

        let clipped_start = start_time_ms.max(first);
        let clipped_end = end_time_ms.min(last);
        Some((
            self.time_to_logical_nearest(clipped_start)?,
            self.time_to_logical_nearest(clipped_end)?,
        ))
    }

    /// Maps timestamp endpoints to fractional logical coordinates by interpolation.
    pub fn interpolated_time_range_to_logical_range(
        &self,
        start_time_ms: i64,
        end_time_ms: i64,
    ) -> Option<(f64, f64)> {
        let first = *self.timestamps_ms.first()?;
        let last = *self.timestamps_ms.last()?;
        if start_time_ms > end_time_ms || end_time_ms < first || start_time_ms > last {
            return None;
        }

        let clipped_start = start_time_ms.max(first);
        let clipped_end = end_time_ms.min(last);
        Some((
            self.interpolate_time_to_logical(clipped_start)?,
            self.interpolate_time_to_logical(clipped_end)?,
        ))
    }

    /// Returns the inclusive index interval intersecting a timestamp range.
    pub fn indices_in_time_range(
        &self,
        start_time_ms: i64,
        end_time_ms: i64,
    ) -> Option<std::ops::RangeInclusive<usize>> {
        if self.timestamps_ms.is_empty() || start_time_ms > end_time_ms {
            return None;
        }

        let first = self
            .timestamps_ms
            .partition_point(|time| *time < start_time_ms);
        let after_last = self
            .timestamps_ms
            .partition_point(|time| *time <= end_time_ms);

        if first < after_last {
            Some(first..=after_last - 1)
        } else {
            None
        }
    }

    /// Maps fractional logical endpoints to interpolated UTC timestamps.
    pub fn interpolated_logical_range_to_time_range(
        &self,
        first_logical: f64,
        last_logical: f64,
    ) -> Option<(i64, i64)> {
        if !first_logical.is_finite() || !last_logical.is_finite() || first_logical > last_logical {
            return None;
        }

        Some((
            self.interpolate_logical_to_time(first_logical)?,
            self.interpolate_logical_to_time(last_logical)?,
        ))
    }

    /// Returns the exact logical index for a timestamp already present in the scale.
    pub fn time_to_logical(&self, timestamp_ms: i64) -> Option<f64> {
        self.logical_index(timestamp_ms).map(|index| index as f64)
    }

    /// Returns the nearest logical index, clamped to the available timestamp domain.
    pub fn time_to_logical_nearest(&self, timestamp_ms: i64) -> Option<f64> {
        let first = *self.timestamps_ms.first()?;
        let last = *self.timestamps_ms.last()?;
        if timestamp_ms <= first {
            return Some(0.0);
        }
        if timestamp_ms >= last {
            return Some((self.timestamps_ms.len() - 1) as f64);
        }
        let index = self
            .timestamps_ms
            .partition_point(|time| *time < timestamp_ms);
        Some(index as f64)
    }

    /// Maps a timestamp to a fractional logical index using adjacent scale points.
    pub fn interpolate_time_to_logical(&self, timestamp_ms: i64) -> Option<f64> {
        if self.timestamps_ms.is_empty() {
            return None;
        }

        match self.timestamps_ms.binary_search(&timestamp_ms) {
            Ok(index) => Some(index as f64),
            Err(0) => None,
            Err(index) if index >= self.timestamps_ms.len() => None,
            Err(right) => {
                let left = right - 1;
                let start = self.timestamps_ms[left] as i128;
                let end = self.timestamps_ms[right] as i128;
                let current = timestamp_ms as i128;
                let span = (end - start) as f64;
                if span <= 0.0 {
                    return Some(left as f64);
                }
                let fraction = (current - start) as f64 / span;
                Some(left as f64 + fraction)
            }
        }
    }

    /// Returns the exact timestamp at an integer logical index.
    pub fn logical_to_time_point(&self, logical_index: f64) -> Option<i64> {
        if !logical_index.is_finite()
            || logical_index.fract() != 0.0
            || logical_index < 0.0
            || logical_index >= self.timestamps_ms.len() as f64
        {
            return None;
        }
        Some(self.timestamps_ms[logical_index as usize])
    }

    /// Maps a fractional logical index to an interpolated UTC timestamp.
    pub fn interpolate_logical_to_time(&self, logical_index: f64) -> Option<i64> {
        if self.timestamps_ms.is_empty()
            || !logical_index.is_finite()
            || logical_index < 0.0
            || logical_index > (self.timestamps_ms.len() - 1) as f64
        {
            return None;
        }

        let left = logical_index.floor() as usize;
        let right = logical_index.ceil() as usize;
        if left == right {
            return Some(self.timestamps_ms[left]);
        }

        let fraction = logical_index - left as f64;
        let start = self.timestamps_ms[left] as i128;
        let end = self.timestamps_ms[right] as i128;
        let interpolated = start as f64 + (end - start) as f64 * fraction;
        if !interpolated.is_finite()
            || interpolated < i64::MIN as f64
            || interpolated > i64::MAX as f64
        {
            return None;
        }
        Some(interpolated.round() as i64)
    }

    /// Formats a timestamp using the default UTC time label representation.
    pub fn format_time_label(timestamp_ms: i64) -> String {
        let seconds = timestamp_ms.div_euclid(1_000);
        let days = seconds.div_euclid(86_400);
        let day_seconds = seconds.rem_euclid(86_400);
        let (_year, month, day) = civil_from_days(days);
        let hour = day_seconds / 3_600;
        let minute = (day_seconds % 3_600) / 60;
        format!("{day:02}/{month:02} {hour:02}:{minute:02} UTC")
    }

    /// Formats a timestamp according to tick spacing and the previous label.
    pub fn format_time_axis_label(
        timestamp_ms: i64,
        tick_interval_ms: i64,
        previous_timestamp_ms: Option<i64>,
    ) -> String {
        const DAY_MS: i64 = 86_400_000;
        const MONTH_MS: i64 = 28 * DAY_MS;
        const YEAR_MS: i64 = 365 * DAY_MS;

        let interval_ms = tick_interval_ms.max(1);
        let seconds = timestamp_ms.div_euclid(1_000);
        let days = seconds.div_euclid(86_400);
        let day_seconds = seconds.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);

        if interval_ms >= YEAR_MS {
            return format!("{year}");
        }
        if interval_ms >= MONTH_MS {
            return format!("{month:02}/{year}");
        }

        let previous_date = previous_timestamp_ms.map(|previous| {
            let previous_days = previous.div_euclid(DAY_MS);
            civil_from_days(previous_days)
        });
        let crossed_day = previous_timestamp_ms
            .is_some_and(|previous| previous.div_euclid(DAY_MS) != timestamp_ms.div_euclid(DAY_MS));
        let crossed_year = previous_date.is_some_and(|(previous_year, _, _)| previous_year != year);
        if interval_ms >= DAY_MS || crossed_day {
            return if crossed_year {
                format!("{day:02}/{month:02}/{year}")
            } else {
                format!("{day:02}/{month:02}")
            };
        }

        let hour = day_seconds / 3_600;
        let minute = (day_seconds % 3_600) / 60;
        format!("{hour:02}:{minute:02}")
    }

    /// Formats the opening and closing timestamps of a time interval.
    pub fn format_time_point(time_point: TimePoint) -> String {
        Self::format_time_label(time_point.open_time_ms())
    }

    /// Resolves a fractional logical index to a timestamp using candlestick observations.
    pub fn logical_time_timestamp_ms(
        points: &[CandlestickPoint],
        logical_index: f64,
    ) -> Option<i64> {
        if points.is_empty() || !logical_index.is_finite() {
            return None;
        }
        let bounded = logical_index.clamp(0.0, (points.len() - 1) as f64);
        let left_index = bounded.floor() as usize;
        let right_index = bounded.ceil() as usize;
        let left = points.get(left_index)?;
        if left_index == right_index {
            return Some(left.time().open_time_ms());
        }
        let right = points.get(right_index)?;
        let fraction = bounded - left_index as f64;
        let start = left.time().open_time_ms() as i128;
        let end = right.time().open_time_ms() as i128;
        let timestamp = (start as f64 + (end - start) as f64 * fraction).round();
        if !timestamp.is_finite() || timestamp < i64::MIN as f64 || timestamp > i64::MAX as f64 {
            return None;
        }
        Some(timestamp as i64)
    }

    /// Resolves a fractional logical index against the shared sorted time domain.
    ///
    /// Unlike [`Self::logical_time_timestamp_ms`], this accepts timestamps contributed by
    /// any series, so sparse secondary series participate in crosshair time labels.
    pub fn logical_timestamp_from_timestamps(
        timestamps: &[i64],
        logical_index: f64,
    ) -> Option<i64> {
        if timestamps.is_empty() || !logical_index.is_finite() {
            return None;
        }
        let bounded = logical_index.clamp(0.0, (timestamps.len() - 1) as f64);
        let left_index = bounded.floor() as usize;
        let right_index = bounded.ceil() as usize;
        let start = *timestamps.get(left_index)? as i128;
        if left_index == right_index {
            return Some(start as i64);
        }
        let end = *timestamps.get(right_index)? as i128;
        let fraction = bounded - left_index as f64;
        let timestamp = (start as f64 + (end - start) as f64 * fraction).round();
        if !timestamp.is_finite() || timestamp < i64::MIN as f64 || timestamp > i64::MAX as f64 {
            return None;
        }
        Some(timestamp as i64)
    }

    /// Formats a timestamp as a crosshair label without the UTC suffix.
    pub fn format_timestamp_label(timestamp_ms: i64) -> String {
        Self::format_time_label(timestamp_ms)
            .trim_end_matches(" UTC")
            .to_owned()
    }

    /// Formats the time label associated with a logical data index.
    pub fn format_logical_time_label(points: &[CandlestickPoint], logical_index: f64) -> String {
        Self::logical_time_timestamp_ms(points, logical_index)
            .map(|timestamp| {
                Self::format_time_label(timestamp)
                    .trim_end_matches(" UTC")
                    .to_owned()
            })
            .unwrap_or_default()
    }
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    if month <= 2 {
        year += 1;
    }
    (year, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scale() -> TimeScale {
        let mut scale = TimeScale::new();

        scale.rebuild([0, 60_000, 3_600_000, 3_660_000]);
        scale
    }

    #[test]
    fn time_axis_labels_include_year_when_crossing_calendar_year() {
        const DAY_MS: i64 = 86_400_000;
        let december_31 = 364 * DAY_MS;
        let january_1 = 365 * DAY_MS;

        assert_eq!(
            TimeScale::format_time_axis_label(january_1, DAY_MS, Some(december_31)),
            "01/01/1971"
        );
    }

    #[test]
    fn time_axis_labels_adapt_between_time_date_month_and_year() {
        const DAY_MS: i64 = 86_400_000;

        assert_eq!(TimeScale::format_time_axis_label(0, 60_000, None), "00:00");
        assert_eq!(
            TimeScale::format_time_axis_label(DAY_MS, 60_000, Some(0)),
            "02/01"
        );
        assert_eq!(
            TimeScale::format_time_axis_label(DAY_MS + 60_000, 60_000, Some(DAY_MS)),
            "00:01"
        );
        assert_eq!(TimeScale::format_time_axis_label(0, DAY_MS, None), "01/01");
        assert_eq!(
            TimeScale::format_time_axis_label(0, 30 * DAY_MS, None),
            "01/1970"
        );
        assert_eq!(
            TimeScale::format_time_axis_label(0, 365 * DAY_MS, None),
            "1970"
        );
    }

    #[test]
    fn rebuild_keeps_tick_weights_aligned_with_sorted_unique_timestamps() {
        let mut scale = TimeScale::new();
        let day = 1_721_001_600_000_i64;
        scale.rebuild([day + 86_400_000, day, day, day + 172_800_000]);
        assert_eq!(
            scale.timestamps(),
            &[day, day + 86_400_000, day + 172_800_000]
        );
        assert_eq!(
            scale.tick_mark_weights(),
            &[
                TickMarkWeight::Day,
                TickMarkWeight::Day,
                TickMarkWeight::Day
            ]
        );
    }

    #[test]
    fn push_appends_the_matching_tick_weight_and_rejects_invalid_order() {
        let mut scale = TimeScale::new();
        let day = 1_721_001_600_000_i64;
        assert!(scale.push(day));
        assert!(scale.push(day + 86_400_000));
        assert!(!scale.push(day + 86_400_000));
        assert_eq!(
            scale.tick_mark_weights(),
            &[TickMarkWeight::LessThanSecond, TickMarkWeight::Day]
        );
    }

    #[test]
    fn push_appends_only_strictly_increasing_timestamps() {
        let mut scale = TimeScale::new();
        assert!(scale.push(10));
        assert!(scale.push(20));
        assert!(!scale.push(20));
        assert!(!scale.push(15));
        assert_eq!(scale.timestamps(), &[10, 20]);
    }

    #[test]
    fn assigns_consecutive_logical_indices_and_deduplicates_times() {
        let mut scale = TimeScale::new();
        scale.rebuild([120, 0, 60, 60]);
        assert_eq!(scale.timestamps(), &[0, 60, 120]);
        assert_eq!(scale.logical_index(0), Some(0));
        assert_eq!(scale.logical_index(60), Some(1));
        assert_eq!(scale.logical_index(120), Some(2));
        assert_eq!(scale.len(), 3);
    }

    #[test]
    fn nearest_time_lookup_selects_the_next_point_and_clips_to_edges() {
        let scale = scale();
        assert_eq!(scale.time_to_logical_nearest(-1), Some(0.0));
        assert_eq!(scale.time_to_logical_nearest(1_830_000), Some(2.0));
        assert_eq!(scale.time_to_logical_nearest(3_660_001), Some(3.0));
        assert_eq!(TimeScale::new().time_to_logical_nearest(10), None);
    }

    #[test]
    fn exact_time_to_logical_rejects_timestamps_between_scale_points() {
        let scale = scale();
        assert_eq!(scale.time_to_logical(0), Some(0.0));
        assert_eq!(scale.time_to_logical(60_000), Some(1.0));
        assert_eq!(scale.time_to_logical(1_830_000), None);
        assert_eq!(scale.interpolate_time_to_logical(1_830_000), Some(1.5));
        assert_eq!(scale.time_to_logical(-1), None);
        assert_eq!(scale.time_to_logical(3_660_001), None);
    }

    #[test]
    fn interpolates_fractional_logical_positions_without_claiming_a_data_point() {
        let scale = scale();
        assert_eq!(scale.interpolate_logical_to_time(0.0), Some(0));
        assert_eq!(scale.interpolate_logical_to_time(1.5), Some(1_830_000));
        assert_eq!(scale.interpolate_logical_to_time(3.0), Some(3_660_000));
        assert_eq!(scale.interpolate_logical_to_time(4.0), None);
        assert_eq!(scale.interpolate_logical_to_time(f64::NAN), None);
    }

    #[test]
    fn shared_scale_merges_irregular_series_and_assigns_common_indices() {
        let mut scale = TimeScale::new();
        scale.rebuild_from_series([vec![10, 20, 30], vec![15, 30, 45, 60], vec![20, 40]]);

        assert_eq!(scale.timestamps(), &[10, 15, 20, 30, 40, 45, 60]);
        assert_eq!(scale.logical_index(20), Some(2));
        assert_eq!(scale.logical_index(45), Some(5));
        assert_eq!(scale.logical_index(25), None);
    }

    #[test]
    fn temporal_ranges_snap_to_existing_points_and_keep_interpolation_explicit() {
        let mut scale = TimeScale::new();
        scale.rebuild([10, 15, 20, 30, 45, 60]);

        let (first, last) = scale.time_range_to_logical_range(16, 46).unwrap();
        assert_eq!((first, last), (2.0, 5.0));
        let (interpolated_first, interpolated_last) = scale
            .interpolated_time_range_to_logical_range(16, 46)
            .unwrap();
        assert!((interpolated_first - 1.2).abs() < 1e-12);
        assert!((interpolated_last - (4.0 + 1.0 / 15.0)).abs() < 1e-12);
        assert_eq!(scale.indices_in_time_range(16, 46), Some(2..=4));
        assert_eq!(scale.time_range_to_logical_range(-10, 15), Some((0.0, 1.0)));
        assert_eq!(scale.indices_in_time_range(31, 44), None);
        assert_eq!(scale.indices_in_time_range(-10, 5), None);
        assert_eq!(scale.indices_in_time_range(61, 90), None);
        assert_eq!(scale.indices_in_time_range(10, 10), Some(0..=0));
        assert_eq!(scale.time_range_to_logical_range(61, 90), None);
        assert_eq!(scale.time_range_to_logical_range(30, 20), None);
    }

    #[test]
    fn logical_ranges_round_trip_to_irregular_timestamps() {
        let scale = scale();
        assert_eq!(
            scale.interpolated_logical_range_to_time_range(0.5, 2.5),
            Some((30_000, 3_630_000))
        );
        assert_eq!(
            scale.interpolated_logical_range_to_time_range(2.5, 1.5),
            None
        );
        assert_eq!(
            scale.interpolated_logical_range_to_time_range(f64::NAN, 1.0),
            None
        );
    }

    #[test]
    fn shared_timestamp_lookup_resolves_sparse_series_and_fractional_positions() {
        let timestamps = [10_i64, 20, 50, 90];
        assert_eq!(
            TimeScale::logical_timestamp_from_timestamps(&timestamps, 2.0),
            Some(50)
        );
        assert_eq!(
            TimeScale::logical_timestamp_from_timestamps(&timestamps, 1.5),
            Some(35)
        );
        assert_eq!(
            TimeScale::logical_timestamp_from_timestamps(&timestamps, -1.0),
            Some(10)
        );
        assert_eq!(
            TimeScale::logical_timestamp_from_timestamps(&timestamps, 8.0),
            Some(90)
        );
        assert_eq!(TimeScale::logical_timestamp_from_timestamps(&[], 0.0), None);
        assert_eq!(
            TimeScale::logical_timestamp_from_timestamps(&timestamps, f64::NAN),
            None
        );
    }

    #[test]
    fn formats_epoch_and_negative_timestamps_as_utc() {
        assert_eq!(TimeScale::format_time_label(0), "01/01 00:00 UTC");
        assert_eq!(TimeScale::format_time_label(86_400_000), "02/01 00:00 UTC");
        assert_eq!(TimeScale::format_time_label(-1), "31/12 23:59 UTC");
    }
    proptest::proptest! {
        #[test]
        fn exact_timestamps_round_trip_to_consecutive_logical_indices(
            mut timestamps in proptest::collection::vec(-10_000_000i64..10_000_000i64, 1..100)
        ) {
            timestamps.sort_unstable();
            timestamps.dedup();
            let mut scale = TimeScale::new();
            scale.rebuild(timestamps.clone());

            for (expected_index, timestamp) in timestamps.iter().enumerate() {
                proptest::prop_assert_eq!(
                    scale.time_to_logical(*timestamp),
                    Some(expected_index as f64)
                );
                proptest::prop_assert_eq!(
                    scale.logical_to_time_point(expected_index as f64),
                    Some(*timestamp)
                );
            }
        }
    }
}
