//! ICU4X-backed locale-aware date and time formatting.

use crate::tick_mark_formatter::{TickMarkFormatter, TickMarkType};
use icu_calendar::Iso;
use icu_datetime::fieldsets::{D, M, T, Y, YMD};
use icu_datetime::input::{Date, Time};
use icu_datetime::options::Alignment;
use icu_datetime::{DateTimeFormatter, NoCalendarFormatter};
use icu_locale::Locale;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
/// Errors returned while constructing or using ICU4X date and time formatters.
/// Errors returned while constructing or using ICU4X date and time formatters.
#[allow(missing_docs)]
pub enum IcuLocalizationError {
    InvalidLocale(String),
    FormatterUnavailable(String),
    InvalidDateTime(String),
}

impl fmt::Display for IcuLocalizationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLocale(locale) => write!(formatter, "invalid BCP 47 locale: {locale}"),
            Self::FormatterUnavailable(locale) => {
                write!(
                    formatter,
                    "ICU4X date/time data unavailable for locale: {locale}"
                )
            }
            Self::InvalidDateTime(value) => write!(formatter, "invalid date/time value: {value}"),
        }
    }
}

impl std::error::Error for IcuLocalizationError {}

/// ICU4X-backed date and time formatter configured for one BCP 47 locale.
pub struct IcuDateTimeFormatter {
    locale: Locale,
    year_formatter: DateTimeFormatter<Y>,
    numeric_month_formatter: DateTimeFormatter<M>,
    month_formatter: DateTimeFormatter<M>,
    long_month_formatter: DateTimeFormatter<M>,
    day_formatter: DateTimeFormatter<D>,
    date_formatter: DateTimeFormatter<YMD>,
    time_formatter: NoCalendarFormatter<T>,
    time_with_seconds_formatter: NoCalendarFormatter<T>,
}

impl IcuDateTimeFormatter {
    /// Creates an ICU4X formatter for a validated BCP 47 locale identifier.
    pub fn new(locale: &str) -> Result<Self, IcuLocalizationError> {
        let locale_id = Locale::try_from_str(locale)
            .map_err(|_| IcuLocalizationError::InvalidLocale(locale.to_owned()))?;
        let year_formatter = DateTimeFormatter::try_new(locale_id.clone().into(), Y::medium())
            .map_err(|_| IcuLocalizationError::FormatterUnavailable(locale.to_owned()))?;
        let numeric_month_formatter = DateTimeFormatter::try_new(
            locale_id.clone().into(),
            M::short().with_alignment(Alignment::Column),
        )
        .map_err(|_| IcuLocalizationError::FormatterUnavailable(locale.to_owned()))?;
        let month_formatter = DateTimeFormatter::try_new(locale_id.clone().into(), M::medium())
            .map_err(|_| IcuLocalizationError::FormatterUnavailable(locale.to_owned()))?;
        let long_month_formatter = DateTimeFormatter::try_new(locale_id.clone().into(), M::long())
            .map_err(|_| IcuLocalizationError::FormatterUnavailable(locale.to_owned()))?;
        let day_formatter = DateTimeFormatter::try_new(
            locale_id.clone().into(),
            D::short().with_alignment(Alignment::Column),
        )
        .map_err(|_| IcuLocalizationError::FormatterUnavailable(locale.to_owned()))?;
        let date_formatter = DateTimeFormatter::try_new(locale_id.clone().into(), YMD::medium())
            .map_err(|_| IcuLocalizationError::FormatterUnavailable(locale.to_owned()))?;
        let time_formatter = NoCalendarFormatter::try_new(locale_id.clone().into(), T::hm())
            .map_err(|_| IcuLocalizationError::FormatterUnavailable(locale.to_owned()))?;
        let time_with_seconds_formatter =
            NoCalendarFormatter::try_new(locale_id.clone().into(), T::hms())
                .map_err(|_| IcuLocalizationError::FormatterUnavailable(locale.to_owned()))?;
        Ok(Self {
            locale: locale_id,
            year_formatter,
            numeric_month_formatter,
            month_formatter,
            long_month_formatter,
            day_formatter,
            date_formatter,
            time_formatter,
            time_with_seconds_formatter,
        })
    }

    /// Returns the parsed locale used by this formatter.
    pub fn locale(&self) -> &Locale {
        &self.locale
    }

    /// Formats a UTC timestamp as a locale-appropriate date.
    pub fn format_date(&self, timestamp_ms: i64) -> Result<String, IcuLocalizationError> {
        let date = date_from_timestamp(timestamp_ms)?;
        Ok(self.date_formatter.format(&date).to_string())
    }

