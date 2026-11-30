use crate::tick_mark_formatter::{TickMarkFormatter, TickMarkType};
use crate::time::{TickMarkWeight, civil_from_days};

pub trait DateTimeLocale {
    fn month_name(&self, month: u8, width: MonthNameWidth) -> Option<&'static str>;

    fn format_hour(&self, hour: u8) -> String {
        format!("{hour:02}")
    }

    fn format_minute(&self, minute: u8) -> String {
        format!("{minute:02}")
    }

    fn format_second(&self, second: u8) -> String {
        format!("{second:02}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonthNameWidth {
    Short,
    Long,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct EnglishUtcLocale;

impl DateTimeLocale for EnglishUtcLocale {
    fn month_name(&self, month: u8, width: MonthNameWidth) -> Option<&'static str> {
        const SHORT: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        const LONG: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let index = usize::from(month.checked_sub(1)?);
        match width {
            MonthNameWidth::Short => SHORT.get(index).copied(),
            MonthNameWidth::Long => LONG.get(index).copied(),
        }
    }
}

pub fn format_date(timestamp_ms: i64, pattern: &str, locale: &dyn DateTimeLocale) -> String {
    let (year, month, day, _, _, _) = utc_components(timestamp_ms);
    let year = year.to_string();
    let short_year = format!(
        "{:02}",
        year.parse::<i64>().unwrap_or_default().rem_euclid(100)
    );
    let month_number = format!("{month:02}");
    let day_number = format!("{day:02}");
    let short_month = locale
        .month_name(month as u8, MonthNameWidth::Short)
        .unwrap_or("");
    let long_month = locale
        .month_name(month as u8, MonthNameWidth::Long)
        .unwrap_or("");

    pattern
        .replace("yyyy", &year)
        .replace("yy", &short_year)
        .replace("MMMM", long_month)
        .replace("MMM", short_month)
        .replace("MM", &month_number)
        .replace("dd", &day_number)
}

pub fn format_tick_mark_localized(
    timestamp_ms: i64,
    weight: TickMarkWeight,
    time_visible: bool,
    seconds_visible: bool,
    locale: &dyn DateTimeLocale,
    custom: Option<&dyn TickMarkFormatter>,
) -> String {
    let mark_type = crate::tick_mark_formatter::tick_mark_type(
        weight,
        crate::tick_mark_formatter::TickMarkFormatOptions {
            time_visible,
            seconds_visible,
        },
    );
    if let Some(label) = custom.and_then(|formatter| formatter.format(timestamp_ms, mark_type)) {
        return label;
    }

    let (year, month, day, hour, minute, second) = utc_components(timestamp_ms);
    match mark_type {
        TickMarkType::Year => year.to_string(),
        TickMarkType::Month => locale
            .month_name(month as u8, MonthNameWidth::Short)
            .unwrap_or("")
            .to_owned(),
        TickMarkType::DayOfMonth => day.to_string(),
        TickMarkType::Time => format!(
            "{}:{}",
            locale.format_hour(hour as u8),
            locale.format_minute(minute as u8)
        ),
        TickMarkType::TimeWithSeconds => format!(
            "{}:{}:{}",
            locale.format_hour(hour as u8),
            locale.format_minute(minute as u8),
            locale.format_second(second as u8)
        ),
    }
}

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

    struct SpanishLocale;

    impl DateTimeLocale for SpanishLocale {
        fn month_name(&self, month: u8, width: MonthNameWidth) -> Option<&'static str> {
            const SHORT: [&str; 12] = [
                "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
            ];
            const LONG: [&str; 12] = [
                "enero",
                "febrero",
                "marzo",
                "abril",
                "mayo",
                "junio",
                "julio",
                "agosto",
                "septiembre",
                "octubre",
                "noviembre",
                "diciembre",
            ];
            let index = usize::from(month.checked_sub(1)?);
            match width {
                MonthNameWidth::Short => SHORT.get(index).copied(),
                MonthNameWidth::Long => LONG.get(index).copied(),
            }
        }
    }

    #[test]
    fn date_patterns_match_upstream_tokens_and_utc_components() {
        let locale = EnglishUtcLocale;
        let timestamp = 1_704_067_200_000;
        assert_eq!(format_date(timestamp, "dd MMM yy", &locale), "01 Jan 24");
        assert_eq!(format_date(timestamp, "yyyy-MM-dd", &locale), "2024-01-01");
        assert_eq!(format_date(timestamp, "MMMM", &locale), "January");
    }

    #[test]
    fn locale_provider_controls_month_names_without_platform_dependencies() {
        let locale = SpanishLocale;
        let timestamp = 1_704_067_200_000;
        assert_eq!(
            format_date(timestamp, "dd MMMM yyyy", &locale),
            "01 enero 2024"
        );
        assert_eq!(
            format_tick_mark_localized(
                timestamp,
                TickMarkWeight::Month,
                false,
                false,
                &locale,
                None
            ),
            "ene"
        );
    }

    #[test]
    fn locale_provider_can_customize_time_representation() {
        struct TwelveHourLocale;
        impl DateTimeLocale for TwelveHourLocale {
            fn month_name(&self, _: u8, _: MonthNameWidth) -> Option<&'static str> {
                None
            }

            fn format_hour(&self, hour: u8) -> String {
                let hour = match hour % 12 {
                    0 => 12,
                    value => value,
                };
                format!("{hour:02}")
            }
        }

        assert_eq!(
            format_tick_mark_localized(
                13 * 3_600_000,
                TickMarkWeight::Hour1,
                true,
                false,
                &TwelveHourLocale,
                None
            ),
            "01:00"
        );
    }

    #[test]
    fn invalid_month_is_not_indexed() {
        assert_eq!(EnglishUtcLocale.month_name(0, MonthNameWidth::Short), None);
    }
}
