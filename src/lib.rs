//! Candela is a native Rust charting library for financial and time-series data.
//!
//! The crate provides a framework-independent chart model, time and price scales,
//! interaction contracts, locale-aware formatting, and renderer-neutral scenes.
//!
//! The public API is in early development. See the repository compatibility guide
//! before relying on a feature or assuming upstream parity.

#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(rustdoc::broken_intra_doc_links)]

pub mod autoscale;
mod axes;
pub mod chart;
pub mod chart_model;
mod coordinates;
#[cfg(test)]
#[allow(dead_code)]
mod data_layer;
pub mod histogram;
pub mod hit_testing;
pub mod horizontal_viewport;
pub mod icu_localization;
pub mod interaction;
pub mod layout;
pub mod localization;
pub mod localization_runtime;
pub mod logical_range;
pub mod pane;
pub mod price_format;
pub mod price_scale;
mod price_scale_collection;
mod rendering;
pub mod scene;
pub mod series;
mod series_collection;
pub mod series_markers;
mod series_rendering;
mod tick_mark_formatter;
#[cfg(test)]
mod tick_mark_label_cache;
#[allow(dead_code)]
mod tick_marks;
pub mod time;
#[cfg(test)]
mod time_axis_labels;
#[cfg(test)]
mod time_axis_layout;
pub mod time_point;
pub mod time_scale;
pub mod vertical_viewport;

/// Convenient imports for the initial high-level chart API.
pub mod prelude {
    pub use crate::chart::{CandlestickSeriesHandle, Chart, ChartError, HistogramSeriesHandle};
    pub use crate::histogram::{HistogramPoint, HistogramPointError};
    pub use crate::series::{CandlestickPoint, CandlestickPointError, SeriesError};
    pub use crate::time_point::TimePoint;
}
/// High-level chart facade, typed series handles, and lifecycle errors.
pub use chart::{CandlestickSeriesHandle, Chart, ChartError, HistogramSeriesHandle};

/// Core chart state, model validation errors, and resolved price-axis targets.
pub use chart_model::{ChartModel, ChartModelError, PriceAxisTarget};

/// Chart-space and screen-space point types and visible index ranges.
pub use coordinates::{ChartPoint, DataPoint, ScreenPoint, VisibleRange};

/// Screen-space hit on a visible left or right price-axis column.
pub use layout::PriceAxisHit;

/// Locale configuration and date/time formatting options.
pub use localization::{ChartLocalization, LocalizationOptions};

/// Runtime formatter callbacks and their revision-aware container.
pub use localization_runtime::{
    ChartFormatters, ChartLocalizationRuntime, PercentageFormatterCallback, PriceFormatterCallback,
    SeriesPriceFormatters, TickMarkFormatterCallback, TickmarksPercentageFormatterCallback,
    TickmarksPriceFormatterCallback, TimeFormatterCallback,
};

/// Per-series price format configuration and precision helpers.
pub use price_format::{PriceFormat, PriceFormatError, PriceFormatKind, precision_by_min_move};

/// Stable pane identities and series-to-pane assignments.
pub use pane::{Pane, PaneCollection, PaneCollectionError, PaneId};

/// Price scale identity, modes, sides, and transformations.
pub use price_scale::{
    LogFormula, PriceScale, PriceScaleId, PriceScaleMode, PriceScaleSide, PriceScaleType,
};

/// Errors returned by the chart model's internal price-scale registry.
pub use price_scale_collection::PriceScaleCollectionError;

/// Renderer-neutral candle, volume, color, and vertex geometry.
pub use rendering::{
    CandleRender, HistogramBarRender, RenderColor, RenderGeometry, RenderVertex, VolumeBarRender,
    build_geometry, build_histogram_geometry,
};

/// Renderer-neutral chart scene, axis output, overlays, and invalidation state.
pub use scene::{
    ChartScene, ChartSceneConfig, ChartSceneModelError, ChartViewportSnapshot, CrosshairPriceLabel,
    HistogramRenderLayer, PriceAxisRender, RenderLayer, SeriesMarkerRender,
    SeriesMarkerTextMetrics, SeriesMarkerTextRender, SeriesRenderLayer,
};

/// Series variants and errors returned by the model's series registry.
pub use series_collection::{ChartSeries, ChartSeriesRef, SeriesCollectionError};

/// Series marker types, configuration, and marker collections.
pub use series_markers::{
    SeriesMarker, SeriesMarkerError, SeriesMarkerPosition, SeriesMarkerShape, SeriesMarkerZOrder,
    SeriesMarkers, SeriesMarkersOptions,
};

/// Styling options used when converting series into renderer-neutral output.
pub use series_rendering::SeriesRenderStyle;