    /// Formats a UTC timestamp using an ICU date skeleton or pattern.
    pub fn format_date_pattern(
        &self,
        timestamp_ms: i64,
        pattern: &str,
    ) -> Result<String, IcuLocalizationError> {
        let date = date_from_timestamp(timestamp_ms)?;
        let mut output = String::with_capacity(pattern.len() + 8);
        let mut remaining = pattern;
        while !remaining.is_empty() {
            let token = ["yyyy", "MMMM", "yy", "MMM", "MM", "dd"]
                .into_iter()
                .find(|token| remaining.starts_with(token));
            if let Some(token) = token {
                let value = match token {
                    "yyyy" => self.year_formatter.format(&date).to_string(),
                    "yy" => self
                        .year_formatter
                        .format(&date)
                        .to_string()
                        .chars()
                        .rev()
                        .take(2)
                        .collect::<String>()
                        .chars()
                        .rev()
                        .collect(),
                    "MMMM" => self.long_month_formatter.format(&date).to_string(),
                    "MMM" => self.month_formatter.format(&date).to_string(),
                    "MM" => self.numeric_month_formatter.format(&date).to_string(),
                    "dd" => self.day_formatter.format(&date).to_string(),
                    _ => unreachable!(),
                };
                output.push_str(&value);
                remaining = &remaining[token.len()..];
            } else {
                let character = remaining.chars().next().expect("non-empty pattern");
                output.push(character);
                remaining = &remaining[character.len_utf8()..];
            }
        }
        Ok(output)
    }

    /// Formats a UTC timestamp for a chart crosshair label.
    pub fn format_crosshair_time_label(
        &self,
        timestamp_ms: i64,
    ) -> Result<String, IcuLocalizationError> {
        Ok(format!(
            "{} {}",
            self.format_date_pattern(timestamp_ms, "dd/MM")?,
            self.format_time(timestamp_ms, false)?
        ))
    }

    /// Formats a UTC timestamp with optional seconds precision.
    pub fn format_time(
        &self,
        timestamp_ms: i64,
        seconds_visible: bool,
    ) -> Result<String, IcuLocalizationError> {
        let time = time_from_timestamp(timestamp_ms)?;
        let formatted = if seconds_visible {
            self.time_with_seconds_formatter.format(&time)
        } else {
            self.time_formatter.format(&time)
        };
        Ok(formatted.to_string())
    }

    /// Formats a UTC timestamp according to its time-axis tick category.
    pub fn format_tick_mark(
        &self,
        timestamp_ms: i64,
        mark_type: TickMarkType,
    ) -> Result<String, IcuLocalizationError> {
        let label = match mark_type {
            TickMarkType::Year => self
                .year_formatter
                .format(&date_from_timestamp(timestamp_ms)?)
                .to_string(),
            TickMarkType::Month => self
                .month_formatter
                .format(&date_from_timestamp(timestamp_ms)?)
                .to_string(),
            TickMarkType::DayOfMonth => self
                .day_formatter
                .format(&date_from_timestamp(timestamp_ms)?)
                .to_string(),
            TickMarkType::Time => self.format_time(timestamp_ms, false)?,
            TickMarkType::TimeWithSeconds => self.format_time(timestamp_ms, true)?,
        };
        Ok(label)
    }
}

impl TickMarkFormatter for IcuDateTimeFormatter {
    fn format(&self, timestamp_ms: i64, mark_type: TickMarkType) -> Option<String> {
        self.format_tick_mark(timestamp_ms, mark_type).ok()
    }
}

fn date_from_timestamp(timestamp_ms: i64) -> Result<Date<Iso>, IcuLocalizationError> {
    let (year, month, day, _, _, _) = utc_components(timestamp_ms);
    Date::try_new_iso(year as i32, month as u8, day as u8)
        .map_err(|_| IcuLocalizationError::InvalidDateTime(timestamp_ms.to_string()))
}

fn time_from_timestamp(timestamp_ms: i64) -> Result<Time, IcuLocalizationError> {
    let (_, _, _, hour, minute, second) = utc_components(timestamp_ms);
    Time::try_new(hour as u8, minute as u8, second as u8, 0)
        .map_err(|_| IcuLocalizationError::InvalidDateTime(timestamp_ms.to_string()))
}

