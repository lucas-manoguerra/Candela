//! Runtime callbacks for host-defined time, price, and percentage formatting.

use std::collections::HashMap;
use std::sync::Arc;

use crate::series::SeriesId;

use crate::localization::{ChartLocalization, LocalizationOptions};
use crate::tick_mark_formatter::TickMarkType;

/// Thread-safe callback that formats a time-axis tick for a timestamp and tick category.
pub type TickMarkFormatterCallback =
    dyn Fn(i64, TickMarkType, &str) -> Option<String> + Send + Sync + 'static;
/// Thread-safe callback that formats a UTC timestamp for crosshair and time labels.
pub type TimeFormatterCallback = dyn Fn(i64) -> String + Send + Sync + 'static;
/// Thread-safe callback that formats one market price.
pub type PriceFormatterCallback = dyn Fn(f64) -> String + Send + Sync + 'static;
/// Thread-safe callback that formats a batch of market prices for price-axis ticks.
pub type TickmarksPriceFormatterCallback = dyn Fn(&[f64]) -> Vec<String> + Send + Sync + 'static;
/// Thread-safe callback that formats one percentage value.
pub type PercentageFormatterCallback = dyn Fn(f64) -> String + Send + Sync + 'static;
/// Thread-safe callback that formats a batch of percentage values.
pub type TickmarksPercentageFormatterCallback =
    dyn Fn(&[f64]) -> Vec<String> + Send + Sync + 'static;

#[derive(Clone, Default)]
/// Revision-aware collection of chart-wide time, price, and percentage formatter callbacks.
pub struct ChartFormatters {
    tick_mark: Option<Arc<TickMarkFormatterCallback>>,
    time: Option<Arc<TimeFormatterCallback>>,
    price: Option<Arc<PriceFormatterCallback>>,
    tickmarks_price: Option<Arc<TickmarksPriceFormatterCallback>>,
    percentage: Option<Arc<PercentageFormatterCallback>>,
    tickmarks_percentage: Option<Arc<TickmarksPercentageFormatterCallback>>,
    revision: u64,
}

impl ChartFormatters {
    /// Creates an empty formatter collection with no host callbacks.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the callback used to format time-axis tick labels.
    pub fn with_tick_mark_formatter(
        mut self,
        revision: u64,
        callback: impl Fn(i64, TickMarkType, &str) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.tick_mark = Some(Arc::new(callback));
        self.revision = revision;
        self
    }

    /// Sets the callback used to format crosshair and time-axis timestamps.
    pub fn with_time_formatter(
        mut self,
        revision: u64,
        callback: impl Fn(i64) -> String + Send + Sync + 'static,
    ) -> Self {
        self.time = Some(Arc::new(callback));
        self.revision = revision;
        self
    }

    /// Sets the callback used to format individual price labels.
    pub fn with_price_formatter(
        mut self,
        revision: u64,
        callback: impl Fn(f64) -> String + Send + Sync + 'static,
    ) -> Self {
        self.price = Some(Arc::new(callback));
        self.revision = revision;
        self
    }

    /// Sets the batch callback used to format price-axis tick labels.
    pub fn with_tickmarks_price_formatter(
        mut self,
        revision: u64,
        callback: impl Fn(&[f64]) -> Vec<String> + Send + Sync + 'static,
    ) -> Self {
        self.tickmarks_price = Some(Arc::new(callback));
        self.revision = revision;
        self
    }

    /// Sets the callback used to format individual percentage labels.
    pub fn with_percentage_formatter(
        mut self,
        revision: u64,
        callback: impl Fn(f64) -> String + Send + Sync + 'static,
    ) -> Self {
        self.percentage = Some(Arc::new(callback));
        self.revision = revision;
        self
    }

    /// Sets the batch callback used to format percentage tick labels.
    pub fn with_tickmarks_percentage_formatter(
        mut self,
        revision: u64,
        callback: impl Fn(&[f64]) -> Vec<String> + Send + Sync + 'static,
    ) -> Self {
        self.tickmarks_percentage = Some(Arc::new(callback));
        self.revision = revision;
        self
    }

