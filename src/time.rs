//! UTC timestamps, business-day values, and horizontal scale behavior contracts.

use std::fmt;
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
/// A UTC timestamp stored as signed Unix milliseconds or seconds, depending on its constructor.
pub struct UtcTimestamp(i64);
impl UtcTimestamp {
    /// Creates a timestamp from Unix seconds.
    pub const fn from_seconds(seconds: i64) -> Self {
        Self(seconds)
    }
    /// Returns this timestamp as Unix seconds.
    pub const fn as_seconds(self) -> i64 {
        self.0
    }
    /// Creates a timestamp from Unix milliseconds.
    pub const fn from_milliseconds(milliseconds: i64) -> Self {
        Self(milliseconds.div_euclid(1_000))
    }
    /// Returns the timestamp in Unix milliseconds when representable.
    pub const fn as_milliseconds(self) -> Option<i64> {
        self.0.checked_mul(1_000)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
/// A calendar date without a time zone or intraday time component.
#[allow(missing_docs)]
pub struct BusinessDay {
    year: u16,
    month: u8,
    day: u8,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Validation failures for a calendar business day.
#[allow(missing_docs)]
pub enum BusinessDayError {
    YearOutOfRange,
    MonthOutOfRange,
    DayOutOfRange,
}
impl fmt::Display for BusinessDayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::YearOutOfRange => f.write_str("year must be in 1..=9999"),
            Self::MonthOutOfRange => f.write_str("month must be in 1..=12"),
            Self::DayOutOfRange => f.write_str("day is invalid for the selected month"),
        }
    }
}
impl std::error::Error for BusinessDayError {}
impl BusinessDay {
    /// Creates a validated calendar day and rejects invalid month or day values.
    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, BusinessDayError> {
        if !(1..=9999).contains(&year) {
            return Err(BusinessDayError::YearOutOfRange);
        }
        if !(1..=12).contains(&month) {
            return Err(BusinessDayError::MonthOutOfRange);
        }
        let max_day = match month {
            4 | 6 | 9 | 11 => 30,
            2 if Self::is_leap_year(year) => 29,
            2 => 28,
            _ => 31,
        };
        if day == 0 || day > max_day {
            return Err(BusinessDayError::DayOutOfRange);
        }
        Ok(Self { year, month, day })
    }
    /// Returns the four-digit calendar year.
    pub const fn year(self) -> u16 {
        self.year
    }
    /// Returns the one-based calendar month.
    pub const fn month(self) -> u8 {
        self.month
    }
    /// Returns the one-based day of the month.
    pub const fn day(self) -> u8 {
        self.day
    }
    /// Returns whether the supplied year follows the Gregorian leap-year rule.
    pub const fn is_leap_year(year: u16) -> bool {
        year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
    }
    /// Returns midnight at the start of this day in UTC milliseconds.
    pub fn midnight_utc_ms(self) -> i64 {
        days_from_civil(self.year as i64, self.month as i64, self.day as i64) * 86_400_000
    }
    /// Parses a calendar date in ISO 8601 year-month-day form.
    pub fn parse_iso(value: &str) -> Result<Self, BusinessDayError> {
        let bytes = value.as_bytes();
        if bytes.len() != 10
            || bytes[4] != b'-'
            || bytes[7] != b'-'
            || !bytes
                .iter()
                .enumerate()
                .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
        {
            return Err(BusinessDayError::DayOutOfRange);
        }
        let year = value[0..4]
            .parse()
            .map_err(|_| BusinessDayError::YearOutOfRange)?;
        let month = value[5..7]
            .parse()
            .map_err(|_| BusinessDayError::MonthOutOfRange)?;
        let day = value[8..10]
            .parse()
            .map_err(|_| BusinessDayError::DayOutOfRange)?;
        Self::new(year, month, day)
    }
}
impl fmt::Display for BusinessDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
/// A chart time represented either as a UTC timestamp or a calendar business day.
#[allow(missing_docs)]
pub enum ChartTime {
    UtcTimestamp(UtcTimestamp),
    BusinessDay(BusinessDay),
}
impl ChartTime {
    /// Creates chart time from a Unix timestamp in seconds.
    pub const fn timestamp(seconds: i64) -> Self {
        Self::UtcTimestamp(UtcTimestamp::from_seconds(seconds))
    }
    /// Creates chart time from a validated calendar business day.
    pub const fn business_day(day: BusinessDay) -> Self {
        Self::BusinessDay(day)
    }
    /// Returns the normalized UTC millisecond timestamp when the time has one.
    pub fn normalized_utc_ms(self) -> Option<i64> {
        match self {
            Self::UtcTimestamp(value) => value.as_milliseconds(),
            Self::BusinessDay(value) => Some(value.midnight_utc_ms()),
        }
    }
}
/// Strategy contract that maps application time values to an ordered horizontal-scale key.
#[allow(missing_docs)]
pub trait HorizontalScaleBehavior: Send + Sync {
    /// Application time value accepted by this scale behavior.
    type Time: Clone + Send + Sync;
    /// Ordered key used to merge and index application time values.
    type Key: Clone + Ord + Send + Sync;
    /// Converts an application time value into its ordered scale key.
    fn key(&self, time: &Self::Time) -> Result<Self::Key, String>;
}
#[derive(Debug, Clone, Copy, Default)]
/// Default horizontal scale behavior for UTC millisecond timestamps.
pub struct UtcTimeScaleBehavior;
impl HorizontalScaleBehavior for UtcTimeScaleBehavior {
    type Time = ChartTime;
    type Key = i64;
    fn key(&self, time: &Self::Time) -> Result<Self::Key, String> {
        time.normalized_utc_ms()
            .ok_or_else(|| "UTC timestamp overflows millisecond range".to_owned())
    }
}
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let adjusted_month = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * adjusted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_gregorian_dates_and_leap_years() {
        assert!(BusinessDay::new(2000, 2, 29).is_ok());
        assert!(BusinessDay::new(2024, 2, 29).is_ok());
        assert_eq!(
            BusinessDay::new(1900, 2, 29),
            Err(BusinessDayError::DayOutOfRange)
        );
        assert_eq!(
            BusinessDay::new(2023, 2, 29),
            Err(BusinessDayError::DayOutOfRange)
        );
        assert!(BusinessDay::new(2024, 4, 30).is_ok());
        assert_eq!(
            BusinessDay::new(2024, 4, 31),
            Err(BusinessDayError::DayOutOfRange)
        );
    }
    #[test]
    fn parses_and_formats_iso_dates_without_local_timezone() {
        let day = BusinessDay::parse_iso("1970-01-01").unwrap();
        assert_eq!(day.to_string(), "1970-01-01");
        assert_eq!(day.midnight_utc_ms(), 0);
        assert!(BusinessDay::parse_iso("2024-2-01").is_err());
        assert!(BusinessDay::parse_iso("2024-13-01").is_err());
    }
    #[test]
    fn converts_dates_across_epoch_and_leap_day() {
        assert_eq!(
            BusinessDay::new(1969, 12, 31).unwrap().midnight_utc_ms(),
            -86_400_000
        );
        assert_eq!(
            BusinessDay::new(2000, 2, 29).unwrap().midnight_utc_ms(),
            951_782_400_000
        );
    }
    #[test]
    fn utc_timestamp_keeps_seconds_as_the_public_unit() {
        let timestamp = UtcTimestamp::from_seconds(1_700_000_000);
        assert_eq!(timestamp.as_seconds(), 1_700_000_000);
        assert_eq!(timestamp.as_milliseconds(), Some(1_700_000_000_000));
        assert_eq!(UtcTimestamp::from_milliseconds(-1).as_seconds(), -1);
    }
    #[test]
    fn default_behavior_normalizes_both_public_time_forms_to_utc_ms() {
        let behavior = UtcTimeScaleBehavior;
        let timestamp = ChartTime::timestamp(86_400);
        let date = ChartTime::business_day(BusinessDay::new(1970, 1, 2).unwrap());
        assert_eq!(behavior.key(&timestamp).unwrap(), 86_400_000);
        assert_eq!(behavior.key(&date).unwrap(), 86_400_000);
    }
    #[test]
    fn custom_behavior_can_use_a_non_timestamp_domain() {
        struct IntegerScale;
        impl HorizontalScaleBehavior for IntegerScale {
            type Time = u32;
            type Key = u32;
            fn key(&self, time: &u32) -> Result<u32, String> {
                Ok(*time)
            }
        }
        assert_eq!(IntegerScale.key(&42).unwrap(), 42);
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
/// Ordered time-axis tick granularity used to select date and time labels.
#[allow(missing_docs)]
pub enum TickMarkWeight {
    LessThanSecond = 0,
    Second = 10,
    Minute1 = 20,
    Minute5 = 21,
    Minute30 = 22,
    Hour1 = 30,
    Hour3 = 31,
    Hour6 = 32,
    Hour12 = 33,
    Day = 50,
    Month = 60,
    Year = 70,
}
impl TickMarkWeight {
    /// Returns the coarsest tick weight in a non-empty set.
    pub fn max_for_marks(weights: &[Self]) -> Option<Self> {
        let mut max = *weights.iter().max()?;
        if max > Self::Hour1 && max < Self::Day {
            max = Self::Hour1;
        }
        Some(max)
    }
}
/// Classifies the calendar/time difference between adjacent UTC timestamps.
pub fn tick_mark_weight_between(previous: UtcTimestamp, current: UtcTimestamp) -> TickMarkWeight {
    tick_mark_weight_between_milliseconds(
        previous.as_seconds().saturating_mul(1_000),
        current.as_seconds().saturating_mul(1_000),
    )
}

pub(crate) fn tick_mark_weight_between_milliseconds(
    previous_ms: i64,
    current_ms: i64,
) -> TickMarkWeight {
    let (py, pm, pd) = civil_from_days(previous_ms.div_euclid(86_400_000));
    let (cy, cm, cd) = civil_from_days(current_ms.div_euclid(86_400_000));
    if cy != py {
        return TickMarkWeight::Year;
    }
    if cm != pm {
        return TickMarkWeight::Month;
    }
    if cd != pd {
        return TickMarkWeight::Day;
    }
    const DIVISORS: [(i64, TickMarkWeight); 8] = [
        (1_000, TickMarkWeight::Second),
        (60_000, TickMarkWeight::Minute1),
        (300_000, TickMarkWeight::Minute5),
        (1_800_000, TickMarkWeight::Minute30),
        (3_600_000, TickMarkWeight::Hour1),
        (10_800_000, TickMarkWeight::Hour3),
        (21_600_000, TickMarkWeight::Hour6),
        (43_200_000, TickMarkWeight::Hour12),
    ];
    for (divisor, weight) in DIVISORS.iter().rev() {
        if previous_ms.div_euclid(*divisor) != current_ms.div_euclid(*divisor) {
            return *weight;
        }
    }
    TickMarkWeight::LessThanSecond
}
/// Computes tick granularity weights for an ordered timestamp slice.
pub fn fill_tick_mark_weights(times: &[UtcTimestamp], start_index: usize) -> Vec<TickMarkWeight> {
    let mut weights = vec![TickMarkWeight::LessThanSecond; times.len()];
    if times.is_empty() || start_index >= times.len() {
        return weights;
    }
    let mut total_time_diff = 0_i128;
    for index in start_index..times.len() {
        if index > 0 {
            weights[index] = tick_mark_weight_between(times[index - 1], times[index]);
            total_time_diff +=
                times[index].as_seconds() as i128 - times[index - 1].as_seconds() as i128;
        }
    }
    if start_index == 0 && times.len() > 1 {
        let intervals = (times.len() - 1) as i128;
        let average = total_time_diff.div_euclid(intervals)
            + i128::from(total_time_diff.rem_euclid(intervals) != 0);
        let prior_seconds = (times[0].as_seconds() as i128 - average)
            .clamp(i64::MIN as i128, i64::MAX as i128) as i64;
        weights[0] = tick_mark_weight_between(UtcTimestamp::from_seconds(prior_seconds), times[0]);
    }
    weights
}
pub(crate) fn fill_tick_mark_weights_milliseconds(
    times: &[i64],
    start_index: usize,
) -> Vec<TickMarkWeight> {
    let mut weights = vec![TickMarkWeight::LessThanSecond; times.len()];
    if times.is_empty() || start_index >= times.len() {
        return weights;
    }
    let mut total_time_diff = 0_i128;
    for index in start_index..times.len() {
        if index > 0 {
            weights[index] = tick_mark_weight_between_milliseconds(times[index - 1], times[index]);
            total_time_diff += times[index] as i128 - times[index - 1] as i128;
        }
    }
    if start_index == 0 && times.len() > 1 {
        let intervals = (times.len() - 1) as i128;
        let average = total_time_diff.div_euclid(intervals)
            + i128::from(total_time_diff.rem_euclid(intervals) != 0);
        let prior = (times[0] as i128 - average).clamp(i64::MIN as i128, i64::MAX as i128) as i64;
        weights[0] = tick_mark_weight_between_milliseconds(prior, times[0]);
    }
    weights
}
pub(crate) fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    (year + i64::from(month <= 2), month, day)
}
#[cfg(test)]
mod tick_weight_tests {
    use super::*;
    fn ts(v: i64) -> UtcTimestamp {
        UtcTimestamp::from_seconds(v)
    }
    #[test]
    fn detects_calendar_boundaries() {
        assert_eq!(
            tick_mark_weight_between(ts(1_721_001_600 - 1), ts(1_721_001_600)),
            TickMarkWeight::Day
        );
        assert_eq!(
            tick_mark_weight_between(ts(1_721_001_600), ts(1_722_470_400)),
            TickMarkWeight::Month
        );
        assert_eq!(
            tick_mark_weight_between(ts(1_721_001_600), ts(1_735_689_600)),
            TickMarkWeight::Year
        );
    }
    #[test]
    fn detects_intraday_divisors() {
        let b = 1_704_067_200_i64;
        assert_eq!(
            tick_mark_weight_between(ts(b), ts(b + 1)),
            TickMarkWeight::Second
        );
        assert_eq!(
            tick_mark_weight_between(ts(b + 59), ts(b + 60)),
            TickMarkWeight::Minute1
        );
        assert_eq!(
            tick_mark_weight_between(ts(b + 4 * 60), ts(b + 5 * 60)),
            TickMarkWeight::Minute5
        );
        assert_eq!(
            tick_mark_weight_between(ts(b + 29 * 60), ts(b + 30 * 60)),
            TickMarkWeight::Minute30
        );
        assert_eq!(
            tick_mark_weight_between(ts(b + 59 * 60), ts(b + 60 * 60)),
            TickMarkWeight::Hour1
        );
        assert_eq!(
            tick_mark_weight_between(ts(b + 2 * 3600), ts(b + 3 * 3600)),
            TickMarkWeight::Hour3
        );
        assert_eq!(
            tick_mark_weight_between(ts(b + 5 * 3600), ts(b + 6 * 3600)),
            TickMarkWeight::Hour6
        );
        assert_eq!(
            tick_mark_weight_between(ts(b + 11 * 3600), ts(b + 12 * 3600)),
            TickMarkWeight::Hour12
        );
    }
    #[test]
    fn guesses_first_weight_from_average_spacing() {
        let base = 1_721_001_600_i64;
        let weights = fill_tick_mark_weights(&[ts(base), ts(base + 86_400), ts(base + 172_800)], 0);
        assert_eq!(weights, vec![TickMarkWeight::Day; 3]);
    }
    #[test]
    fn partial_recalculation_only_changes_suffix() {
        let weights = fill_tick_mark_weights(&[ts(1), ts(60), ts(120)], 1);
        assert_eq!(weights[0], TickMarkWeight::LessThanSecond);
        assert_eq!(weights[1], TickMarkWeight::Minute1);
        assert_eq!(weights[2], TickMarkWeight::Minute1);
    }
    #[test]
    fn maximum_weight_applies_intraday_rule() {
        assert_eq!(
            TickMarkWeight::max_for_marks(&[TickMarkWeight::Hour1, TickMarkWeight::Hour6]),
            Some(TickMarkWeight::Hour1)
        );
        assert_eq!(
            TickMarkWeight::max_for_marks(&[TickMarkWeight::Day, TickMarkWeight::Month]),
            Some(TickMarkWeight::Month)
        );
        assert_eq!(TickMarkWeight::max_for_marks(&[]), None);
    }
}
