pub use crate::icu_localization::{IcuDateTimeFormatter, IcuLocalizationError};
pub use crate::tick_mark_formatter::{TickMarkFormatter, TickMarkType};
use crate::time::TickMarkWeight;

pub fn format_date(timestamp_ms: i64, pattern: &str, formatter: &IcuDateTimeFormatter) -> String {
    formatter
        .format_date_pattern(timestamp_ms, pattern)
        .unwrap_or_default()
}

pub fn format_tick_mark_localized(
    timestamp_ms: i64,
    weight: TickMarkWeight,
    time_visible: bool,
    seconds_visible: bool,
    formatter: &IcuDateTimeFormatter,
    custom: Option<&dyn TickMarkFormatter>,
) -> String {
    let mark_type = crate::tick_mark_formatter::tick_mark_type(
        weight,
        crate::tick_mark_formatter::TickMarkFormatOptions {
            time_visible,
            seconds_visible,
        },
    );
    custom
        .and_then(|custom_formatter| custom_formatter.format(timestamp_ms, mark_type))
        .or_else(|| formatter.format_tick_mark(timestamp_ms, mark_type).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_pattern_facade_uses_icu4x_locale_data() {
        let formatter = IcuDateTimeFormatter::new("es-AR").unwrap();
        let timestamp = 1_704_067_200_000;
        assert_eq!(
            format_date(timestamp, "dd MMMM yyyy", &formatter),
            "01 enero 2024"
        );
    }

    #[test]
    fn custom_tick_formatter_precedes_icu4x_fallback() {
        struct Custom;
        impl TickMarkFormatter for Custom {
            fn format(&self, _: i64, _: TickMarkType) -> Option<String> {
                Some("custom".to_owned())
            }
        }
        let formatter = IcuDateTimeFormatter::new("en-US").unwrap();
        assert_eq!(
            format_tick_mark_localized(
                0,
                TickMarkWeight::Year,
                false,
                false,
                &formatter,
                Some(&Custom),
            ),
            "custom"
        );
    }
}