    /// Formats a batch of price values and falls back when a callback returns an invalid result count.
    pub fn format_price_labels(
        &self,
        values: &[f64],
        percentage: bool,
        fallback: &[String],
    ) -> Vec<String> {
        let batch = if percentage {
            self.tickmarks_percentage.as_ref()
        } else {
            self.tickmarks_price.as_ref()
        };
        if let Some(formatter) = batch {
            let labels = formatter(values);
            if labels.len() == values.len() {
                return labels;
            }
        }
        let single = if percentage {
            self.percentage
                .as_ref()
                .map(|f| f as &Arc<PercentageFormatterCallback>)
        } else {
            self.price
                .as_ref()
                .map(|f| f as &Arc<PriceFormatterCallback>)
        };
        if let Some(formatter) = single {
            return values.iter().map(|value| formatter(*value)).collect();
        }
        fallback.to_vec()
    }
    /// Creates a formatter collection from optional shared callback objects.
    pub fn with_callbacks(
        revision: u64,
        tick_mark: Option<Arc<TickMarkFormatterCallback>>,
        time: Option<Arc<TimeFormatterCallback>>,
    ) -> Self {
        Self {
            tick_mark,
            time,
            price: None,
            tickmarks_price: None,
            percentage: None,
            tickmarks_percentage: None,
            revision,
        }
    }
    /// Returns the revision token used to invalidate cached localized output.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Formats one time-axis tick using the host callback or chart localization fallback.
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

    /// Formats a UTC timestamp using the host callback or ICU4X fallback.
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

    /// Returns whether a host time-axis tick formatter is configured.
    pub fn has_tick_mark_formatter(&self) -> bool {
        self.tick_mark.is_some()
    }
    /// Returns whether a host timestamp formatter is configured.
    pub fn has_time_formatter(&self) -> bool {
        self.time.is_some()
    }
    /// Returns whether an individual price formatter is configured.
    pub fn has_price_formatter(&self) -> bool {
        self.price.is_some()
    }
    /// Returns whether a batch price tick formatter is configured.
    pub fn has_tickmarks_price_formatter(&self) -> bool {
        self.tickmarks_price.is_some()
    }
}

#[derive(Clone, Default)]
/// Revision-aware individual and batch price formatters indexed by series identity.
pub struct SeriesPriceFormatters {
    formatters: HashMap<SeriesId, SeriesPriceFormatter>,
    revision: u64,
}

#[derive(Clone)]
struct SeriesPriceFormatter {
    single: Option<Arc<PriceFormatterCallback>>,
    tickmarks: Option<Arc<TickmarksPriceFormatterCallback>>,
}

impl SeriesPriceFormatters {
    /// Creates an empty formatter collection with no host callbacks.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers or replaces an individual price formatter for one series.
    pub fn with_formatter(
        mut self,
        series_id: SeriesId,
        revision: u64,
        formatter: impl Fn(f64) -> String + Send + Sync + 'static,
    ) -> Self {
        let entry = self
            .formatters
            .entry(series_id)
            .or_insert_with(|| SeriesPriceFormatter {
                single: None,
                tickmarks: None,
            });
        entry.single = Some(Arc::new(formatter));
        self.revision = revision;
        self
    }

    /// Registers or replaces a batch price formatter for one series.
    pub fn with_tickmarks_formatter(
        mut self,
        series_id: SeriesId,
        revision: u64,
        formatter: impl Fn(&[f64]) -> Vec<String> + Send + Sync + 'static,
    ) -> Self {
        let entry = self
            .formatters
            .entry(series_id)
            .or_insert_with(|| SeriesPriceFormatter {
                single: None,
                tickmarks: None,
            });
        entry.tickmarks = Some(Arc::new(formatter));
        self.revision = revision;
        self
    }

    /// Formats one price using the formatter registered for the requested series.
    pub fn format_price(&self, series_id: SeriesId, value: f64) -> Option<String> {
        self.formatters
            .get(&series_id)
            .and_then(|formatter| formatter.single.as_ref().map(|single| single(value)))
    }

    /// Formats a batch of price ticks using the formatter registered for the requested series.
    pub fn format_tickmarks(&self, series_id: SeriesId, values: &[f64]) -> Option<Vec<String>> {
        let formatter = self.formatters.get(&series_id)?;
        if let Some(batch) = &formatter.tickmarks {
            let labels = batch(values);
            if labels.len() == values.len() {
                return Some(labels);
            }
        }
        formatter
            .single
            .as_ref()
            .map(|single| values.iter().map(|value| single(*value)).collect())
    }

    /// Returns the revision token used to invalidate cached localized output.
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// Returns whether any formatter is registered for the requested series.
    pub fn contains(&self, series_id: SeriesId) -> bool {
        self.formatters.contains_key(&series_id)
    }
}

/// Runtime localization instance combining ICU4X locale data and host-defined formatter callbacks.
pub struct ChartLocalizationRuntime {
    localization: ChartLocalization,
    formatters: ChartFormatters,
    series_price_formatters: SeriesPriceFormatters,
}

