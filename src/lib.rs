#![doc = include_str!("../README.md")]

pub mod autoscale;
pub use chart_model::{ChartModel, ChartModelError};
pub mod axes;
pub mod chart_model;
pub mod coordinates;
pub mod data_layer;
pub mod histogram;
pub mod hit_testing;
pub mod horizontal_viewport;
pub mod interaction;
pub mod layout;
pub mod localization;
pub mod localization_runtime;
pub use localization::{ChartLocalization, LocalizationOptions};
pub use localization_runtime::{
    ChartFormatters, ChartLocalizationRuntime, PercentageFormatterCallback, PriceFormatterCallback,
    SeriesPriceFormatters, TickMarkFormatterCallback, TickmarksPercentageFormatterCallback,
    TickmarksPriceFormatterCallback, TimeFormatterCallback,
};
pub mod logical_range;
pub mod price_format;
pub use price_format::{PriceFormat, PriceFormatError, PriceFormatKind, precision_by_min_move};
pub mod price_scale;
pub mod price_scale_collection;
pub mod rendering;
pub mod scene;

pub mod series;
pub mod series_collection;
pub mod series_rendering;
pub mod time_axis_labels;
pub mod time_axis_layout;
pub mod time_point;
pub mod time_scale;
pub mod vertical_viewport;

pub use scene::{
    ChartScene, ChartSceneConfig, ChartSceneModelError, ChartViewportSnapshot, RenderLayer,
};
pub use series_rendering::SeriesRenderStyle;
pub mod tick_mark_formatter;
pub mod tick_mark_label_cache;
pub mod tick_marks;
pub use tick_marks::{TickMark, TickMarkSelectionRequest, TickMarks};
pub mod time;

pub use time_axis_labels::{TimeAxisLabelBuildRequest, build_time_axis_labels_with_localization};

pub mod icu_localization;
