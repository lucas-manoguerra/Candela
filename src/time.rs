use std::fmt;
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UtcTimestamp(i64);
impl UtcTimestamp {
    pub const fn from_seconds(seconds: i64) -> Self {
        Self(seconds)
    }
    pub const fn as_seconds(self) -> i64 {
        self.0
    }
    pub const fn from_milliseconds(milliseconds: i64) -> Self {
        Self(milliseconds.div_euclid(1_000))
    }
    pub const fn as_milliseconds(self) -> Option<i64> {
        self.0.checked_mul(1_000)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusinessDay {
    year: u16,
    month: u8,
    day: u8,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    pub const fn year(self) -> u16 {
        self.year
    }
    pub const fn month(self) -> u8 {
        self.month
    }
    pub const fn day(self) -> u8 {
        self.day
    }
    pub const fn is_leap_year(year: u16) -> bool {
        year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
    }
    pub fn midnight_utc_ms(self) -> i64 {
        days_from_civil(self.year as i64, self.month as i64, self.day as i64) * 86_400_000
    }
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
pub enum ChartTime {
    UtcTimestamp(UtcTimestamp),
    BusinessDay(BusinessDay),
}
impl ChartTime {
    pub const fn timestamp(seconds: i64) -> Self {
        Self::UtcTimestamp(UtcTimestamp::from_seconds(seconds))
    }
    pub const fn business_day(day: BusinessDay) -> Self {
        Self::BusinessDay(day)
    }
    pub fn normalized_utc_ms(self) -> Option<i64> {
        match self {
            Self::UtcTimestamp(value) => value.as_milliseconds(),
            Self::BusinessDay(value) => Some(value.midnight_utc_ms()),
        }
    }
}
pub trait HorizontalScaleBehavior: Send + Sync {
    type Time: Clone + Send + Sync;
    type Key: Clone + Ord + Send + Sync;
    fn key(&self, time: &Self::Time) -> Result<Self::Key, String>;
}
#[derive(Debug, Clone, Copy, Default)]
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