fn utc_components(timestamp_ms: i64) -> (i64, i64, i64, i64, i64, i64) {
    let seconds = timestamp_ms.div_euclid(1_000);
    let days = seconds.div_euclid(86_400);
    let day_seconds = seconds.rem_euclid(86_400);
    let (year, month, day) = crate::time::civil_from_days(days);
    (
        year,
        month,
        day,
        day_seconds / 3_600,
        (day_seconds % 3_600) / 60,
        day_seconds % 60,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const JANUARY_15_2025_1609_35_UTC: i64 = 1_736_957_375_000;

    #[test]
    fn formats_dates_with_cldr_locale_data() {
        let spanish = IcuDateTimeFormatter::new("es-AR").unwrap();
        let english = IcuDateTimeFormatter::new("en-US").unwrap();
        let german = IcuDateTimeFormatter::new("de-DE").unwrap();
        let japanese = IcuDateTimeFormatter::new("ja-JP").unwrap();

        assert!(
            spanish
                .format_date(JANUARY_15_2025_1609_35_UTC)
                .unwrap()
                .contains("ene")
        );
        assert!(
            english
                .format_date(JANUARY_15_2025_1609_35_UTC)
                .unwrap()
                .contains("Jan")
        );
        assert!(
            !german
                .format_date(JANUARY_15_2025_1609_35_UTC)
                .unwrap()
                .is_empty()
        );
        assert!(
            japanese
                .format_date(JANUARY_15_2025_1609_35_UTC)
                .unwrap()
                .contains('1')
        );
    }

    #[test]
    fn formats_time_using_locale_hour_cycle_and_utc_components() {
        let spanish = IcuDateTimeFormatter::new("es-AR").unwrap();
        let english = IcuDateTimeFormatter::new("en-US").unwrap();
        let timestamp = JANUARY_15_2025_1609_35_UTC;

        assert!(
            spanish
                .format_time(timestamp, false)
                .unwrap()
                .contains("16:09")
        );
        assert!(
            english
                .format_time(timestamp, false)
                .unwrap()
                .contains("4:09")
        );
        assert!(english.format_time(timestamp, true).unwrap().contains("35"));
    }

    #[test]
    fn formats_lightweight_charts_date_pattern_tokens_with_locale_data() {
        let formatter = IcuDateTimeFormatter::new("en-US").unwrap();
        let timestamp = JANUARY_15_2025_1609_35_UTC;
        assert_eq!(
            formatter
                .format_date_pattern(timestamp, "dd MMM yy")
                .unwrap(),
            "15 Jan 25"
        );
        assert_eq!(
            formatter
                .format_date_pattern(timestamp, "yyyy-MM-dd")
                .unwrap(),
            "2025-01-15"
        );
        assert_eq!(
            formatter.format_date_pattern(timestamp, "MMMM").unwrap(),
            "January"
        );
        assert_eq!(
            formatter.format_date_pattern(timestamp, "MMM").unwrap(),
            "Jan"
        );
        assert_eq!(
            formatter
                .format_date_pattern(timestamp, "MM/dd/yyyy")
                .unwrap(),
            "01/15/2025"
        );
        assert_eq!(
            formatter
                .format_date_pattern(timestamp, "yyyy年MM月dd日")
                .unwrap(),
            "2025年01月15日"
        );
    }

    #[test]
    fn formats_crosshair_time_using_locale_hour_cycle() {
        let spanish = IcuDateTimeFormatter::new("es-AR").unwrap();
        let english = IcuDateTimeFormatter::new("en-US").unwrap();
        let timestamp = JANUARY_15_2025_1609_35_UTC;
        assert!(
            spanish
                .format_crosshair_time_label(timestamp)
                .unwrap()
                .contains("16:09")
        );
        assert!(
            english
                .format_crosshair_time_label(timestamp)
                .unwrap()
                .contains("4:09")
        );
    }
    #[test]
    fn formats_individual_tick_mark_fields_with_icu4x() {
        let formatter = IcuDateTimeFormatter::new("en-US").unwrap();
        let timestamp = JANUARY_15_2025_1609_35_UTC;

        assert_eq!(
            formatter
                .format_tick_mark(timestamp, TickMarkType::Year)
                .unwrap(),
            "2025"
        );
        assert!(
            formatter
                .format_tick_mark(timestamp, TickMarkType::Month)
                .unwrap()
                .contains("Jan")
        );
        assert_eq!(
            formatter
                .format_tick_mark(timestamp, TickMarkType::DayOfMonth)
                .unwrap(),
            "15"
        );
        assert!(
            formatter
                .format_tick_mark(timestamp, TickMarkType::Time)
                .unwrap()
                .contains("4:09")
        );
        assert!(
            formatter
                .format_tick_mark(timestamp, TickMarkType::TimeWithSeconds)
                .unwrap()
                .contains("35")
        );
    }

    #[test]
    fn implements_the_existing_tick_mark_formatter_contract() {
        let formatter = IcuDateTimeFormatter::new("es-AR").unwrap();
        assert!(
            TickMarkFormatter::format(&formatter, JANUARY_15_2025_1609_35_UTC, TickMarkType::Month)
                .unwrap()
                .contains("ene")
        );
    }

    #[test]
    fn rejects_malformed_locale_identifiers() {
        assert!(matches!(
            IcuDateTimeFormatter::new("not_a_locale"),
            Err(IcuLocalizationError::InvalidLocale(_))
        ));
    }

    #[test]
    fn timestamp_before_epoch_uses_euclidean_utc_conversion() {
        let formatter = IcuDateTimeFormatter::new("en-GB").unwrap();
        assert!(!formatter.format_date(-1).unwrap().is_empty());
    }
}
