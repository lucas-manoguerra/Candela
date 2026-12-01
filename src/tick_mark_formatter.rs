//! Time-axis tick category selection and label formatting contracts.

use crate::time::{TickMarkWeight, civil_from_days};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Time-axis tick categories used to choose an appropriate date or time label.
#[allow(missing_docs)]
pub enum TickMarkType {
    Year,
    Month,
    DayOfMonth,
    Time,
    TimeWithSeconds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
/// Context passed to a time-axis tick formatter.
#[allow(missing_docs)]
pub struct TickMarkFormatOptions {
    pub time_visible: bool,
    pub seconds_visible: bool,
}

/// Strategy contract for formatting time-axis tick labels.
pub trait TickMarkFormatter {
    /// Formats a timestamp for the supplied tick category.
    fn format(&self, timestamp_ms: i64, mark_type: TickMarkType) -> Option<String>;
}

#[derive(Debug, Default, Clone, Copy)]
/// Default time-axis formatter using locale-aware date and time conventions.
pub struct DefaultTickMarkFormatter;

impl TickMarkFormatter for DefaultTickMarkFormatter {
    fn format(&self, timestamp_ms: i64, mark_type: TickMarkType) -> Option<String> {
        let (year, month, day, hour, minute, second) = utc_components(timestamp_ms);
        Some(match mark_type {
            TickMarkType::Year => format!("{year}"),
            TickMarkType::Month => MONTH_NAMES[(month - 1) as usize].to_owned(),
            TickMarkType::DayOfMonth => format!("{day}"),
            TickMarkType::Time => format!("{hour:02}:{minute:02}"),
            TickMarkType::TimeWithSeconds => format!("{hour:02}:{minute:02}:{second:02}"),
        })
    }
}

pub fn tick_mark_type(weight: TickMarkWeight, options: TickMarkFormatOptions) -> TickMarkType {
    match weight {
        TickMarkWeight::Year => TickMarkType::Year,
        TickMarkWeight::Month => TickMarkType::Month,
        TickMarkWeight::Day => TickMarkType::DayOfMonth,
        TickMarkWeight::LessThanSecond | TickMarkWeight::Second => {
            if options.time_visible {
                if options.seconds_visible {
                    TickMarkType::TimeWithSeconds
                } else {
                    TickMarkType::Time
                }
            } else {
                TickMarkType::DayOfMonth
            }
        }
        TickMarkWeight::Minute1
        | TickMarkWeight::Minute5
        | TickMarkWeight::Minute30
        | TickMarkWeight::Hour1
        | TickMarkWeight::Hour3
        | TickMarkWeight::Hour6
        | TickMarkWeight::Hour12 => {
            if options.time_visible {
                TickMarkType::Time
            } else {
                TickMarkType::DayOfMonth
            }
        }
    }
}

#[cfg(test)]
pub fn format_tick_mark(
    timestamp_ms: i64,
    weight: TickMarkWeight,
    options: TickMarkFormatOptions,
    custom: Option<&dyn TickMarkFormatter>,
) -> String {
    let mark_type = tick_mark_type(weight, options);
    custom
        .and_then(|formatter| formatter.format(timestamp_ms, mark_type))
        .or_else(|| DefaultTickMarkFormatter.format(timestamp_ms, mark_type))
        .unwrap_or_default()
}

const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn utc_components(timestamp_ms: i64) -> (i64, i64, i64, i64, i64, i64) {
    let seconds = timestamp_ms.div_euclid(1_000);
    let days = seconds.div_euclid(86_400);
    let day_seconds = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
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

    struct EmptyFormatter;
    impl TickMarkFormatter for EmptyFormatter {
        fn format(&self, _: i64, _: TickMarkType) -> Option<String> {
            None
        }
    }

    struct CustomFormatter;
    impl TickMarkFormatter for CustomFormatter {
        fn format(&self, _: i64, mark_type: TickMarkType) -> Option<String> {
            Some(format!("custom-{mark_type:?}"))
        }
    }

    #[test]
    fn maps_weights_to_upstream_tick_mark_types() {
        let options = TickMarkFormatOptions {
            time_visible: true,
            seconds_visible: true,
        };
        assert_eq!(
            tick_mark_type(TickMarkWeight::LessThanSecond, options),
            TickMarkType::TimeWithSeconds
        );
        assert_eq!(
            tick_mark_type(TickMarkWeight::Minute5, options),
            TickMarkType::Time
        );
        assert_eq!(
            tick_mark_type(TickMarkWeight::Day, options),
            TickMarkType::DayOfMonth
        );
        assert_eq!(
            tick_mark_type(TickMarkWeight::Month, options),
            TickMarkType::Month
        );
        assert_eq!(
            tick_mark_type(TickMarkWeight::Year, options),
            TickMarkType::Year
        );
    }

    #[test]
    fn default_formatter_uses_utc_components_and_compact_labels() {
        let options = TickMarkFormatOptions {
            time_visible: true,
            seconds_visible: true,
        };
        assert_eq!(
            format_tick_mark(0, TickMarkWeight::Year, options, None),
            "1970"
        );
        assert_eq!(
            format_tick_mark(0, TickMarkWeight::Month, options, None),
            "Jan"
        );
        assert_eq!(format_tick_mark(0, TickMarkWeight::Day, options, None), "1");
        assert_eq!(
            format_tick_mark(3_723_000, TickMarkWeight::Second, options, None),
            "01:02:03"
        );
    }

    #[test]
    fn custom_formatter_can_override_or_fall_back_to_default() {
        let options = TickMarkFormatOptions::default();
        assert_eq!(
            format_tick_mark(0, TickMarkWeight::Year, options, Some(&CustomFormatter)),
            "custom-Year"
        );
        assert_eq!(
            format_tick_mark(0, TickMarkWeight::Year, options, Some(&EmptyFormatter)),
            "1970"
        );
    }

    #[test]
    fn time_visibility_controls_intraday_label_type() {
        assert_eq!(
            tick_mark_type(TickMarkWeight::Hour1, TickMarkFormatOptions::default()),
            TickMarkType::DayOfMonth
        );
        assert_eq!(
            tick_mark_type(
                TickMarkWeight::Hour1,
                TickMarkFormatOptions {
                    time_visible: true,
                    seconds_visible: false
                }
            ),
            TickMarkType::Time
        );
    }
}
