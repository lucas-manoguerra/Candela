//! Validated ranges over the chart time scale logical index domain.

use crate::time_scale::TimeScale;

#[derive(Debug, Clone, Copy, PartialEq)]
/// A finite, ordered range in the chart time scale logical-index domain.
pub struct LogicalRange {
    from: f64,
    to: f64,
}

impl LogicalRange {
    /// Creates a finite logical range when the start does not exceed the end.
    pub fn new(from: f64, to: f64) -> Option<Self> {
        if !from.is_finite() || !to.is_finite() || from > to {
            return None;
        }
        Some(Self { from, to })
    }

    /// Returns the first logical coordinate in the range.
    pub fn from(&self) -> f64 {
        self.from
    }

    /// Returns the final logical coordinate in the range.
    pub fn to(&self) -> f64 {
        self.to
    }

    /// Returns the distance between the range endpoints.
    pub fn length(&self) -> f64 {
        self.to - self.from
    }

    /// Returns whether a logical coordinate lies inside this range.
    pub fn contains(&self, logical_index: f64) -> bool {
        logical_index.is_finite() && (self.from..=self.to).contains(&logical_index)
    }

    /// Clips the range to the available logical data domain.
    pub fn intersection_with_data(&self, data_len: usize) -> Option<Self> {
        if data_len == 0 {
            return None;
        }
        let last = data_len.saturating_sub(1) as f64;
        Self::new(self.from.max(0.0), self.to.min(last)).filter(|range| range.from <= range.to)
    }

    /// Returns the inclusive data indices touched by this fractional range.
    pub fn visible_indices(&self, data_len: usize) -> Option<std::ops::RangeInclusive<usize>> {
        let intersection = self.intersection_with_data(data_len)?;
        let first = intersection.from.ceil() as usize;
        let last = intersection.to.floor() as usize;
        (first <= last).then_some(first..=last)
    }

    /// Returns only data indices fully contained by the range.
    pub fn strict_indices(&self, data_len: usize) -> Option<std::ops::RangeInclusive<usize>> {
        let intersection = self.intersection_with_data(data_len)?;
        let first = intersection.from.floor() as usize;
        let last = intersection.to.ceil() as usize;
        (first <= last).then_some(first..=last)
    }

    /// Converts the range to timestamps without extrapolating beyond data points.
    pub fn to_strict_time_range(&self, time_scale: &TimeScale) -> Option<(i64, i64)> {
        let indices = self.strict_indices(time_scale.len())?;
        Some((
            time_scale.logical_to_time_point(*indices.start() as f64)?,
            time_scale.logical_to_time_point(*indices.end() as f64)?,
        ))
    }

    /// Converts fractional endpoints to timestamps using logical interpolation.
    pub fn to_interpolated_time_range(&self, time_scale: &TimeScale) -> Option<(i64, i64)> {
        let intersection = self.intersection_with_data(time_scale.len())?;
        time_scale.interpolated_logical_range_to_time_range(intersection.from, intersection.to)
    }

    /// Builds a logical range from timestamp endpoints on the supplied time scale.
    pub fn from_time_range(
        time_scale: &TimeScale,
        start_time_ms: i64,
        end_time_ms: i64,
    ) -> Option<Self> {
        let (from, to) = time_scale.time_range_to_logical_range(start_time_ms, end_time_ms)?;
        Self::new(from, to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time_scale() -> TimeScale {
        let mut scale = TimeScale::new();
        scale.rebuild([0, 60_000, 3_600_000, 3_660_000]);
        scale
    }

    #[test]
    fn accepts_fractional_and_out_of_data_ranges() {
        let range = LogicalRange::new(-2.5, 8.25).unwrap();
        assert_eq!(range.from(), -2.5);
        assert_eq!(range.to(), 8.25);
        assert_eq!(range.length(), 10.75);
        assert!(range.contains(-1.0));
        assert!(!range.contains(f64::NAN));
    }

    #[test]
    fn rejects_non_finite_or_reversed_ranges() {
        for (from, to) in [
            (f64::NAN, 1.0),
            (0.0, f64::INFINITY),
            (f64::NEG_INFINITY, 1.0),
            (2.0, 1.0),
        ] {
            assert!(LogicalRange::new(from, to).is_none());
        }
    }

    #[test]
    fn intersects_visible_range_with_real_data_without_extrapolation() {
        let range = LogicalRange::new(-2.5, 2.5).unwrap();
        assert_eq!(
            range.intersection_with_data(4),
            Some(LogicalRange::new(0.0, 2.5).unwrap())
        );
        assert_eq!(
            range.to_interpolated_time_range(&time_scale()),
            Some((0, 3_630_000))
        );
        assert_eq!(
            range.to_strict_time_range(&time_scale()),
            Some((0, 3_660_000))
        );
        assert_eq!(
            LogicalRange::new(4.0, 8.0)
                .unwrap()
                .to_interpolated_time_range(&time_scale()),
            None
        );
    }

    #[test]
    fn visible_and_strict_indices_follow_distinct_rounding_contracts() {
        assert_eq!(
            LogicalRange::new(-1.5, 2.8).unwrap().visible_indices(4),
            Some(0..=2)
        );
        assert_eq!(
            LogicalRange::new(1.2, 1.8).unwrap().visible_indices(4),
            None
        );
        assert_eq!(
            LogicalRange::new(0.0, 1.0).unwrap().visible_indices(0),
            None
        );
        assert_eq!(
            LogicalRange::new(-1.5, 2.8).unwrap().strict_indices(4),
            Some(0..=3)
        );
        assert_eq!(
            LogicalRange::new(1.2, 1.8).unwrap().strict_indices(4),
            Some(1..=2)
        );
    }

    #[test]
    fn time_ranges_snap_to_nearest_existing_logical_points() {
        let scale = time_scale();
        let range = LogicalRange::from_time_range(&scale, 30_000, 1_830_000).unwrap();
        assert_eq!((range.from(), range.to()), (1.0, 2.0));
    }

    #[test]
    fn one_point_scale_supports_only_its_single_logical_position() {
        let mut scale = TimeScale::new();
        scale.rebuild([42]);
        let range = LogicalRange::new(-1.0, 1.0).unwrap();
        assert_eq!(range.to_interpolated_time_range(&scale), Some((42, 42)));
        assert_eq!(range.visible_indices(1), Some(0..=0));
    }
}
