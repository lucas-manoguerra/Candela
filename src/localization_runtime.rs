use std::sync::Arc;

use crate::localization::{ChartLocalization, LocalizationOptions};
use crate::tick_mark_formatter::TickMarkType;

pub type TickMarkFormatterCallback =
    dyn Fn(i64, TickMarkType, &str) -> Option<String> + Send + Sync + 'static;
pub type TimeFormatterCallback = dyn Fn(i64) -> String + Send + Sync + 'static;

#[derive(Clone, Default)]
pub struct ChartFormatters {
    tick_mark: Option<Arc<TickMarkFormatterCallback>>,
    time: Option<Arc<TimeFormatterCallback>>,
    revision: u64,
}

impl ChartFormatters {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_tick_mark_formatter(
        mut self,
        revision: u64,
        callback: impl Fn(i64, TickMarkType, &str) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.tick_mark = Some(Arc::new(callback));
        self.revision = revision;
        self
    }

    pub fn with_time_formatter(
        mut self,
        revision: u64,
        callback: impl Fn(i64) -> String + Send + Sync + 'static,
    ) -> Self {
        self.time = Some(Arc::new(callback));
        self.revision = revision;
        self
    }

    pub fn with_callbacks(
        revision: u64,
        tick_mark: Option<Arc<TickMarkFormatterCallback>>,
        time: Option<Arc<TimeFormatterCallback>>,
    ) -> Self {
        Self {
            tick_mark,
            time,
            revision,
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn format_tick_mark(
        &self,
        timestamp_ms: i64,
        mark_type: TickMarkType,
        localization: &ChartLocalization,
    ) -> String {
        self.tick_mark
            .as_ref()
            .and_then(|callback| callback(timestamp_ms, mark_type, &localization.options().locale))
            .or_else(|| localization.format_tick_mark(timestamp_ms, mark_type))
            .unwrap_or_default()
    }

    pub fn format_time(
        &self,
        timestamp_ms: i64,
        localization: &ChartLocalization,
    ) -> Result<String, crate::icu_localization::IcuLocalizationError> {
        match &self.time {
            Some(callback) => Ok(callback(timestamp_ms)),
            None => localization.format_crosshair_time_label(timestamp_ms),
        }
    }

    pub fn has_tick_mark_formatter(&self) -> bool {
        self.tick_mark.is_some()
    }
    pub fn has_time_formatter(&self) -> bool {
        self.time.is_some()
    }
}

pub struct ChartLocalizationRuntime {
    localization: ChartLocalization,
    formatters: ChartFormatters,
}

impl ChartLocalizationRuntime {
    pub fn new(
        options: LocalizationOptions,
        formatters: ChartFormatters,
    ) -> Result<Self, crate::icu_localization::IcuLocalizationError> {
        Ok(Self {
            localization: ChartLocalization::new(options)?,
            formatters,
        })
    }

    pub fn localization(&self) -> &ChartLocalization {
        &self.localization
    }
    pub fn formatters(&self) -> &ChartFormatters {
        &self.formatters
    }
    pub fn revision(&self) -> u64 {
        self.localization.revision().rotate_left(17) ^ self.formatters.revision()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_callback_receives_timestamp_type_and_bcp47_locale() {
        let localization = ChartLocalization::new(LocalizationOptions {
            locale: "es-AR".into(),
            ..Default::default()
        })
        .unwrap();
        let callback = ChartFormatters::new()
            .with_tick_mark_formatter(7, |timestamp, kind, locale| {
                Some(format!("{timestamp}:{kind:?}:{locale}"))
            });
        assert_eq!(
            callback.format_tick_mark(42, TickMarkType::Month, &localization),
            "42:Month:es-AR"
        );
    }

    #[test]
    fn null_tick_callback_falls_back_to_icu4x() {
        let localization = ChartLocalization::new(LocalizationOptions::default()).unwrap();
        let callback = ChartFormatters::new().with_tick_mark_formatter(1, |_, _, _| None);
        assert_eq!(
            callback.format_tick_mark(0, TickMarkType::Year, &localization),
            "1970"
        );
    }

    #[test]
    fn time_callback_overrides_crosshair_default_and_revision_is_explicit() {
        let localization = ChartLocalization::new(LocalizationOptions::default()).unwrap();
        let callback =
            ChartFormatters::new().with_time_formatter(12, |timestamp| format!("time:{timestamp}"));
        assert_eq!(callback.format_time(99, &localization).unwrap(), "time:99");
        assert_eq!(callback.revision(), 12);
        assert_eq!(ChartFormatters::new().revision(), 0);
    }

    #[test]
    fn absent_time_callback_uses_localized_crosshair_fallback() {
        let localization = ChartLocalization::new(LocalizationOptions::default()).unwrap();
        let label = ChartFormatters::new()
            .format_time(1_736_957_375_000, &localization)
            .unwrap();
        assert!(!label.is_empty());
    }
}
