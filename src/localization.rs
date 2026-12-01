//! Locale and formatting options shared by chart scenes.

pub use crate::icu_localization::{IcuDateTimeFormatter, IcuLocalizationError};
/// Default formatter and extension contract for time-axis tick labels.
pub use crate::tick_mark_formatter::{DefaultTickMarkFormatter, TickMarkFormatter, TickMarkType};
use crate::time::TickMarkWeight;

/// Formats a UTC timestamp using the requested ICU date pattern.
pub fn format_date(timestamp_ms: i64, pattern: &str, formatter: &IcuDateTimeFormatter) -> String {
    formatter
        .format_date_pattern(timestamp_ms, pattern)
        .unwrap_or_default()
}

/// Formats a time-axis tick using the supplied formatter and category.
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

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
/// Locale identifier and date/time display preferences used to construct chart localization.
#[allow(missing_docs)]
pub struct LocalizationOptions {
    pub locale: String,
    pub date_format: String,
    pub time_visible: bool,
    pub seconds_visible: bool,
}

impl Default for LocalizationOptions {
    fn default() -> Self {
        Self {
            locale: "en-US".to_owned(),
            date_format: "dd MMM 'yy".to_owned(),
            time_visible: false,
            seconds_visible: false,
        }
    }
}

/// Locale-aware formatter instance used by chart labels and crosshair output.
pub struct ChartLocalization {
    options: LocalizationOptions,
    formatter: IcuDateTimeFormatter,
    revision: u64,
}

impl ChartLocalization {
    /// Creates a chart localization instance from validated locale and display options.
    pub fn new(options: LocalizationOptions) -> Result<Self, IcuLocalizationError> {
        use std::hash::{Hash, Hasher};
        let formatter = IcuDateTimeFormatter::new(&options.locale)?;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        options.hash(&mut hasher);
        let revision = hasher.finish();
        Ok(Self {
            options,
            formatter,
            revision,
        })
    }

    /// Returns the localization options used to construct this instance.
    pub fn options(&self) -> &LocalizationOptions {
        &self.options
    }

    /// Returns the ICU4X date and time formatter.
    pub fn formatter(&self) -> &IcuDateTimeFormatter {
        &self.formatter
    }

    /// Returns the localization revision used to invalidate formatted label caches.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Formats a UTC timestamp as a locale-appropriate date.
    pub fn format_date(&self, timestamp_ms: i64) -> Result<String, IcuLocalizationError> {
        self.formatter
            .format_date_pattern(timestamp_ms, &self.options.date_format)
    }

    /// Formats a timestamp for a crosshair time label.
    pub fn format_crosshair_time_label(
        &self,
        timestamp_ms: i64,
    ) -> Result<String, IcuLocalizationError> {
        Ok(format!(
            "{} {}",
            self.format_date(timestamp_ms)?,
            self.formatter
                .format_time(timestamp_ms, self.options.seconds_visible)?
        ))
    }

    /// Formats a timestamp according to its time-axis tick category.
    pub fn format_tick_mark(&self, timestamp_ms: i64, mark_type: TickMarkType) -> Option<String> {
        self.formatter
            .format_tick_mark(timestamp_ms, mark_type)
            .ok()
    }
    /// Formats a time-axis tick using its granularity weight.
    pub fn format_axis_tick(&self, timestamp_ms: i64, weight: TickMarkWeight) -> Option<String> {
        let mark_type = crate::tick_mark_formatter::tick_mark_type(
            weight,
            crate::tick_mark_formatter::TickMarkFormatOptions {
                time_visible: self.options.time_visible,
                seconds_visible: self.options.seconds_visible,
            },
        );
        self.format_tick_mark(timestamp_ms, mark_type)
    }
}

impl TickMarkFormatter for ChartLocalization {
    fn format(&self, timestamp_ms: i64, mark_type: TickMarkType) -> Option<String> {
        self.format_tick_mark(timestamp_ms, mark_type)
    }
}

#[cfg(test)]
mod options_tests {
    use super::*;

    #[test]
    fn localization_options_default_to_lightweight_charts_date_pattern() {
        let options = LocalizationOptions::default();
        assert_eq!(options.locale, "en-US");
        assert_eq!(options.date_format, "dd MMM 'yy");
    }

    #[test]
    fn chart_localization_unifies_locale_date_pattern_and_formatter_revision() {
        let localization = ChartLocalization::new(LocalizationOptions {
            locale: "es-AR".to_owned(),
            date_format: "dd MMMM yyyy".to_owned(),
            time_visible: true,
            seconds_visible: false,
        })
        .unwrap();
        let timestamp = 1_704_067_200_000;
        assert_eq!(
            localization.format_date(timestamp).unwrap(),
            "01 enero 2024"
        );
        assert!(
            localization
                .format_tick_mark(timestamp, TickMarkType::Month)
                .unwrap()
                .contains("ene")
        );
        assert_ne!(localization.revision(), 0);
    }

    #[test]
    fn axis_tick_formatting_uses_the_explicit_upstream_weight_not_legacy_label_text() {
        let localization = ChartLocalization::new(LocalizationOptions {
            locale: "es-AR".to_owned(),
            time_visible: true,
            seconds_visible: true,
            ..LocalizationOptions::default()
        })
        .unwrap();
        let timestamp = 1_704_067_200_000;
        assert!(
            localization
                .format_axis_tick(timestamp, TickMarkWeight::Month)
                .unwrap()
                .to_lowercase()
                .contains("ene")
        );
        assert_eq!(
            localization.format_axis_tick(timestamp, TickMarkWeight::Minute5),
            Some("00:00".to_owned())
        );
        assert_eq!(
            localization.format_axis_tick(timestamp, TickMarkWeight::Year),
            Some("2024".to_owned())
        );
    }

    #[test]
    fn locale_or_pattern_changes_invalidate_the_formatter_revision() {
        let english = ChartLocalization::new(LocalizationOptions::default()).unwrap();
        let spanish = ChartLocalization::new(LocalizationOptions {
            locale: "es-AR".to_owned(),
            ..LocalizationOptions::default()
        })
        .unwrap();
        assert_ne!(english.revision(), spanish.revision());
    }
}
#[cfg(test)]
mod crosshair_options_tests {
    use super::*;

    #[test]
    fn crosshair_uses_the_configured_date_pattern_and_seconds_visibility() {
        let localization = ChartLocalization::new(LocalizationOptions {
            locale: "en-US".to_owned(),
            date_format: "yyyy-MM-dd".to_owned(),
            time_visible: true,
            seconds_visible: true,
        })
        .unwrap();
        let label = localization
            .format_crosshair_time_label(1_736_957_375_000)
            .unwrap();
        assert!(label.starts_with("2025-01-15"));
        assert!(label.contains("4:09:35"));
    }
}