impl ChartLocalizationRuntime {
    /// Creates an empty formatter collection with no host callbacks.
    pub fn new(
        options: LocalizationOptions,
        formatters: ChartFormatters,
    ) -> Result<Self, crate::icu_localization::IcuLocalizationError> {
        Ok(Self {
            localization: ChartLocalization::new(options)?,
            formatters,
            series_price_formatters: SeriesPriceFormatters::default(),
        })
    }

    /// Attaches per-series price formatter callbacks to this localization runtime.
    pub fn with_series_price_formatters(mut self, formatters: SeriesPriceFormatters) -> Self {
        self.series_price_formatters = formatters;
        self
    }

    /// Returns the per-series price formatter registry.
    pub fn series_price_formatters(&self) -> &SeriesPriceFormatters {
        &self.series_price_formatters
    }

    /// Returns the ICU4X-backed chart localization instance.
    pub fn localization(&self) -> &ChartLocalization {
        &self.localization
    }
    /// Returns the chart-wide runtime formatter callbacks.
    pub fn formatters(&self) -> &ChartFormatters {
        &self.formatters
    }
    /// Returns the revision token used to invalidate cached localized output.
    pub fn revision(&self) -> u64 {
        self.localization.revision().rotate_left(17)
            ^ self.formatters.revision()
            ^ self.series_price_formatters.revision().rotate_left(31)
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
    fn price_tickmarks_callback_receives_complete_values_and_precedes_single_formatter() {
        let formatters = ChartFormatters::new()
            .with_price_formatter(2, |value| format!("single:{value}"))
            .with_tickmarks_price_formatter(3, |values| {
                values
                    .iter()
                    .map(|value| format!("batch:{value}"))
                    .collect()
            });
        assert_eq!(
            formatters.format_price_labels(&[1.0, 2.0], false, &[]),
            vec!["batch:1", "batch:2"]
        );
        assert_eq!(formatters.revision(), 3);
    }

    #[test]
    fn invalid_price_tickmarks_length_falls_back_to_single_formatter() {
        let formatters = ChartFormatters::new()
            .with_price_formatter(4, |value| format!("price:{value}"))
            .with_tickmarks_price_formatter(5, |_| vec!["wrong-length".to_owned()]);
        assert_eq!(
            formatters.format_price_labels(&[1.0, 2.0], false, &[]),
            vec!["price:1", "price:2"]
        );
    }

    #[test]
    fn percentage_callbacks_are_independent_from_price_callbacks() {
        let formatters = ChartFormatters::new()
            .with_price_formatter(6, |value| format!("price:{value}"))
            .with_percentage_formatter(7, |value| format!("percent:{value}%"));
        assert_eq!(
            formatters.format_price_labels(&[1.5], true, &[]),
            vec!["percent:1.5%"]
        );
        assert_eq!(formatters.revision(), 7);
    }
    #[test]
    fn series_price_formatter_callbacks_are_isolated_by_series_id() {
        let first = SeriesId::new(10);
        let second = SeriesId::new(11);
        let formatters = SeriesPriceFormatters::new()
            .with_formatter(first, 4, |value| format!("first:{value}"))
            .with_formatter(second, 5, |value| format!("second:{value}"));

        assert_eq!(
            formatters.format_price(first, 12.5).as_deref(),
            Some("first:12.5")
        );
        assert_eq!(
            formatters.format_price(second, 12.5).as_deref(),
            Some("second:12.5")
        );
        assert_eq!(formatters.format_price(SeriesId::new(12), 12.5), None);
        assert_eq!(formatters.revision(), 5);
    }

    #[test]
    fn series_tickmarks_formatter_receives_all_values_and_falls_back_on_bad_length() {
        let id = SeriesId::new(20);
        let formatters = SeriesPriceFormatters::new()
            .with_formatter(id, 1, |value| format!("single:{value}"))
            .with_tickmarks_formatter(id, 2, |values| {
                values
                    .iter()
                    .map(|value| format!("batch:{value}"))
                    .collect()
            });
        assert_eq!(
            formatters.format_tickmarks(id, &[1.0, 2.0]),
            Some(vec!["batch:1".into(), "batch:2".into()])
        );
        let invalid = SeriesPriceFormatters::new()
            .with_formatter(id, 3, |value| format!("single:{value}"))
            .with_tickmarks_formatter(id, 4, |_| vec!["wrong".into()]);
        assert_eq!(
            invalid.format_tickmarks(id, &[1.0, 2.0]),
            Some(vec!["single:1".into(), "single:2".into()])
        );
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
