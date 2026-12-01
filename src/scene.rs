//! Renderer-neutral chart scene composition, overlays, and viewport snapshots.

use crate::axes::{
    PriceAxisConfig, TimeAxisConfig, VolumeAxisConfig, format_price_axis_label, price_axis_ticks,
    volume_axis_ticks,
};
use crate::chart_model::ChartModel;
use crate::coordinates::{ScreenPoint, VisibleRange, screen_to_chart_point};
use crate::histogram::HistogramPoint;
use crate::horizontal_viewport::HorizontalViewport;
use crate::icu_localization::IcuDateTimeFormatter;
use crate::layout::ChartLayout;
use crate::pane::PaneId;
use crate::price_format::PriceFormat;
use crate::price_scale::PriceScaleType;
use crate::rendering::{CandleRender, HistogramBarRender, VolumeBarRender};
use crate::series::CandlestickPoint;
use crate::series::SeriesId;
use crate::series_collection::ChartSeriesRef;
use crate::series_markers::{
    SeriesMarkerPosition, SeriesMarkerShape, SeriesMarkerZOrder, SeriesMarkers,
};
use crate::series_rendering::{
    SeriesRenderContext, SeriesRenderStyle, build_candlestick_render_data_at_indices,
    build_series_render_data,
};
use crate::vertical_viewport::VerticalViewport;

#[derive(Debug, Clone, PartialEq)]
/// Immutable snapshot of horizontal and pane-specific vertical viewport state.
pub struct ChartViewportSnapshot {
    horizontal: HorizontalViewport,
    vertical: VerticalViewport,
    pane_vertical_viewports: Vec<(PaneId, VerticalViewport)>,
    series_vertical_viewports: Vec<(SeriesId, VerticalViewport)>,
}

impl ChartViewportSnapshot {
    /// Creates a viewport snapshot from the supplied horizontal and vertical viewport states.
    pub fn new(horizontal: HorizontalViewport, vertical: VerticalViewport) -> Self {
        Self {
            horizontal,
            vertical,
            pane_vertical_viewports: Vec::new(),
            series_vertical_viewports: Vec::new(),
        }
    }

    /// Adds the vertical viewport used by each non-primary pane.
    ///
    /// The primary pane continues to use the viewport passed to Self::new.
    pub fn with_pane_vertical_viewports<I>(mut self, viewports: I) -> Self
    where
        I: IntoIterator<Item = (PaneId, VerticalViewport)>,
    {
        self.pane_vertical_viewports = viewports.into_iter().collect();
        self
    }

    /// Returns the vertical viewport used by a pane, falling back to the primary viewport.
    pub fn vertical_viewport_for_pane(&self, pane_id: PaneId) -> &VerticalViewport {
        if pane_id == PaneId::PRIMARY {
            return &self.vertical;
        }
        self.pane_vertical_viewports
            .iter()
            .find(|(id, _)| *id == pane_id)
            .map_or(&self.vertical, |(_, viewport)| viewport)
    }
    /// Adds the assigned vertical viewport for each rendered series.
    pub fn with_series_vertical_viewports<I>(mut self, viewports: I) -> Self
    where
        I: IntoIterator<Item = (SeriesId, VerticalViewport)>,
    {
        self.series_vertical_viewports = viewports.into_iter().collect();
        self
    }

    /// Returns a series' assigned viewport, falling back to its pane's active viewport.
    pub fn vertical_viewport_for_series(
        &self,
        series_id: SeriesId,
        pane_id: PaneId,
    ) -> &VerticalViewport {
        self.series_vertical_viewports
            .iter()
            .find(|(id, _)| *id == series_id)
            .map_or_else(
                || self.vertical_viewport_for_pane(pane_id),
                |(_, viewport)| viewport,
            )
    }

    /// Returns the visible integer data-index range for the requested plot width.
    pub fn visible_range(&self, last_logical_index: Option<usize>, width: f64) -> VisibleRange {
        let Some(last) = last_logical_index else {
            return VisibleRange::empty();
        };
        let Some(range) = self.horizontal.visible_range(Some(last), width) else {
            return VisibleRange::empty();
        };
        let Some(indices) = range.visible_indices(last.saturating_add(1)) else {
            return VisibleRange::empty();
        };
        VisibleRange::new(*indices.start(), *indices.end())
    }

    /// Maps a fractional logical data index to a horizontal screen coordinate.
    pub fn logical_to_screen(&self, logical: f64, last: Option<usize>, width: f64) -> f64 {
        self.horizontal
            .logical_to_coordinate(logical, last, width)
            .unwrap_or(width / 2.0)
    }

    /// Returns the horizontal offset after the latest logical data point.
    pub fn right_offset(&self) -> f64 {
        self.horizontal.right_offset()
    }

    /// Returns the horizontal spacing between adjacent logical bars.
    pub fn candle_spacing(&self) -> f64 {
        self.horizontal.bar_spacing()
    }
    /// Maps a horizontal screen coordinate to a fractional logical data index.
    pub fn screen_to_logical(&self, x: f64, last: Option<usize>, width: f64) -> f64 {
        self.horizontal
            .coordinate_to_logical(x, last, width)
            .unwrap_or_default()
    }

    /// Returns horizontal zoom relative to the default bar spacing.
    pub fn zoom_x(&self) -> f64 {
        self.horizontal.bar_spacing() / crate::horizontal_viewport::DEFAULT_BAR_SPACING
    }

    /// Converts a scale-domain value into a market price.
    pub fn scale_value_to_price(&self, value: f64) -> Option<f64> {
        self.vertical
            .scale_type()
            .from_scale_value(value, self.vertical.percentage_base())
    }

    /// Converts a market price into the active scale domain.
    pub fn price_to_scale_value(&self, price: f64) -> Option<f64> {
        self.vertical.to_scale_value(price)
    }

    /// Maps a vertical screen coordinate to a market price.
    pub fn price_at_coordinate(&self, y: f64, top: f64, bottom: f64) -> Option<f64> {
        self.vertical.coordinate_to_value(y, top, bottom)
    }

    /// Maps a market price to a vertical screen coordinate.
    pub fn price_to_coordinate(&self, price: f64, top: f64, bottom: f64) -> Option<f64> {
        self.vertical.value_to_coordinate(price, top, bottom)
    }

    /// Returns the center market price of the vertical viewport.
    pub fn center_price(&self) -> f64 {
        self.vertical.center()
    }
    /// Returns the current market price range span.
    pub fn price_range(&self) -> f64 {
        self.vertical.range()
    }
    /// Returns the vertical zoom factor captured by this snapshot.
    pub fn zoom_y(&self) -> f64 {
        self.vertical.zoom()
    }
    /// Returns the vertical offset captured by this snapshot.
    pub fn offset_y(&self) -> f64 {
        self.vertical.offset()
    }
    /// Returns the price transform captured by this snapshot.
    pub fn price_scale_type(&self) -> PriceScaleType {
        self.vertical.scale_type()
    }
    /// Returns the percentage reference price, if configured.
    pub fn price_scale_percentage_base(&self) -> Option<f64> {
        self.vertical.percentage_base()
    }
    /// Returns whether the vertical price direction is inverted.
    pub fn price_scale_inverted(&self) -> bool {
        self.vertical.is_inverted()
    }
}

use crate::rendering::RenderColor;

#[derive(Debug, Clone)]
/// One formatted price-axis label and its renderer-neutral screen placement.
pub struct PriceAxisLabel {
    /// Formatted text displayed beside the price axis.
    pub text: String,
    /// Horizontal label anchor in screen pixels.
    pub x: f32,
    /// Vertical label anchor in screen pixels.
    pub y: f32,
    /// Whether the text is aligned to the right edge of its label bounds.
    pub right_aligned: bool,
    /// Text color for the label.
    pub color: RenderColor,
}

#[derive(Debug, Clone)]
/// All renderer-neutral labels, ticks, and current-price marker data for one price scale axis.
pub struct PriceAxisRender {
    /// Series whose values and formatting drive this axis.
    pub series_id: SeriesId,
    /// Pane whose vertical viewport and rectangle define this axis.
    pub pane_id: PaneId,
    /// Explicit price scale identifier, or none for a default side scale.
    pub scale_id: Option<crate::price_scale::PriceScaleId>,
    /// Visible side or overlay placement of the price scale.
    pub side: crate::price_scale::PriceScaleSide,
    /// Formatted labels positioned along the axis.
    pub labels: Vec<PriceAxisLabel>,
    /// Market prices represented by the axis ticks.
    pub tick_values: Vec<f64>,
    /// Screen-space line segments for the axis ticks.
    pub tick_marks: Vec<AxisTickMarkRender>,
    /// Current-price badge and line for this scale, when available.
    pub current_price_marker: Option<CurrentPriceMarker>,
}

#[derive(Debug, Clone)]
/// One formatted time-axis label and its screen placement.
pub struct TimeAxisLabel {
    /// Formatted time text displayed along the horizontal axis.
    pub text: String,
    /// Horizontal label anchor in screen pixels.
    pub x: f32,
    /// Vertical label anchor in screen pixels.
    pub y: f32,
    /// Text color for the label.
    pub color: RenderColor,
}

#[derive(Debug, Clone)]
/// One formatted volume-axis label and its screen placement.
pub struct VolumeAxisLabel {
    /// Formatted volume text displayed beside the volume axis.
    pub text: String,
    /// Horizontal label anchor in screen pixels.
    pub x: f32,
    /// Vertical label anchor in screen pixels.
    pub y: f32,
    /// Text color for the label.
    pub color: RenderColor,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// A line segment representing one axis tick mark in screen coordinates.
pub struct AxisTickMarkRender {
    /// Horizontal coordinate of the tick segment start.
    pub start_x: f32,
    /// Vertical coordinate of the tick segment start.
    pub start_y: f32,
    /// Horizontal coordinate of the tick segment end.
    pub end_x: f32,
    /// Vertical coordinate of the tick segment end.
    pub end_y: f32,
    /// Stroke color of the tick segment.
    pub color: RenderColor,
    /// Stroke width in screen pixels.
    pub width: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// A filled rectangular surface in screen coordinates.
pub struct SurfaceRender {
    /// Left edge of the surface in screen pixels.
    pub left: f32,
    /// Top edge of the surface in screen pixels.
    pub top: f32,
    /// Right edge of the surface in screen pixels.
    pub right: f32,
    /// Bottom edge of the surface in screen pixels.
    pub bottom: f32,
    /// Fill color of the surface.
    pub color: RenderColor,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// A renderer-neutral line segment separating chart layout regions.
pub struct DividerRender {
    /// Horizontal coordinate of the divider start.
    pub start_x: f32,
    /// Vertical coordinate of the divider start.
    pub start_y: f32,
    /// Horizontal coordinate of the divider end.
    pub end_x: f32,
    /// Vertical coordinate of the divider end.
    pub end_y: f32,
    /// Stroke color of the divider.
    pub color: RenderColor,
    /// Stroke width in screen pixels.
    pub width: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// A renderer-neutral horizontal or vertical plot grid line.
pub struct GridLineRender {
    /// Horizontal coordinate of the grid line start.
    pub start_x: f32,
    /// Vertical coordinate of the grid line start.
    pub start_y: f32,
    /// Horizontal coordinate of the grid line end.
    pub end_x: f32,
    /// Vertical coordinate of the grid line end.
    pub end_y: f32,
    /// Stroke color of the grid line.
    pub color: RenderColor,
    /// Stroke width in screen pixels.
    pub width: f32,
}

#[derive(Debug, Clone)]
/// Renderer-neutral current-price line and axis badge geometry.
pub struct CurrentPriceMarker {
    /// Market price represented by the marker.
    pub price: f64,
    /// Vertical coordinate of the price line in screen pixels.
    pub y: f32,
    /// Horizontal start coordinate of the price line.
    pub line_start_x: f32,
    /// Horizontal end coordinate of the price line.
    pub line_end_x: f32,
    /// Left edge of the axis badge.
    pub axis_marker_left: f32,
    /// Right edge of the axis badge.
    pub axis_marker_right: f32,
    /// Top edge of the axis badge.
    pub axis_marker_top: f32,
    /// Bottom edge of the axis badge.
    pub axis_marker_bottom: f32,
    /// Whether the associated visible price axis is on the left.
    pub axis_on_left: bool,
    /// Formatted market price displayed inside the badge.
    pub label: String,
    /// Badge fill color.
    pub color: RenderColor,
    /// Price line stroke color.
    pub line_color: RenderColor,
    /// Price line stroke width in screen pixels.
    pub line_width: f32,
    /// Corner radius of the axis badge in screen pixels.
    pub marker_corner_radius: u8,
    /// Badge label font size in screen pixels.
    pub label_font_size: f32,
    /// Badge label text color.
    pub label_color: RenderColor,
}

#[derive(Debug, Clone)]
/// A price badge associated with one series and its assigned price scale.
pub struct CrosshairPriceLabel {
    /// Series whose price is represented by this crosshair label.
    pub series_id: SeriesId,
    /// Explicit price scale identifier, or none for a default scale.
    pub scale_id: Option<crate::price_scale::PriceScaleId>,
    /// Market price at the crosshair coordinate.
    pub price: f64,
    /// Formatted market price displayed in the badge.
    pub label: String,
    /// Left edge of the price badge.
    pub marker_left: f32,
    /// Right edge of the price badge.
    pub marker_right: f32,
    /// Top edge of the price badge.
    pub marker_top: f32,
    /// Bottom edge of the price badge.
    pub marker_bottom: f32,
    /// Badge fill color.
    pub color: RenderColor,
}

#[derive(Debug, Clone)]
/// Renderer-neutral crosshair lines, coordinate markers, and formatted labels.
pub struct CrosshairRender {
    /// Pane containing the crosshair cursor.
    pub pane_id: PaneId,
    /// Horizontal crosshair coordinate in screen pixels.
    pub x: f32,
    /// Vertical crosshair coordinate in screen pixels.
    pub y: f32,
    /// Left edge of the plot area.
    pub plot_left: f32,
    /// Right edge of the plot area.
    pub plot_right: f32,
    /// Top edge of the plot area.
    pub plot_top: f32,
    /// Bottom edge of the plot area.
    pub plot_bottom: f32,
    /// Top edge of the vertical crosshair segment spanning the pane stack.
    pub vertical_line_top: f32,
    /// Bottom edge of the vertical crosshair segment spanning the pane stack.
    pub vertical_line_bottom: f32,
    /// Left edge of the horizontal crosshair segment in the active pane.
    pub horizontal_line_left: f32,
    /// Right edge of the horizontal crosshair segment in the active pane.
    pub horizontal_line_right: f32,
    /// Left edge of the primary price badge.
    pub price_marker_left: f32,
    /// Right edge of the primary price badge.
    pub price_marker_right: f32,
    /// Top edge of the primary price badge.
    pub price_marker_top: f32,
    /// Bottom edge of the primary price badge.
    pub price_marker_bottom: f32,
    /// Left edge of the time-axis badge.
    pub time_marker_left: f32,
    /// Right edge of the time-axis badge.
    pub time_marker_right: f32,
    /// Top edge of the time-axis badge.
    pub time_marker_top: f32,
    /// Bottom edge of the time-axis badge.
    pub time_marker_bottom: f32,
    /// Market price under the crosshair on the primary scale.
    pub price: f64,
    /// Logical data index under the crosshair.
    pub index: usize,
    /// Formatted primary-scale price label.
    pub price_label: String,
    /// Formatted price labels for all participating price scales.
    pub price_labels: Vec<CrosshairPriceLabel>,
    /// Formatted time label for the crosshair logical index.
    pub time_label: String,
    /// Crosshair line and marker base color.
    pub color: RenderColor,
    /// Crosshair line width in screen pixels.
    pub line_width: f32,
    /// Corner radius of crosshair axis badges.
    pub marker_corner_radius: u8,
    /// Font size used for crosshair axis labels.
    pub label_font_size: f32,
    /// Text color used for crosshair axis labels.
    pub label_color: RenderColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
/// Invalidation levels ordered from the least expensive refresh to a full redraw.
pub enum InvalidationReason {
    #[default]
    /// No redraw is required.
    None,
    /// Only cursor-dependent output needs to be refreshed.
    CursorOnly,
    /// Axis and overlay output needs to be refreshed.
    Overlay,
    /// Series geometry and dependent overlays need to be refreshed.
    SeriesData,
    /// Scale transforms or chart layout have changed.
    ScaleLayout,
    /// The complete chart scene needs to be rebuilt.
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
/// Describes the minimum chart rendering region that must be refreshed.
pub struct InvalidationMask {
    /// Highest invalidation level requested by the scene update.
    pub level: InvalidationReason,
}

impl InvalidationMask {
    /// Creates a mask that does not request rendering invalidation.
    pub fn none() -> Self {
        Self {
            level: InvalidationReason::None,
        }
    }

    /// Returns whether this mask requests no invalidation.
    pub fn is_none(&self) -> bool {
        self.level == InvalidationReason::None
    }

    /// Combines two masks and retains the stronger invalidation level.
    pub fn merge(self, other: Self) -> Self {
        let level = if self.level as u8 > other.level as u8 {
            self.level
        } else {
            other.level
        };
        Self { level }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time_point::TimePoint;

    fn sample_scene<'a>(
        candles: &'a [CandlestickPoint],
        volumes: &'a [HistogramPoint],
    ) -> ChartScene<'a> {
        let mut vertical = VerticalViewport::new();
        assert!(vertical.set_reference(10.0, 102.0));
        ChartScene {
            candlestick_points: candles,
            histogram_points: volumes,
            time_scale_timestamps: None,
            series_contexts: Vec::new(),
            histogram_contexts: Vec::new(),
            marker_contexts: Vec::new(),
            price_format: PriceFormat::default(),
            price_formatter_source: SeriesId::new(0),
            price_axis_counts: (0, 1),
            price_axis_contexts: Vec::new(),
            primary_price_axis_side: crate::price_scale::PriceScaleSide::Right,
            volume_format: PriceFormat::default(),
            viewport: ChartViewportSnapshot::new(HorizontalViewport::new(), vertical),
            price_range: 10.0,
            center_price: 102.0,
            price_tick_size: 0.01,
            max_volume: 1_000.0,
            candle_count: candles.len(),
            screen_width: 500.0,
            screen_height: 400.0,
            crosshair_pos: None,
            invalidation_mask: InvalidationMask::none(),
            series_style: SeriesRenderStyle::default(),
            localization: crate::localization::LocalizationOptions::default(),
        }
    }

    #[test]
    fn scene_builder_accepts_a_custom_series_style() {
        let style = SeriesRenderStyle {
            candle_width_ratio: 0.75,
            ..SeriesRenderStyle::default()
        };
        let scene = ChartScene::empty().with_series_style(style);
        assert_eq!(scene.series_style, style);
    }

    #[test]
    fn scene_series_style_flows_into_candle_and_volume_render_data() {
        let time_a = TimePoint::new(0, 60_000, 60_000).unwrap();
        let time_b = TimePoint::new(60_000, 120_000, 60_000).unwrap();
        let candles = [
            CandlestickPoint::new(time_a, 100.0, 105.0, 99.0, 103.0).unwrap(),
            CandlestickPoint::new(time_b, 103.0, 108.0, 99.0, 101.0).unwrap(),
        ];
        let volumes = [
            HistogramPoint::new(time_a, 500.0).unwrap(),
            HistogramPoint::new(time_b, 700.0).unwrap(),
        ];
        let mut scene = sample_scene(&candles, &volumes);
        scene.series_style = SeriesRenderStyle {
            bullish_color: RenderColor::rgba(1, 2, 3, 255),
            bearish_color: RenderColor::rgba(4, 5, 6, 255),
            bullish_volume_color: RenderColor::rgba(7, 8, 9, 90),
            bearish_volume_color: RenderColor::rgba(10, 11, 12, 90),
            candle_width_ratio: 0.8,
            min_candle_width: 2.0,
            max_candle_width: 30.0,
            wick_width: 2.5,
        };

        let layout = ChartLayout::compute(500.0, 400.0);
        let layer = scene.build_series_layer(&layout);

        assert_eq!(layer.candles.len(), 2);
        assert_eq!(layer.candles[0].color, scene.series_style.bullish_color);
        assert_eq!(layer.candles[1].color, scene.series_style.bearish_color);
        assert_eq!(layer.candles[0].wick_width, 2.5);
        assert_eq!(
            layer.volume_bars[0].color,
            scene.series_style.bullish_volume_color
        );
        assert_eq!(
            layer.volume_bars[1].color,
            scene.series_style.bearish_volume_color
        );
    }

    #[test]
    fn left_price_axis_scene_aligns_labels_marks_and_current_marker_to_left() {
        let time_a = TimePoint::new(0, 60_000, 60_000).unwrap();
        let time_b = TimePoint::new(60_000, 120_000, 60_000).unwrap();
        let candles = [
            CandlestickPoint::new(time_a, 100.0, 105.0, 99.0, 103.0).unwrap(),
            CandlestickPoint::new(time_b, 103.0, 108.0, 102.0, 106.0).unwrap(),
        ];
        let volumes = [
            HistogramPoint::new(time_a, 500.0).unwrap(),
            HistogramPoint::new(time_b, 700.0).unwrap(),
        ];
        let mut scene = sample_scene(&candles, &volumes);
        scene.primary_price_axis_side = crate::price_scale::PriceScaleSide::Left;
        let layout = ChartLayout::compute_with_left_price_axis(900.0, 600.0, true);

        let layer = scene.build_overlay_layer(&layout);
        assert!(layout.is_valid());
        assert!(!layer.price_axis_labels.is_empty());
        assert!(
            layer
                .price_axis_labels
                .iter()
                .all(|label| { label.right_aligned && label.x < layout.plot.left as f32 })
        );
        assert!(
            layer.price_axis_tick_marks.iter().all(|mark| {
                mark.start_x == layout.plot.left as f32 && mark.end_x < mark.start_x
            })
        );
        let marker = layer.current_price_marker.unwrap();
        assert!(marker.axis_on_left);
        assert!(marker.axis_marker_right < layout.plot.left as f32);
        assert!(marker.axis_marker_left >= layout.price_axis_left.left as f32);
        assert!(layer.surfaces.iter().any(|surface| {
            surface.left == layout.full.left as f32 && surface.right == layout.plot.left as f32
        }));
    }

    #[test]
    fn viewport_snapshot_preserves_core_axis_state_for_rendering() {
        let mut horizontal = HorizontalViewport::new();
        assert!(horizontal.set_bar_spacing(12.0));
        assert!(horizontal.set_right_offset(2.0));
        let mut vertical = VerticalViewport::new();
        assert!(vertical.set_zoom_preserving_auto_scale(1.5));
        assert!(vertical.set_offset_preserving_auto_scale(0.25));
        vertical.set_inverted(true);
        let snapshot = ChartViewportSnapshot::new(horizontal, vertical);

        assert_eq!(snapshot.candle_spacing(), 12.0);
        assert_eq!(snapshot.zoom_x(), 0.6);
        assert_eq!(snapshot.zoom_y(), 1.5);
        assert_eq!(snapshot.offset_y(), 0.25);
        assert!(snapshot.price_scale_inverted());
        let x = snapshot.logical_to_screen(10.0, Some(20), 400.0);
        assert!((snapshot.screen_to_logical(x, Some(20), 400.0) - 10.0).abs() < 1e-10);
        assert!(!snapshot.visible_range(Some(20), 400.0).is_empty());
    }

    #[test]
    fn overlay_layer_composes_all_axis_labels_and_crosshair_in_core() {
        let time_a = TimePoint::new(0, 60_000, 60_000).unwrap();
        let time_b = TimePoint::new(60_000, 120_000, 60_000).unwrap();
        let candles = [
            CandlestickPoint::new(time_a, 100.0, 105.0, 99.0, 103.0).unwrap(),
            CandlestickPoint::new(time_b, 103.0, 108.0, 102.0, 106.0).unwrap(),
        ];
        let volumes = [
            HistogramPoint::new(time_a, 500.0).unwrap(),
            HistogramPoint::new(time_b, 700.0).unwrap(),
        ];
        let mut scene = sample_scene(&candles, &volumes);
        scene.crosshair_pos = Some(ScreenPoint { x: 100.0, y: 100.0 });
        let layout = ChartLayout::compute(500.0, 400.0);

        let overlay = scene.build_overlay_layer(&layout);

        assert!(!overlay.price_axis_labels.is_empty());
        assert!(!overlay.time_axis_labels.is_empty());
        assert!(!overlay.volume_axis_labels.is_empty());
        assert!(
            overlay
                .price_axis_labels
                .iter()
                .all(|label| { label.color == RenderColor::rgba(92, 101, 114, 255) })
        );
        assert!(
            overlay
                .time_axis_labels
                .iter()
                .all(|label| { label.color == RenderColor::rgba(92, 101, 114, 255) })
        );
        assert!(
            overlay
                .volume_axis_labels
                .iter()
                .all(|label| { label.color == RenderColor::rgba(112, 120, 132, 255) })
        );
        assert!(overlay.price_axis_tick_marks.iter().all(|mark| {
            mark.color == RenderColor::rgba(191, 198, 208, 255) && mark.width == 1.0
        }));
        assert!(overlay.grid_lines.iter().all(|line| {
            line.color == RenderColor::rgba(232, 236, 242, 255) && line.width == 1.0
        }));
        assert!(
            overlay
                .price_axis_labels
                .iter()
                .all(|label| label.x == (layout.price_axis_right.left + 9.0) as f32)
        );
        assert!(
            overlay
                .volume_axis_labels
                .iter()
                .all(|label| label.x == (layout.price_axis_right.left + 9.0) as f32)
        );
        assert!(
            overlay
                .time_axis_labels
                .iter()
                .all(|label| label.y == (layout.time_axis.top + 7.0) as f32)
        );
        assert_eq!(
            overlay.price_axis_tick_marks.len(),
            overlay.price_axis_labels.len()
        );
        assert_eq!(
            overlay.time_axis_tick_marks.len(),
            overlay.time_axis_labels.len()
        );
        assert!(overlay.price_axis_tick_marks.iter().all(|mark| {
            mark.start_x.is_finite()
                && mark.start_y.is_finite()
                && mark.end_x.is_finite()
                && mark.end_y.is_finite()
                && mark.end_x > mark.start_x
                && mark.start_y == mark.end_y
        }));
        assert!(overlay.time_axis_tick_marks.iter().all(|mark| {
            mark.start_x.is_finite()
                && mark.start_y.is_finite()
                && mark.end_x.is_finite()
                && mark.end_y.is_finite()
                && mark.end_y > mark.start_y
                && mark.start_x == mark.end_x
        }));
        assert!(overlay.price_axis_labels.iter().all(|label| {
            label
                .text
                .chars()
                .any(|character| character.is_ascii_digit())
                && label.y >= layout.plot.top as f32
                && label.y <= layout.plot.bottom as f32
        }));
        assert!(overlay.time_axis_labels.iter().all(|label| {
            !label.text.is_empty()
                && label.x >= layout.plot.left as f32
                && label.x <= layout.plot.right as f32
        }));
        assert!(overlay.volume_axis_labels.iter().all(|label| {
            !label.text.is_empty()
                && label.y >= layout.volume_panel.top as f32
                && label.y <= layout.volume_panel.bottom as f32
        }));
        assert_eq!(overlay.surfaces.len(), 4);
        assert_eq!(overlay.dividers.len(), 3);
        assert!(
            overlay
                .surfaces
                .iter()
                .all(|surface| surface.left.is_finite()
                    && surface.top.is_finite()
                    && surface.right > surface.left
                    && surface.bottom > surface.top)
        );
        assert!(overlay.dividers.iter().all(|line| line.start_x.is_finite()
            && line.start_y.is_finite()
            && line.end_x.is_finite()
            && line.end_y.is_finite()
            && line.width > 0.0));
        assert!(!overlay.grid_lines.is_empty());
        assert!(overlay.grid_lines.iter().all(|line| {
            line.start_x.is_finite()
                && line.start_y.is_finite()
                && line.end_x.is_finite()
                && line.end_y.is_finite()
                && line.start_x >= layout.plot.left as f32
                && line.end_x <= layout.plot.right as f32
                && line.start_y >= layout.plot.top as f32
                && line.end_y <= layout.volume_panel.bottom as f32
        }));
        assert!(overlay.crosshair.is_some());
        let marker = overlay.current_price_marker.as_ref().unwrap();
        assert_eq!(marker.price, 106.0);
        assert!(!marker.label.is_empty());
        assert!(marker.y >= layout.plot.top as f32 && marker.y <= layout.plot.bottom as f32);
        assert_eq!(marker.line_start_x, layout.plot.left as f32);
        assert_eq!(marker.line_end_x, layout.plot.right as f32);
        assert_eq!(
            marker.axis_marker_left,
            layout.price_axis_right.left as f32 + 1.0
        );
        assert_eq!(
            marker.axis_marker_right,
            layout.price_axis_right.right as f32 - 1.0
        );
        assert_eq!(marker.axis_marker_top, marker.y - 9.0);
        assert_eq!(marker.axis_marker_bottom, marker.y + 9.0);
        assert_eq!(marker.line_color.alpha, 150);
        assert_eq!(marker.line_width, 1.0);
        assert_eq!(marker.marker_corner_radius, 2);
        assert_eq!(marker.label_font_size, 11.0);
        assert_eq!(marker.label_color, RenderColor::rgba(255, 255, 255, 255));
    }

    #[test]
    fn native_series_price_formats_reach_price_and_volume_axis_labels_and_markers() {
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();
        let candles = [CandlestickPoint::new(time, 103.0, 108.0, 102.0, 106.0).unwrap()];
        let volumes = [HistogramPoint::new(time, 1_000_000.0).unwrap()];
        let mut scene = sample_scene(&candles, &volumes);
        scene.price_format = PriceFormat::new(
            crate::price_format::PriceFormatKind::Price,
            Some(4),
            0.0001,
            None,
        )
        .unwrap();
        scene.volume_format = PriceFormat::new(
            crate::price_format::PriceFormatKind::Volume,
            Some(2),
            1.0,
            None,
        )
        .unwrap();
        scene.max_volume = 1_000_000.0;
        let layout = ChartLayout::compute(500.0, 400.0);

        let overlay = scene.build_overlay_layer(&layout);

        assert_eq!(overlay.current_price_marker.unwrap().label, "106.0000");
        assert!(
            overlay
                .price_axis_labels
                .iter()
                .all(|label| label.text.contains('.'))
        );
        assert!(
            overlay
                .volume_axis_labels
                .iter()
                .any(|label| label.text == "1M")
        );
    }
    #[test]
    fn crosshair_render_contains_core_price_and_time_labels() {
        let time_a = TimePoint::new(0, 60_000, 60_000).unwrap();
        let time_b = TimePoint::new(60_000, 120_000, 60_000).unwrap();
        let candles = [
            CandlestickPoint::new(time_a, 100.0, 105.0, 99.0, 103.0).unwrap(),
            CandlestickPoint::new(time_b, 103.0, 108.0, 102.0, 106.0).unwrap(),
        ];
        let volumes = [
            HistogramPoint::new(time_a, 500.0).unwrap(),
            HistogramPoint::new(time_b, 700.0).unwrap(),
        ];
        let mut scene = sample_scene(&candles, &volumes);
        scene.crosshair_pos = Some(ScreenPoint { x: 100.0, y: 100.0 });
        let layout = ChartLayout::compute(500.0, 400.0);
        let crosshair = scene.build_crosshair_render(&layout).unwrap();
        assert!(crosshair.price.is_finite());
        assert_eq!(crosshair.index, 0);
        assert!(!crosshair.price_label.is_empty());
        assert_eq!(crosshair.time_label, "01/01 00:00");
        assert_eq!(
            crosshair.price_marker_left,
            layout.price_axis_right.left as f32 + 1.0
        );
        assert_eq!(
            crosshair.price_marker_right,
            layout.price_axis_right.right as f32 - 1.0
        );
        assert_eq!(crosshair.plot_left, layout.plot.left as f32);
        assert_eq!(crosshair.plot_right, layout.plot.right as f32);
        assert_eq!(crosshair.plot_top, layout.plot.top as f32);
        assert_eq!(crosshair.plot_bottom, layout.volume_panel.bottom as f32);
        assert_eq!(crosshair.price_marker_top, crosshair.y - 9.0);
        assert_eq!(crosshair.price_marker_bottom, crosshair.y + 9.0);
        assert_eq!(crosshair.line_width, 1.0);
        assert_eq!(crosshair.marker_corner_radius, 2);
        assert_eq!(crosshair.label_font_size, 11.0);
        assert_eq!(crosshair.label_color, RenderColor::rgba(255, 255, 255, 255));
        assert!(crosshair.time_marker_left < crosshair.time_marker_right);
        assert!(crosshair.time_marker_top < crosshair.time_marker_bottom);
        assert!(crosshair.time_marker_left >= layout.time_axis.left as f32 - 55.0);
    }

    #[test]
    fn localized_crosshair_uses_icu4x_time_formatter() {
        let start = 1_736_957_375_000;
        let time_a = TimePoint::new(start, start + 60_000, 60_000).unwrap();
        let time_b = TimePoint::new(start + 60_000, start + 120_000, 60_000).unwrap();
        let candles = [
            CandlestickPoint::new(time_a, 100.0, 105.0, 99.0, 103.0).unwrap(),
            CandlestickPoint::new(time_b, 103.0, 108.0, 102.0, 106.0).unwrap(),
        ];
        let volumes = [
            HistogramPoint::new(time_a, 500.0).unwrap(),
            HistogramPoint::new(time_b, 700.0).unwrap(),
        ];
        let mut scene = sample_scene(&candles, &volumes);
        scene.crosshair_pos = Some(ScreenPoint { x: 100.0, y: 100.0 });
        let layout = ChartLayout::compute(500.0, 400.0);
        let formatter = IcuDateTimeFormatter::new("en-US").unwrap();

        let crosshair = scene
            .build_crosshair_render_with_formatter(&layout, Some(&formatter))
            .unwrap();
        assert!(crosshair.time_label.contains("4:09"));
        assert!(crosshair.time_label.contains("15/01"));

        let layer = scene.build_overlay_layer_with_localization(&layout, &formatter);
        assert!(layer.crosshair.unwrap().time_label.contains("4:09"));

        let localization =
            crate::localization::ChartLocalization::new(crate::localization::LocalizationOptions {
                locale: "en-US".to_owned(),
                date_format: "yyyy-MM-dd".to_owned(),
                time_visible: true,
                seconds_visible: true,
            })
            .unwrap();
        let localized = scene
            .build_crosshair_render_with_chart_localization(&layout, &localization)
            .unwrap();
        assert!(localized.time_label.starts_with("2025-01-15"));
        assert!(localized.time_label.contains("4:09:35"));
        let localized_layer =
            scene.build_overlay_layer_with_chart_localization(&layout, &localization);
        let legacy_layer = scene.build_overlay_layer(&layout);
        assert_eq!(
            localized_layer.time_axis_labels.len(),
            legacy_layer.time_axis_labels.len()
        );
        assert!(
            localized_layer
                .time_axis_labels
                .iter()
                .zip(legacy_layer.time_axis_labels.iter())
                .all(|(localized, legacy)| localized.text != legacy.text)
        );
        assert!(
            localized_layer
                .crosshair
                .unwrap()
                .time_label
                .starts_with("2025-01-15")
        );
    }
    #[test]
    fn crosshair_render_rejects_missing_or_outside_pointer() {
        let scene = ChartScene::empty();
        let layout = ChartLayout::compute(500.0, 400.0);
        assert!(scene.build_crosshair_render(&layout).is_none());

        let time = TimePoint::new(0, 60_000, 60_000).unwrap();
        let candles = [CandlestickPoint::new(time, 100.0, 105.0, 99.0, 103.0).unwrap()];
        let volumes = [HistogramPoint::new(time, 500.0).unwrap()];
        let mut scene = sample_scene(&candles, &volumes);
        scene.crosshair_pos = Some(ScreenPoint { x: -1.0, y: 100.0 });
        assert!(scene.build_crosshair_render(&layout).is_none());
    }

    #[test]
    fn invalidation_mask_merges_by_severity() {
        let cursor = InvalidationMask {
            level: InvalidationReason::CursorOnly,
        };
        let data = InvalidationMask {
            level: InvalidationReason::SeriesData,
        };

        assert_eq!(cursor.merge(data), data);
        assert_eq!(data.merge(cursor), data);
    }

    #[test]
    fn configured_overlay_uses_scene_localization_options_and_rejects_invalid_locale() {
        let layout = ChartLayout::compute(640.0, 480.0);
        let mut scene = ChartScene::empty();
        let layer = scene.build_configured_overlay_layer(&layout).unwrap();
        assert!(layer.time_axis_labels.is_empty());

        scene.set_localization_options(crate::localization::LocalizationOptions {
            locale: "not_a_locale".to_owned(),
            ..crate::localization::LocalizationOptions::default()
        });
        assert!(scene.build_configured_overlay_layer(&layout).is_err());
    }

    #[test]
    fn invalidation_mask_none_is_identity() {
        let mask = InvalidationMask {
            level: InvalidationReason::Overlay,
        };

        assert_eq!(mask.merge(InvalidationMask::none()), mask);
        assert_eq!(InvalidationMask::none().merge(mask), mask);
        assert!(InvalidationMask::none().is_none());
        assert!(!mask.is_none());
    }
}

#[derive(Debug, Clone, Default)]
/// Complete renderer-neutral output for chart series, axes, dividers, grid, markers, and crosshair.
pub struct RenderLayer {
    /// Candle body and wick geometry for visible observations.
    pub candles: Vec<CandleRender>,
    /// Independent candlestick geometry keyed by series and assigned price scale.
    pub series: Vec<SeriesRenderLayer>,
    /// Independent histogram geometry keyed by series and assigned price scale.
    pub histogram_series: Vec<HistogramRenderLayer>,
    /// Resolved series markers anchored to owning-series observations.
    pub series_markers: Vec<SeriesMarkerRender>,
    /// Volume bar geometry for visible observations.
    pub volume_bars: Vec<VolumeBarRender>,
    /// Legacy flattened price-axis labels for the primary axis.
    pub price_axis_labels: Vec<PriceAxisLabel>,
    /// Independent render output for each visible price axis.
    pub price_axes: Vec<PriceAxisRender>,
    /// Formatted time-axis labels.
    pub time_axis_labels: Vec<TimeAxisLabel>,
    /// Formatted volume-axis labels.
    pub volume_axis_labels: Vec<VolumeAxisLabel>,
    /// Legacy flattened price-axis tick segments.
    pub price_axis_tick_marks: Vec<AxisTickMarkRender>,
    /// Time-axis tick segments.
    pub time_axis_tick_marks: Vec<AxisTickMarkRender>,
    /// Filled surfaces for chart and axis backgrounds.
    pub surfaces: Vec<SurfaceRender>,
    /// Separators between plot and axis regions.
    pub dividers: Vec<DividerRender>,
    /// Horizontal and vertical plot grid lines.
    pub grid_lines: Vec<GridLineRender>,
    /// Legacy primary current-price marker, when present.
    pub current_price_marker: Option<CurrentPriceMarker>,
    /// Crosshair lines and labels, when present.
    pub crosshair: Option<CrosshairRender>,
}

#[derive(Debug, Clone)]
/// Renderer-neutral geometry generated independently for one candlestick series.
pub struct SeriesRenderLayer {
    /// Stable source series identifier.
    pub series_id: SeriesId,
    /// Pane whose rectangle and vertical viewport were used for this geometry.
    pub pane_id: PaneId,
    /// Explicit overlay scale identifier, or None for a default side scale.
    pub price_scale_id: Option<crate::price_scale::PriceScaleId>,
    /// Drawing order in the model's series collection.
    pub z_order: usize,
    /// Candlestick primitives positioned in the shared logical time domain.
    pub candles: Vec<CandleRender>,
}

#[derive(Debug, Clone)]
/// Renderer-neutral geometry generated independently for one histogram series.
pub struct HistogramRenderLayer {
    /// Stable source series identifier.
    pub series_id: SeriesId,
    /// Pane whose rectangle and vertical viewport were used for this geometry.
    pub pane_id: PaneId,
    /// Explicit overlay scale identifier, or none for a default side scale.
    pub price_scale_id: Option<crate::price_scale::PriceScaleId>,
    /// Drawing order in the model's series collection.
    pub z_order: usize,
    /// Histogram bars positioned in the shared logical time domain.
    pub bars: Vec<HistogramBarRender>,
}

/// Renderer-neutral marker instance anchored to an owning series observation.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesMarkerRender {
    /// Stable identity of the series owning this marker.
    pub series_id: SeriesId,
    /// Pane containing the marker anchor.
    pub pane_id: PaneId,
    /// Explicit price scale assigned to the owning series, when present.
    pub price_scale_id: Option<crate::price_scale::PriceScaleId>,
    /// Drawing order of the owning series.
    pub series_z_order: usize,
    /// Marker collection stacking mode.
    pub z_order: SeriesMarkerZOrder,
    /// Timestamp in UTC milliseconds.
    pub timestamp_ms: i64,
    /// Logical index in the shared time scale.
    pub logical_index: usize,
    /// Caller-defined marker identity.
    pub marker_id: Option<String>,
    /// Optional marker text.
    pub text: Option<String>,
    /// Marker shape.
    pub shape: SeriesMarkerShape,
    /// Marker position relative to the observation or explicit price.
    pub position: SeriesMarkerPosition,
    /// Marker color.
    pub color: RenderColor,
    /// Marker size multiplier.
    pub size: f64,
    /// Resolved market price used for the vertical anchor.
    pub price: f64,
    /// Horizontal screen coordinate of the owning time point, in pixels.
    pub x: f32,
    /// Vertical screen coordinate of the resolved market-price anchor, in pixels.
    pub y: f32,
    /// Nominal glyph height after applying the marker size multiplier.
    pub glyph_size: f32,
    /// Final shape-specific glyph size in screen pixels.
    pub shape_size: f32,
    /// Arrow shaft width, when the marker uses an arrow shape.
    pub arrow_base_width: Option<f32>,
    /// Spacing margin used between stacked glyphs, in screen pixels.
    pub shape_margin: f32,
    /// Vertical center of the marker glyph after position and stacking offsets.
    pub glyph_y: f32,
    /// Optional measured label rectangle, centered horizontally on the marker.
    pub text_layout: Option<SeriesMarkerTextRender>,
    /// Original position within the owning collection.
    pub collection_index: usize,
}

/// Backend-provided dimensions for a marker label, in screen pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeriesMarkerTextMetrics {
    /// Measured label width in screen pixels.
    pub width: f32,
    /// Measured label height in screen pixels.
    pub height: f32,
}

/// Renderer-neutral position and measured bounds for a marker label.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesMarkerTextRender {
    /// Label content.
    pub content: String,
    /// Left edge of the label, in screen pixels.
    pub x: f32,
    /// Vertical center of the label, in screen pixels.
    pub y: f32,
    /// Measured label width in screen pixels.
    pub width: f32,
    /// Measured label height in screen pixels.
    pub height: f32,
}

#[derive(Debug, Clone, Copy)]
struct MarkerStackOffsets {
    above: f64,
    below: f64,
}

fn ceil_odd(value: f64) -> f64 {
    let rounded = value.ceil();
    if rounded.rem_euclid(2.0) == 0.0 {
        rounded - 1.0
    } else {
        rounded
    }
}

fn ceil_even(value: f64) -> f64 {
    let rounded = value.ceil();
    if rounded.rem_euclid(2.0) == 0.0 {
        rounded
    } else {
        rounded - 1.0
    }
}

fn marker_shape_height(bar_spacing: f64) -> Option<f64> {
    if !bar_spacing.is_finite() || bar_spacing <= 0.0 {
        return None;
    }
    let clamped = bar_spacing.clamp(12.0, 30.0);
    let even = ceil_even(ceil_odd(clamped));
    even.is_finite().then_some(even)
}

fn marker_shape_margin(bar_spacing: f64) -> Option<f64> {
    if !bar_spacing.is_finite() || bar_spacing <= 0.0 {
        return None;
    }
    let clamped = bar_spacing.clamp(12.0, 30.0);
    let margin = ceil_odd(clamped * 0.1).max(3.0);
    margin.is_finite().then_some(margin)
}

fn marker_glyph_size(shape: SeriesMarkerShape, base_size: f64) -> Option<f64> {
    if base_size == 0.0 {
        return Some(0.0);
    }
    let coefficient = match shape {
        SeriesMarkerShape::Circle => 0.8,
        SeriesMarkerShape::Square => 0.7,
        SeriesMarkerShape::ArrowUp | SeriesMarkerShape::ArrowDown => 1.0,
    };
    let size = ceil_odd(base_size.max(12.0) * coefficient);
    (size.is_finite() && size <= f32::MAX as f64).then_some(size)
}

#[derive(Debug, Clone, Copy)]
struct MarkerAnchorPoint {
    timestamp_ms: i64,
    logical_index: usize,
    above_price: f64,
    below_price: f64,
    in_bar_price: f64,
}

#[derive(Debug, Clone)]
struct SeriesMarkerSceneContext<'a> {
    series_id: SeriesId,
    pane_id: PaneId,
    price_scale_id: Option<crate::price_scale::PriceScaleId>,
    series_z_order: usize,
    markers: &'a SeriesMarkers,
    points: Vec<MarkerAnchorPoint>,
    viewport: ChartViewportSnapshot,
}
#[derive(Debug, Clone)]
struct HistogramSceneContext<'a> {
    series_id: SeriesId,
    pane_id: PaneId,
    price_scale_id: Option<crate::price_scale::PriceScaleId>,
    z_order: usize,
    points: &'a [HistogramPoint],
    logical_indices: Vec<usize>,
    baseline: f64,
    viewport: ChartViewportSnapshot,
}

#[derive(Debug, Clone)]
struct SeriesSceneContext<'a> {
    series_id: SeriesId,
    pane_id: PaneId,
    price_scale_id: Option<crate::price_scale::PriceScaleId>,
    z_order: usize,
    points: &'a [CandlestickPoint],
    logical_indices: Vec<usize>,
    viewport: ChartViewportSnapshot,
}

#[derive(Debug, Clone, PartialEq)]
/// Input dimensions and display options used to compose a chart scene.
pub struct ChartSceneConfig {
    /// Desired price tick spacing in market-price units.
    pub price_tick_size: f64,
    /// Full chart width in screen pixels.
    pub screen_width: f64,
    /// Full chart height in screen pixels.
    pub screen_height: f64,
    /// Optional crosshair position in screen coordinates.
    pub crosshair_pos: Option<ScreenPoint>,
    /// Rendering invalidation level associated with this scene build.
    pub invalidation_mask: InvalidationMask,
    /// Visual style applied to candlestick and volume series.
    pub series_style: SeriesRenderStyle,
    /// Optional explicit maximum volume used to normalize histogram bars.
    pub max_volume: Option<f64>,
    /// Locale and formatting options used to generate labels.
    pub localization: crate::localization::LocalizationOptions,
}

impl Default for ChartSceneConfig {
    fn default() -> Self {
        Self {
            price_tick_size: 0.01,
            screen_width: 0.0,
            screen_height: 0.0,
            crosshair_pos: None,
            invalidation_mask: InvalidationMask::none(),
            series_style: SeriesRenderStyle::default(),
            max_volume: None,
            localization: crate::localization::LocalizationOptions::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Errors returned when the requested scene series do not match their expected kinds.
pub enum ChartSceneModelError {
    /// The requested candlestick series identifier does not exist.
    UnknownCandlestickSeries(SeriesId),
    /// The requested histogram series identifier does not exist.
    UnknownHistogramSeries(SeriesId),
    /// The requested candlestick identifier belongs to a non-candlestick series.
    ExpectedCandlestickSeries(SeriesId),
    /// The requested histogram identifier belongs to a non-histogram series.
    ExpectedHistogramSeries(SeriesId),
}

#[derive(Debug, Clone)]
pub(crate) struct PriceAxisContext {
    pub axis_index: usize,
    pub pane_id: PaneId,
    pub series_id: SeriesId,
    pub scale_id: Option<crate::price_scale::PriceScaleId>,
    pub side: crate::price_scale::PriceScaleSide,
    pub viewport: ChartViewportSnapshot,
    pub price_format: PriceFormat,
    pub last_price: Option<f64>,
}

#[derive(Debug, Clone)]
/// Renderer-neutral snapshot of chart state used to build series and overlay render layers.
pub struct ChartScene<'a> {
    candlestick_points: &'a [CandlestickPoint],
    histogram_points: &'a [HistogramPoint],
    time_scale_timestamps: Option<&'a [i64]>,
    series_contexts: Vec<SeriesSceneContext<'a>>,
    histogram_contexts: Vec<HistogramSceneContext<'a>>,
    marker_contexts: Vec<SeriesMarkerSceneContext<'a>>,
    price_format: PriceFormat,
    price_formatter_source: SeriesId,
    price_axis_counts: (usize, usize),
    price_axis_contexts: Vec<PriceAxisContext>,
    primary_price_axis_side: crate::price_scale::PriceScaleSide,
    volume_format: PriceFormat,
    viewport: ChartViewportSnapshot,
    price_range: f64,
    center_price: f64,
    price_tick_size: f64,
    max_volume: f64,
    candle_count: usize,
    screen_width: f64,
    screen_height: f64,
    crosshair_pos: Option<ScreenPoint>,
    invalidation_mask: InvalidationMask,
    series_style: SeriesRenderStyle,
    localization: crate::localization::LocalizationOptions,
}

impl<'a> ChartScene<'a> {
    /// Returns the number of visible left and right price-axis columns.
    pub const fn price_axis_counts(&self) -> (usize, usize) {
        self.price_axis_counts
    }

    /// Returns the full chart dimensions captured by this scene, in screen pixels.
    pub const fn screen_size(&self) -> (f64, f64) {
        (self.screen_width, self.screen_height)
    }

    /// Returns the invalidation level associated with this scene build.
    pub const fn invalidation_mask(&self) -> InvalidationMask {
        self.invalidation_mask
    }

    /// Builds a renderer-neutral chart scene from model state and scene configuration.
    /// Builds a renderer-neutral chart scene from model state and scene configuration.
    pub fn from_model(
        model: &'a ChartModel,
        candlestick_id: SeriesId,
        histogram_id: SeriesId,
        config: ChartSceneConfig,
    ) -> Result<Self, ChartSceneModelError> {
        let (candlestick_points, price_format) = match model.series().series(candlestick_id) {
            Some(ChartSeriesRef::Candlestick(series)) => (series.points(), series.price_format()),
            Some(ChartSeriesRef::Histogram(_)) => {
                return Err(ChartSceneModelError::ExpectedCandlestickSeries(
                    candlestick_id,
                ));
            }
            None => {
                return Err(ChartSceneModelError::UnknownCandlestickSeries(
                    candlestick_id,
                ));
            }
        };
        let shared_timestamps = model.series().time_scale().timestamps();
        let series_contexts = model
            .series()
            .iter()
            .filter_map(|series| {
                let ChartSeriesRef::Candlestick(candles) = series else {
                    return None;
                };
                let logical_indices = candles
                    .points()
                    .iter()
                    .map(|point| shared_timestamps.binary_search(&point.timestamp_ms()).ok())
                    .collect::<Option<Vec<_>>>()?;
                Some(SeriesSceneContext {
                    series_id: candles.id(),
                    pane_id: model.pane_for_series(candles.id()),
                    price_scale_id: model.price_scales().scale_for_series(candles.id()),
                    z_order: model
                        .series()
                        .series_order(candles.id())
                        .unwrap_or(usize::MAX),
                    points: candles.points(),
                    logical_indices,
                    viewport: ChartViewportSnapshot::new(
                        *model.horizontal_viewport(),
                        *model.vertical_viewport_for_series(candles.id()),
                    ),
                })
            })
            .collect::<Vec<_>>();
        let histogram_contexts = model
            .series()
            .iter()
            .filter_map(|series| {
                let ChartSeriesRef::Histogram(histogram) = series else {
                    return None;
                };
                let is_paired_volume = histogram.id() == histogram_id
                    && histogram.points().len() == candlestick_points.len()
                    && histogram
                        .points()
                        .iter()
                        .zip(candlestick_points)
                        .all(|(volume, candle)| volume.timestamp_ms() == candle.timestamp_ms());
                if is_paired_volume {
                    // The designated paired histogram is rendered in the volume panel below.
                    // Keep independent histogram series in their assigned price panes only.
                    return None;
                }
                let logical_indices = histogram
                    .points()
                    .iter()
                    .map(|point| shared_timestamps.binary_search(&point.timestamp_ms()).ok())
                    .collect::<Option<Vec<_>>>()?;
                Some(HistogramSceneContext {
                    series_id: histogram.id(),
                    pane_id: model.pane_for_series(histogram.id()),
                    price_scale_id: model.price_scales().scale_for_series(histogram.id()),
                    z_order: model
                        .series()
                        .series_order(histogram.id())
                        .unwrap_or(usize::MAX),
                    points: histogram.points(),
                    logical_indices,
                    baseline: histogram.baseline().unwrap_or(0.0),
                    viewport: ChartViewportSnapshot::new(
                        *model.horizontal_viewport(),
                        *model.vertical_viewport_for_series(histogram.id()),
                    ),
                })
            })
            .collect::<Vec<_>>();
        let price_formatter_source = model
            .resolved_price_format_source(candlestick_id)
            .unwrap_or(candlestick_id);
        let price_format = model
            .resolved_price_format(candlestick_id)
            .unwrap_or(price_format);
        let (histogram_points, volume_format) = match model.series().series(histogram_id) {
            Some(ChartSeriesRef::Histogram(series)) => (series.points(), series.price_format()),
            Some(ChartSeriesRef::Candlestick(_)) => {
                return Err(ChartSceneModelError::ExpectedHistogramSeries(histogram_id));
            }
            None => return Err(ChartSceneModelError::UnknownHistogramSeries(histogram_id)),
        };
        let max_volume = config.max_volume.unwrap_or_else(|| {
            histogram_points
                .iter()
                .map(|point| point.value())
                .fold(0.0_f64, f64::max)
        });

        let mut price_axis_contexts = Vec::new();
        for pane in model.panes().panes() {
            let pane_id = pane.id();
            let (left_axis_targets, right_axis_targets) =
                model.price_axis_series_targets_for_pane(pane_id).unwrap();
            let axis_targets = left_axis_targets
                .iter()
                .enumerate()
                .map(|(axis_index, target)| {
                    (axis_index, target, crate::price_scale::PriceScaleSide::Left)
                })
                .chain(
                    right_axis_targets
                        .iter()
                        .enumerate()
                        .map(|(axis_index, target)| {
                            (
                                axis_index,
                                target,
                                crate::price_scale::PriceScaleSide::Right,
                            )
                        }),
                );
            for (axis_index, target, side) in axis_targets {
                let series_id = match target {
                    Some(series_id) => *series_id,
                    None => match model.default_price_axis_series_for_pane(pane_id, side) {
                        Some(series_id) => series_id,
                        None => continue,
                    },
                };
                let Some(series) = model.series().series(series_id) else {
                    continue;
                };
                let viewport = *model.vertical_viewport_for_series(series_id);
                let last_price = match series {
                    ChartSeriesRef::Candlestick(series) => {
                        series.points().last().map(|point| point.close())
                    }
                    ChartSeriesRef::Histogram(series) => {
                        series.points().last().map(|point| point.value())
                    }
                };
                price_axis_contexts.push(PriceAxisContext {
                    axis_index,
                    pane_id,
                    series_id,
                    scale_id: model.price_scales().scale_for_series(series_id),
                    side: model.price_axis_side_for_series(series_id),
                    viewport: ChartViewportSnapshot::new(*model.horizontal_viewport(), viewport),
                    price_format: model
                        .resolved_price_format(series_id)
                        .unwrap_or_else(|| series.price_format()),
                    last_price,
                });
            }
        }

        let marker_contexts = model
            .series()
            .iter()
            .filter_map(|series| {
                let series_id = series.id();
                let markers = model.series_markers(series_id)?;
                let pane_id = model.pane_for_series(series_id);
                let price_scale_id = model.price_scales().scale_for_series(series_id);
                let series_z_order = model.series().series_order(series_id).unwrap_or(usize::MAX);
                let points = match series {
                    ChartSeriesRef::Candlestick(candles) => candles
                        .points()
                        .iter()
                        .filter_map(|point| {
                            let logical_index = shared_timestamps
                                .binary_search(&point.timestamp_ms())
                                .ok()?;
                            Some(MarkerAnchorPoint {
                                timestamp_ms: point.timestamp_ms(),
                                logical_index,
                                above_price: point.high(),
                                below_price: point.low(),
                                in_bar_price: point.close(),
                            })
                        })
                        .collect(),
                    ChartSeriesRef::Histogram(histogram) => histogram
                        .points()
                        .iter()
                        .filter_map(|point| {
                            let logical_index = shared_timestamps
                                .binary_search(&point.timestamp_ms())
                                .ok()?;
                            Some(MarkerAnchorPoint {
                                timestamp_ms: point.timestamp_ms(),
                                logical_index,
                                above_price: point.value(),
                                below_price: point.value(),
                                in_bar_price: point.value(),
                            })
                        })
                        .collect(),
                };
                Some(SeriesMarkerSceneContext {
                    series_id,
                    pane_id,
                    price_scale_id,
                    series_z_order,
                    markers,
                    points,
                    viewport: ChartViewportSnapshot::new(
                        *model.horizontal_viewport(),
                        *model.vertical_viewport_for_series(series_id),
                    ),
                })
            })
            .collect::<Vec<_>>();
        // Match the first active axis context selected by crosshair rendering for each pane.
        let pane_vertical_viewports = price_axis_contexts
            .iter()
            .filter(|context| context.pane_id != PaneId::PRIMARY)
            .map(|context| {
                (
                    context.pane_id,
                    *context.viewport.vertical_viewport_for_pane(PaneId::PRIMARY),
                )
            })
            .collect::<Vec<_>>();

        let series_vertical_viewports = series_contexts
            .iter()
            .map(|context| {
                (
                    context.series_id,
                    *context.viewport.vertical_viewport_for_pane(PaneId::PRIMARY),
                )
            })
            .chain(histogram_contexts.iter().map(|context| {
                (
                    context.series_id,
                    *context.viewport.vertical_viewport_for_pane(PaneId::PRIMARY),
                )
            }))
            .collect::<Vec<_>>();
        Ok(Self {
            candlestick_points,
            histogram_points,
            time_scale_timestamps: Some(shared_timestamps),
            series_contexts,
            histogram_contexts,
            marker_contexts,
            price_format,
            price_formatter_source,
            price_axis_counts: model.price_axis_counts_for_panes(),
            price_axis_contexts,
            primary_price_axis_side: model.price_axis_side_for_series(candlestick_id),
            volume_format,
            viewport: ChartViewportSnapshot::new(
                *model.horizontal_viewport(),
                *model.vertical_viewport_for_series(candlestick_id),
            )
            .with_pane_vertical_viewports(pane_vertical_viewports)
            .with_series_vertical_viewports(series_vertical_viewports),
            price_range: model.vertical_viewport_for_series(candlestick_id).range(),
            center_price: model.vertical_viewport_for_series(candlestick_id).center(),
            price_tick_size: config.price_tick_size,
            max_volume,
            candle_count: model.series().time_scale().len(),
            screen_width: config.screen_width,
            screen_height: config.screen_height,
            crosshair_pos: config.crosshair_pos,
            invalidation_mask: config.invalidation_mask,
            series_style: config.series_style,
            localization: config.localization,
        })
    }

    #[must_use]
    /// Returns the scene with the supplied series rendering style.
    pub fn with_series_style(mut self, style: SeriesRenderStyle) -> Self {
        self.series_style = style;
        self
    }

    /// Replaces the series rendering style used by subsequent layer builds.
    pub fn set_series_style(&mut self, style: SeriesRenderStyle) {
        self.series_style = style;
    }

    /// Creates an empty scene with no data or overlays.
    pub fn empty() -> Self {
        Self {
            candlestick_points: &[],
            histogram_points: &[],
            time_scale_timestamps: None,
            series_contexts: Vec::new(),
            histogram_contexts: Vec::new(),
            marker_contexts: Vec::new(),
            price_format: PriceFormat::default(),
            price_formatter_source: SeriesId::new(0),
            price_axis_counts: (0, 1),
            price_axis_contexts: Vec::new(),
            primary_price_axis_side: crate::price_scale::PriceScaleSide::Right,
            volume_format: PriceFormat::default(),
            viewport: ChartViewportSnapshot::new(
                HorizontalViewport::new(),
                VerticalViewport::new(),
            ),
            price_range: 0.0,
            center_price: 0.0,
            price_tick_size: 0.01,
            max_volume: 0.0,
            candle_count: 0,
            screen_width: 0.0,
            screen_height: 0.0,
            crosshair_pos: None,
            invalidation_mask: InvalidationMask::none(),
            series_style: SeriesRenderStyle::default(),
            localization: crate::localization::LocalizationOptions::default(),
        }
    }
}

impl<'a> Default for ChartScene<'a> {
    fn default() -> Self {
        Self::empty()
    }
}

impl ChartScene<'_> {
    /// Builds axis, grid, divider, marker, and crosshair render output.
    pub fn build_overlay_layer(&self, layout: &ChartLayout) -> RenderLayer {
        if !layout.is_valid() {
            return RenderLayer::default();
        }

        let left_price_axis_present = !layout.left_price_axes.is_empty();
        let primary_pane_rect = layout.pane_rect(PaneId::PRIMARY).unwrap_or(layout.plot);
        let primary_axis_on_left =
            self.primary_price_axis_side == crate::price_scale::PriceScaleSide::Left;
        let primary_axis_rect = if primary_axis_on_left {
            layout.left_price_axis(0).unwrap_or(layout.price_axis_left)
        } else {
            layout
                .right_price_axis(0)
                .unwrap_or(layout.price_axis_right)
        };
        let price_ticks = price_axis_ticks(PriceAxisConfig {
            top: primary_pane_rect.top,
            bottom: primary_pane_rect.bottom,
            center_price: self.center_price,
            offset: self.viewport.offset_y(),
            price_range: self.price_range,
            zoom: self.viewport.zoom_y(),
            minimum_tick: self.price_format.resolved_min_move(),
            scale_type: self.viewport.price_scale_type(),
            inverted: self.viewport.price_scale_inverted(),
            percentage_base: self.viewport.price_scale_percentage_base(),
        });
        let time_ticks = self.build_time_axis_ticks(TimeAxisConfig {
            left: layout.plot.left,
            right: layout.plot.right,
            logical_count: self.candle_count,
        });
        let volume_ticks = volume_axis_ticks(VolumeAxisConfig {
            top: layout.volume_panel.top,
            bottom: layout.volume_panel.bottom,
            max_volume: self.max_volume,
        });

        let price_axis_labels: Vec<_> = price_ticks
            .into_iter()
            .map(|tick| {
                let value = if self.viewport.price_scale_type() == PriceScaleType::Percentage {
                    tick.scale_value
                } else {
                    tick.value
                };
                let fallback = format_price_axis_label(
                    value,
                    tick.label_step,
                    self.price_tick_size,
                    self.viewport.price_scale_type(),
                );
                let text = if self.viewport.price_scale_type() == PriceScaleType::Percentage {
                    fallback
                } else {
                    self.price_format.format(value).unwrap_or(fallback)
                };
                PriceAxisLabel {
                    text,
                    x: if primary_axis_on_left {
                        (primary_axis_rect.right - 9.0) as f32
                    } else {
                        (primary_axis_rect.left + 9.0) as f32
                    },
                    y: tick.coordinate as f32,
                    right_aligned: primary_axis_on_left,
                    color: RenderColor::rgba(92, 101, 114, 255),
                }
            })
            .collect();
        let time_axis_labels: Vec<_> = time_ticks
            .into_iter()
            .map(|tick| TimeAxisLabel {
                text: tick.label,
                x: tick.coordinate as f32,
                y: (layout.time_axis.top + 7.0) as f32,
                color: RenderColor::rgba(92, 101, 114, 255),
            })
            .collect();
        let volume_axis_labels = volume_ticks
            .into_iter()
            .map(|tick| VolumeAxisLabel {
                text: self.volume_format.format(tick.value).unwrap_or(tick.label),
                x: (layout.price_axis_right.left + 9.0) as f32,
                y: tick.coordinate as f32,
                color: RenderColor::rgba(112, 120, 132, 255),
            })
            .collect();
        let price_axis_tick_marks = price_axis_labels
            .iter()
            .filter(|tick| {
                tick.y >= primary_pane_rect.top as f32 && tick.y <= primary_pane_rect.bottom as f32
            })
            .map(|tick| AxisTickMarkRender {
                start_x: if primary_axis_on_left {
                    primary_pane_rect.left as f32
                } else {
                    primary_pane_rect.right as f32
                },
                start_y: tick.y,
                end_x: if primary_axis_on_left {
                    (primary_pane_rect.left - 5.0) as f32
                } else {
                    (primary_pane_rect.right + 5.0) as f32
                },
                end_y: tick.y,
                color: RenderColor::rgba(191, 198, 208, 255),
                width: 1.0,
            })
            .collect();
        let price_axes: Vec<PriceAxisRender> = self
            .price_axis_contexts
            .iter()
            .filter_map(|context| {
                let pane_rect = layout.pane_rect(context.pane_id)?;
                let axis_index = context.axis_index;
                let rect = match context.side {
                    crate::price_scale::PriceScaleSide::Left => layout.left_price_axis(axis_index),
                    crate::price_scale::PriceScaleSide::Right => {
                        layout.right_price_axis(axis_index)
                    }
                    crate::price_scale::PriceScaleSide::Overlay => None,
                }?;
                let viewport = context.viewport.clone();
                let scale_type = viewport.price_scale_type();
                let ticks = price_axis_ticks(PriceAxisConfig {
                    top: pane_rect.top,
                    bottom: pane_rect.bottom,
                    center_price: viewport.center_price(),
                    offset: viewport.offset_y(),
                    price_range: viewport.price_range(),
                    zoom: viewport.zoom_y(),
                    minimum_tick: context.price_format.resolved_min_move(),
                    scale_type,
                    inverted: viewport.price_scale_inverted(),
                    percentage_base: viewport.price_scale_percentage_base(),
                });
                let labels: Vec<_> = ticks
                    .iter()
                    .map(|tick| {
                        let value = if scale_type == PriceScaleType::Percentage {
                            tick.scale_value
                        } else {
                            tick.value
                        };
                        let fallback = format_price_axis_label(
                            value,
                            tick.label_step,
                            self.price_tick_size,
                            scale_type,
                        );
                        PriceAxisLabel {
                            text: if scale_type == PriceScaleType::Percentage {
                                fallback
                            } else {
                                context.price_format.format(value).unwrap_or(fallback)
                            },
                            x: if context.side == crate::price_scale::PriceScaleSide::Left {
                                (rect.right - 9.0) as f32
                            } else {
                                (rect.left + 9.0) as f32
                            },
                            y: tick.coordinate as f32,
                            right_aligned: context.side == crate::price_scale::PriceScaleSide::Left,
                            color: RenderColor::rgba(92, 101, 114, 255),
                        }
                    })
                    .collect();
                let tick_marks = labels
                    .iter()
                    .filter(|tick| {
                        tick.y >= pane_rect.top as f32 && tick.y <= pane_rect.bottom as f32
                    })
                    .map(|tick| {
                        let left = context.side == crate::price_scale::PriceScaleSide::Left;
                        AxisTickMarkRender {
                            start_x: if left {
                                pane_rect.left as f32
                            } else {
                                pane_rect.right as f32
                            },
                            start_y: tick.y,
                            end_x: if left {
                                (pane_rect.left - 5.0) as f32
                            } else {
                                (pane_rect.right + 5.0) as f32
                            },
                            end_y: tick.y,
                            color: RenderColor::rgba(191, 198, 208, 255),
                            width: 1.0,
                        }
                    })
                    .collect();
                let current_price_marker = context.last_price.and_then(|price| {
                    let y = viewport.price_to_coordinate(price, pane_rect.top, pane_rect.bottom)?;
                    if !y.is_finite() || y < pane_rect.top || y > pane_rect.bottom {
                        return None;
                    }
                    let scale_value = viewport.price_to_scale_value(price)?;
                    let label_value = if scale_type == PriceScaleType::Percentage {
                        scale_value
                    } else {
                        price
                    };
                    let color = RenderColor::rgba(8, 153, 129, 255);
                    Some(CurrentPriceMarker {
                        price,
                        y: y as f32,
                        line_start_x: pane_rect.left as f32,
                        line_end_x: pane_rect.right as f32,
                        axis_marker_left: rect.left as f32 + 1.0,
                        axis_marker_right: rect.right as f32 - 1.0,
                        axis_marker_top: y as f32 - 9.0,
                        axis_marker_bottom: y as f32 + 9.0,
                        axis_on_left: context.side == crate::price_scale::PriceScaleSide::Left,
                        label: if scale_type == PriceScaleType::Percentage {
                            format_price_axis_label(
                                label_value,
                                self.price_tick_size,
                                self.price_tick_size,
                                scale_type,
                            )
                        } else {
                            context.price_format.format(label_value).unwrap_or_else(|| {
                                format_price_axis_label(
                                    label_value,
                                    self.price_tick_size,
                                    self.price_tick_size,
                                    scale_type,
                                )
                            })
                        },
                        color,
                        line_color: RenderColor::rgba(color.red, color.green, color.blue, 150),
                        line_width: 1.0,
                        marker_corner_radius: 2,
                        label_font_size: 11.0,
                        label_color: RenderColor::rgba(255, 255, 255, 255),
                    })
                });
                Some(PriceAxisRender {
                    series_id: context.series_id,
                    pane_id: context.pane_id,
                    scale_id: context.scale_id,
                    side: context.side,
                    labels,
                    tick_values: ticks
                        .iter()
                        .map(|tick| {
                            if scale_type == PriceScaleType::Percentage {
                                tick.scale_value
                            } else {
                                tick.value
                            }
                        })
                        .collect(),
                    tick_marks,
                    current_price_marker,
                })
            })
            .collect();
        let time_axis_tick_marks = time_axis_labels
            .iter()
            .filter(|tick| tick.x >= layout.plot.left as f32 && tick.x <= layout.plot.right as f32)
            .map(|tick| AxisTickMarkRender {
                start_x: tick.x,
                start_y: layout.time_axis.top as f32,
                end_x: tick.x,
                end_y: (layout.time_axis.top + 5.0) as f32,
                color: RenderColor::rgba(191, 198, 208, 255),
                width: 1.0,
            })
            .collect();
        let surface = |rect: crate::layout::Rect, color: [u8; 4]| SurfaceRender {
            left: rect.left as f32,
            top: rect.top as f32,
            right: rect.right as f32,
            bottom: rect.bottom as f32,
            color: RenderColor {
                red: color[0],
                green: color[1],
                blue: color[2],
                alpha: color[3],
            },
        };
        let divider_color = RenderColor {
            red: 220,
            green: 225,
            blue: 232,
            alpha: 255,
        };
        let divider = |start_x, start_y, end_x, end_y| DividerRender {
            start_x: start_x as f32,
            start_y: start_y as f32,
            end_x: end_x as f32,
            end_y: end_y as f32,
            color: divider_color,
            width: 1.0,
        };
        let mut surfaces = vec![
            surface(layout.full, [255, 255, 255, 255]),
            surface(layout.volume_panel, [252, 253, 255, 255]),
            surface(
                crate::layout::Rect::new(
                    layout.price_axis_right.left,
                    layout.plot.top,
                    layout.full.right,
                    layout.volume_panel.bottom,
                ),
                [249, 250, 252, 255],
            ),
            surface(layout.time_axis, [249, 250, 252, 255]),
        ];
        if left_price_axis_present {
            surfaces.push(surface(
                crate::layout::Rect::new(
                    layout.full.left,
                    layout.plot.top,
                    layout.plot.left,
                    layout.volume_panel.bottom,
                ),
                [249, 250, 252, 255],
            ));
        }
        let mut dividers = vec![
            divider(
                layout.plot.right,
                layout.plot.top,
                layout.plot.right,
                layout.volume_panel.bottom,
            ),
            divider(
                layout.plot.left,
                layout.plot.bottom,
                layout.full.right,
                layout.plot.bottom,
            ),
            divider(
                layout.plot.left,
                layout.volume_panel.bottom,
                layout.full.right,
                layout.volume_panel.bottom,
            ),
        ];
        if left_price_axis_present {
            dividers.push(divider(
                layout.plot.left,
                layout.plot.top,
                layout.plot.left,
                layout.volume_panel.bottom,
            ));
        }
        for axis in &layout.left_price_axes {
            if axis.left > layout.full.left {
                dividers.push(divider(
                    axis.left,
                    layout.plot.top,
                    axis.left,
                    layout.volume_panel.bottom,
                ));
            }
        }
        for axis in &layout.right_price_axes {
            if axis.right < layout.full.right {
                dividers.push(divider(
                    axis.right,
                    layout.plot.top,
                    axis.right,
                    layout.volume_panel.bottom,
                ));
            }
        }
        for pane in &layout.additional_panes {
            dividers.push(divider(
                layout.plot.left,
                pane.rect.top,
                layout.plot.right,
                pane.rect.top,
            ));
        }
        let mut grid_lines = Vec::with_capacity(
            price_axes
                .iter()
                .map(|axis| axis.labels.len())
                .sum::<usize>()
                + time_axis_labels.len(),
        );
        let mut emitted_price_grid_lines = Vec::new();
        for axis in &price_axes {
            let Some(pane_rect) = layout.pane_rect(axis.pane_id) else {
                continue;
            };
            for tick in &axis.labels {
                if tick.y < pane_rect.top as f32 || tick.y > pane_rect.bottom as f32 {
                    continue;
                }
                let key = (axis.pane_id, tick.y.round() as i32);
                if emitted_price_grid_lines.contains(&key) {
                    continue;
                }
                emitted_price_grid_lines.push(key);
                grid_lines.push(GridLineRender {
                    start_x: pane_rect.left as f32,
                    start_y: tick.y,
                    end_x: pane_rect.right as f32,
                    end_y: tick.y,
                    color: RenderColor::rgba(232, 236, 242, 255),
                    width: 1.0,
                });
            }
        }
        for tick in &time_axis_labels {
            if tick.x >= layout.plot.left as f32 && tick.x <= layout.plot.right as f32 {
                grid_lines.push(GridLineRender {
                    start_x: tick.x,
                    start_y: layout.plot.top as f32,
                    end_x: tick.x,
                    end_y: layout.volume_panel.bottom as f32,
                    color: RenderColor::rgba(232, 236, 242, 255),
                    width: 1.0,
                });
            }
        }
        RenderLayer {
            price_axis_labels,
            price_axes,
            time_axis_labels,
            volume_axis_labels,
            price_axis_tick_marks,
            time_axis_tick_marks,
            surfaces,
            dividers,
            grid_lines,
            current_price_marker: self.build_current_price_marker(layout),
            crosshair: self.build_crosshair_render(layout),
            ..RenderLayer::default()
        }
    }

    fn build_time_axis_ticks(&self, config: TimeAxisConfig) -> Vec<crate::axes::TimeAxisTick> {
        let fallback_timestamps;
        let timestamps = if let Some(timestamps) = self.time_scale_timestamps {
            timestamps
        } else {
            fallback_timestamps = self
                .candlestick_points
                .iter()
                .map(|point| point.timestamp_ms())
                .collect::<Vec<_>>();
            &fallback_timestamps
        };
        crate::axes::time_axis_ticks(config, &self.viewport, timestamps)
    }

    /// Builds overlay output using the supplied axis and localization configuration.
    pub fn build_configured_overlay_layer(
        &self,
        layout: &ChartLayout,
    ) -> Result<RenderLayer, crate::icu_localization::IcuLocalizationError> {
        let localization = crate::localization::ChartLocalization::new(self.localization.clone())?;
        Ok(self.build_overlay_layer_with_chart_localization(layout, &localization))
    }

    /// Builds overlay output using host-provided runtime formatter callbacks.
    pub fn build_overlay_layer_with_runtime(
        &self,
        layout: &ChartLayout,
        runtime: &crate::localization_runtime::ChartLocalizationRuntime,
    ) -> RenderLayer {
        let localization = runtime.localization();
        let mut layer = self.build_overlay_layer_with_chart_localization(layout, localization);
        let ticks = self.build_time_axis_ticks(TimeAxisConfig {
            left: layout.plot.left,
            right: layout.plot.right,
            logical_count: self.candle_count,
        });
        for (label, tick) in layer.time_axis_labels.iter_mut().zip(ticks.iter()) {
            let mark_type = crate::tick_mark_formatter::tick_mark_type(
                tick.weight,
                crate::tick_mark_formatter::TickMarkFormatOptions {
                    time_visible: localization.options().time_visible,
                    seconds_visible: localization.options().seconds_visible,
                },
            );
            label.text =
                runtime
                    .formatters()
                    .format_tick_mark(tick.timestamp_ms, mark_type, localization);
        }
        let price_ticks = price_axis_ticks(PriceAxisConfig {
            top: layout.plot.top,
            bottom: layout.plot.bottom,
            center_price: self.center_price,
            offset: self.viewport.offset_y(),
            price_range: self.price_range,
            zoom: self.viewport.zoom_y(),
            minimum_tick: self.price_format.resolved_min_move(),
            scale_type: self.viewport.price_scale_type(),
            inverted: self.viewport.price_scale_inverted(),
            percentage_base: self.viewport.price_scale_percentage_base(),
        });
        let percentage = self.viewport.price_scale_type() == PriceScaleType::Percentage;
        let values: Vec<f64> = price_ticks
            .iter()
            .map(|tick| {
                if percentage {
                    tick.scale_value
                } else {
                    tick.value
                }
            })
            .collect();
        let fallback: Vec<String> = layer
            .price_axis_labels
            .iter()
            .map(|label| label.text.clone())
            .collect();
        let labels = runtime
            .formatters()
            .format_price_labels(&values, percentage, &fallback);
        for (label, formatted) in layer.price_axis_labels.iter_mut().zip(labels) {
            label.text = formatted;
        }
        let series_formatters = runtime.series_price_formatters();
        if !percentage
            && !runtime.formatters().has_price_formatter()
            && !runtime.formatters().has_tickmarks_price_formatter()
            && let Some(labels) =
                series_formatters.format_tickmarks(self.price_formatter_source, &values)
        {
            for (label, formatted) in layer.price_axis_labels.iter_mut().zip(labels) {
                label.text = formatted;
            }
        }
        for axis in &mut layer.price_axes {
            let Some(context) = self
                .price_axis_contexts
                .iter()
                .find(|context| context.series_id == axis.series_id)
            else {
                continue;
            };
            let percentage = context.viewport.price_scale_type() == PriceScaleType::Percentage;
            let fallback: Vec<String> =
                axis.labels.iter().map(|label| label.text.clone()).collect();
            let labels =
                runtime
                    .formatters()
                    .format_price_labels(&axis.tick_values, percentage, &fallback);
            for (label, formatted) in axis.labels.iter_mut().zip(labels) {
                label.text = formatted;
            }
            if !percentage
                && !runtime.formatters().has_price_formatter()
                && !runtime.formatters().has_tickmarks_price_formatter()
                && let Some(labels) =
                    series_formatters.format_tickmarks(axis.series_id, &axis.tick_values)
            {
                for (label, formatted) in axis.labels.iter_mut().zip(labels) {
                    label.text = formatted;
                }
            }
            if let Some(marker) = axis.current_price_marker.as_mut() {
                let value = if percentage {
                    context
                        .viewport
                        .price_to_scale_value(marker.price)
                        .unwrap_or(marker.price)
                } else {
                    marker.price
                };
                let fallback = vec![marker.label.clone()];
                marker.label = runtime
                    .formatters()
                    .format_price_labels(&[value], percentage, &fallback)
                    .into_iter()
                    .next()
                    .unwrap_or_default();
                if !percentage && !runtime.formatters().has_price_formatter() {
                    marker.label = series_formatters
                        .format_price(axis.series_id, value)
                        .unwrap_or(marker.label.clone());
                }
            }
        }
        if let Some(marker) = layer.current_price_marker.as_mut() {
            let marker_value = if percentage {
                self.viewport
                    .price_to_scale_value(marker.price)
                    .unwrap_or(marker.price)
            } else {
                marker.price
            };
            let fallback = vec![marker.label.clone()];
            marker.label = runtime
                .formatters()
                .format_price_labels(&[marker_value], percentage, &fallback)
                .into_iter()
                .next()
                .unwrap_or_default();
            if !percentage && !runtime.formatters().has_price_formatter() {
                marker.label = series_formatters
                    .format_price(self.price_formatter_source, marker_value)
                    .unwrap_or(marker.label.clone());
            }
        }
        layer.crosshair = self.build_crosshair_render_with_time_formatter(layout, |timestamp| {
            runtime
                .formatters()
                .format_time(timestamp, localization)
                .ok()
        });
        if let Some(crosshair) = layer.crosshair.as_mut() {
            for price_label in &mut crosshair.price_labels {
                let Some(context) = self
                    .price_axis_contexts
                    .iter()
                    .find(|context| context.series_id == price_label.series_id)
                else {
                    continue;
                };
                let percentage = context.viewport.price_scale_type() == PriceScaleType::Percentage;
                let value = if percentage {
                    context
                        .viewport
                        .price_to_scale_value(price_label.price)
                        .unwrap_or(price_label.price)
                } else {
                    price_label.price
                };
                let fallback = vec![price_label.label.clone()];
                price_label.label = runtime
                    .formatters()
                    .format_price_labels(&[value], percentage, &fallback)
                    .into_iter()
                    .next()
                    .unwrap_or_default();
                if !percentage && !runtime.formatters().has_price_formatter() {
                    price_label.label = series_formatters
                        .format_price(price_label.series_id, value)
                        .unwrap_or(price_label.label.clone());
                }
            }
            let value = if percentage {
                self.viewport
                    .price_to_scale_value(crosshair.price)
                    .unwrap_or(crosshair.price)
            } else {
                crosshair.price
            };
            let fallback = vec![crosshair.price_label.clone()];
            crosshair.price_label = runtime
                .formatters()
                .format_price_labels(&[value], percentage, &fallback)
                .into_iter()
                .next()
                .unwrap_or_default();
            if !percentage && !runtime.formatters().has_price_formatter() {
                crosshair.price_label = series_formatters
                    .format_price(self.price_formatter_source, value)
                    .unwrap_or(crosshair.price_label.clone());
            }
        }
        layer
    }
    /// Replaces locale and formatting options used by subsequent scene builds.
    pub fn set_localization_options(&mut self, options: crate::localization::LocalizationOptions) {
        self.localization = options;
    }

    /// Builds overlay output using the supplied chart localization instance.
    pub fn build_overlay_layer_with_chart_localization(
        &self,
        layout: &ChartLayout,
        localization: &crate::localization::ChartLocalization,
    ) -> RenderLayer {
        let mut layer = self.build_overlay_layer(layout);
        let ticks = self.build_time_axis_ticks(TimeAxisConfig {
            left: layout.plot.left,
            right: layout.plot.right,
            logical_count: self.candle_count,
        });
        for (label, tick) in layer.time_axis_labels.iter_mut().zip(ticks.iter()) {
            if let Some(formatted) = localization.format_axis_tick(tick.timestamp_ms, tick.weight) {
                label.text = formatted;
            }
        }
        layer.crosshair = self.build_crosshair_render_with_chart_localization(layout, localization);
        layer
    }
    /// Builds overlay output using the supplied locale-aware formatter.
    pub fn build_overlay_layer_with_localization(
        &self,
        layout: &ChartLayout,
        formatter: &IcuDateTimeFormatter,
    ) -> RenderLayer {
        let mut layer = self.build_overlay_layer(layout);
        layer.crosshair = self.build_crosshair_render_with_formatter(layout, Some(formatter));
        layer
    }
    /// Builds the current-price line and badge for the primary visible price axis.
    pub fn build_current_price_marker(&self, layout: &ChartLayout) -> Option<CurrentPriceMarker> {
        let candle = self.candlestick_points.last()?;
        let price = candle.close();
        let y = self
            .viewport
            .price_to_coordinate(price, layout.plot.top, layout.plot.bottom)?;
        if !y.is_finite() || y < layout.plot.top || y > layout.plot.bottom {
            return None;
        }
        let scale_value = self.viewport.price_to_scale_value(price)?;
        let label_value = if self.viewport.price_scale_type() == PriceScaleType::Percentage {
            scale_value
        } else {
            price
        };
        let color = if candle.close() >= candle.open() {
            RenderColor::rgba(8, 153, 129, 255)
        } else {
            RenderColor::rgba(242, 54, 69, 255)
        };
        Some(CurrentPriceMarker {
            price,
            y: y as f32,
            line_start_x: layout.plot.left as f32,
            line_end_x: layout.plot.right as f32,
            axis_marker_left: if self.primary_price_axis_side
                == crate::price_scale::PriceScaleSide::Left
            {
                layout
                    .left_price_axis(0)
                    .unwrap_or(layout.price_axis_left)
                    .left as f32
                    + 1.0
            } else {
                layout
                    .right_price_axis(0)
                    .unwrap_or(layout.price_axis_right)
                    .left as f32
                    + 1.0
            },
            axis_marker_right: if self.primary_price_axis_side
                == crate::price_scale::PriceScaleSide::Left
            {
                layout
                    .left_price_axis(0)
                    .unwrap_or(layout.price_axis_left)
                    .right as f32
                    - 1.0
            } else {
                layout
                    .right_price_axis(0)
                    .unwrap_or(layout.price_axis_right)
                    .right as f32
                    - 1.0
            },
            axis_marker_top: y as f32 - 9.0,
            axis_marker_bottom: y as f32 + 9.0,
            axis_on_left: self.primary_price_axis_side == crate::price_scale::PriceScaleSide::Left,
            label: if self.viewport.price_scale_type() == PriceScaleType::Percentage {
                format_price_axis_label(
                    label_value,
                    self.price_tick_size,
                    self.price_tick_size,
                    self.viewport.price_scale_type(),
                )
            } else {
                self.price_format.format(label_value).unwrap_or_else(|| {
                    format_price_axis_label(
                        label_value,
                        self.price_tick_size,
                        self.price_tick_size,
                        self.viewport.price_scale_type(),
                    )
                })
            },
            color,
            line_color: RenderColor::rgba(color.red, color.green, color.blue, 150),
            line_width: 1.0,
            marker_corner_radius: 2,
            label_font_size: 11.0,
            label_color: RenderColor::rgba(255, 255, 255, 255),
        })
    }

    /// Builds crosshair lines and labels using the scene default formatting.
    pub fn build_crosshair_render(&self, layout: &ChartLayout) -> Option<CrosshairRender> {
        self.build_crosshair_render_with_formatter(layout, None)
    }

    /// Builds crosshair output using a host-provided time formatter.
    pub fn build_crosshair_render_with_formatter(
        &self,
        layout: &ChartLayout,
        formatter: Option<&IcuDateTimeFormatter>,
    ) -> Option<CrosshairRender> {
        self.build_crosshair_render_with_time_formatter(layout, |timestamp| {
            formatter.and_then(|formatter| formatter.format_crosshair_time_label(timestamp).ok())
        })
    }

    /// Builds crosshair output using the supplied chart localization instance.
    pub fn build_crosshair_render_with_chart_localization(
        &self,
        layout: &ChartLayout,
        localization: &crate::localization::ChartLocalization,
    ) -> Option<CrosshairRender> {
        self.build_crosshair_render_with_time_formatter(layout, |timestamp| {
            localization.format_crosshair_time_label(timestamp).ok()
        })
    }

    fn build_crosshair_render_with_time_formatter(
        &self,
        layout: &ChartLayout,
        formatter: impl FnOnce(i64) -> Option<String>,
    ) -> Option<CrosshairRender> {
        let screen = self.crosshair_pos?;
        if !layout.plot.is_valid()
            || (self.candlestick_points.is_empty() && self.time_scale_timestamps.is_none())
            || self.candle_count == 0
            || !screen.x.is_finite()
            || !screen.y.is_finite()
        {
            return None;
        }

        let pane_id = layout
            .additional_panes
            .iter()
            .find(|pane| screen.y >= pane.rect.top && screen.y <= pane.rect.bottom)
            .map_or(PaneId::PRIMARY, |pane| pane.pane_id);
        let pane_rect = layout.pane_rect(pane_id)?;
        if screen.x < pane_rect.left
            || screen.x > pane_rect.right
            || screen.y < pane_rect.top
            || screen.y > pane_rect.bottom
        {
            return None;
        }
        let pane_axis_context = self
            .price_axis_contexts
            .iter()
            .find(|context| context.pane_id == pane_id);
        let viewport =
            pane_axis_context.map_or(self.viewport.clone(), |context| context.viewport.clone());
        if !viewport.price_range().is_finite()
            || viewport.price_range() <= 0.0
            || !viewport.center_price().is_finite()
        {
            return None;
        }

        let point = screen_to_chart_point(screen, layout.plot.left, pane_rect.top);
        if !point.x.is_finite()
            || !point.y.is_finite()
            || point.x < 0.0
            || point.x > layout.plot_width()
            || point.y < 0.0
            || point.y > pane_rect.height()
        {
            return None;
        }

        let price = viewport.price_at_coordinate(point.y, 0.0, pane_rect.height())?;
        let scale_value = viewport.price_to_scale_value(price)?;
        let logical = viewport.screen_to_logical(
            point.x,
            self.candle_count.checked_sub(1),
            layout.plot_width(),
        );
        if !logical.is_finite() {
            return None;
        }
        let scale_type = viewport.price_scale_type();
        let price_label_value = if scale_type == PriceScaleType::Percentage {
            scale_value
        } else {
            price
        };
        let price_format =
            pane_axis_context.map_or(&self.price_format, |context| &context.price_format);
        let price_label = if scale_type == PriceScaleType::Percentage {
            format_price_axis_label(
                price_label_value,
                self.price_tick_size,
                self.price_tick_size,
                scale_type,
            )
        } else {
            price_format.format(price_label_value).unwrap_or_else(|| {
                format_price_axis_label(
                    price_label_value,
                    price_format.resolved_min_move(),
                    price_format.resolved_min_move(),
                    scale_type,
                )
            })
        };
        let time_timestamp = self
            .time_scale_timestamps
            .and_then(|timestamps| {
                crate::time_scale::TimeScale::logical_timestamp_from_timestamps(timestamps, logical)
            })
            .or_else(|| {
                crate::time_scale::TimeScale::logical_time_timestamp_ms(
                    self.candlestick_points,
                    logical,
                )
            });
        let time_label = time_timestamp
            .and_then(formatter)
            .or_else(|| time_timestamp.map(crate::time_scale::TimeScale::format_timestamp_label))
            .unwrap_or_default();
        let time_axis_width = layout.time_axis.right - layout.time_axis.left;
        let time_center = if time_axis_width >= 112.0 {
            screen
                .x
                .clamp(layout.time_axis.left + 56.0, layout.time_axis.right - 56.0)
        } else {
            (layout.time_axis.left + layout.time_axis.right) * 0.5
        };
        let price_labels = self
            .price_axis_contexts
            .iter()
            .filter(|context| context.pane_id == pane_id)
            .filter_map(|context| {
                let rect = match context.side {
                    crate::price_scale::PriceScaleSide::Left => {
                        layout.left_price_axis(context.axis_index)
                    }
                    crate::price_scale::PriceScaleSide::Right => {
                        layout.right_price_axis(context.axis_index)
                    }
                    crate::price_scale::PriceScaleSide::Overlay => None,
                }?;
                let price =
                    context
                        .viewport
                        .price_at_coordinate(point.y, 0.0, pane_rect.height())?;
                let scale_type = context.viewport.price_scale_type();
                let value = if scale_type == PriceScaleType::Percentage {
                    context
                        .viewport
                        .price_to_scale_value(price)
                        .unwrap_or(price)
                } else {
                    price
                };
                let label = if scale_type == PriceScaleType::Percentage {
                    format_price_axis_label(
                        value,
                        self.price_tick_size,
                        self.price_tick_size,
                        scale_type,
                    )
                } else {
                    context.price_format.format(value).unwrap_or_else(|| {
                        format_price_axis_label(
                            value,
                            context.price_format.resolved_min_move(),
                            context.price_format.resolved_min_move(),
                            scale_type,
                        )
                    })
                };
                Some(CrosshairPriceLabel {
                    series_id: context.series_id,
                    scale_id: context.scale_id,
                    price,
                    label,
                    marker_left: rect.left as f32 + 1.0,
                    marker_right: rect.right as f32 - 1.0,
                    marker_top: screen.y as f32 - 9.0,
                    marker_bottom: screen.y as f32 + 9.0,
                    color: RenderColor::rgba(104, 116, 132, 255),
                })
            })
            .collect();
        let price_axis_rect = pane_axis_context
            .and_then(|context| match context.side {
                crate::price_scale::PriceScaleSide::Left => {
                    layout.left_price_axis(context.axis_index)
                }
                crate::price_scale::PriceScaleSide::Right => {
                    layout.right_price_axis(context.axis_index)
                }
                crate::price_scale::PriceScaleSide::Overlay => None,
            })
            .unwrap_or(layout.price_axis_right);
        Some(CrosshairRender {
            pane_id,
            x: screen.x as f32,
            y: screen.y as f32,
            plot_left: layout.plot.left as f32,
            plot_right: layout.plot.right as f32,
            plot_top: layout.plot.top as f32,
            plot_bottom: layout.volume_panel.bottom as f32,
            vertical_line_top: layout.plot.top as f32,
            vertical_line_bottom: layout.plot.bottom as f32,
            horizontal_line_left: pane_rect.left as f32,
            horizontal_line_right: pane_rect.right as f32,
            price_marker_left: price_axis_rect.left as f32 + 1.0,
            price_marker_right: price_axis_rect.right as f32 - 1.0,
            price_marker_top: screen.y as f32 - 9.0,
            price_marker_bottom: screen.y as f32 + 9.0,
            time_marker_left: time_center as f32 - 55.0,
            time_marker_right: time_center as f32 + 55.0,
            time_marker_top: layout.time_axis.top as f32 + 3.0,
            time_marker_bottom: layout.time_axis.bottom as f32 - 3.0,
            price,
            index: logical.round().clamp(0.0, (self.candle_count - 1) as f64) as usize,
            price_label,
            price_labels,
            time_label,
            color: RenderColor::rgba(104, 116, 132, 255),
            line_width: 1.0,
            marker_corner_radius: 2,
            label_font_size: 11.0,
            label_color: RenderColor::rgba(255, 255, 255, 255),
        })
    }

    /// Resolves marker anchors and glyph geometry into screen coordinates.
    ///
    /// Marker timestamps must exist in the owning series. The returned instances
    /// preserve collection order within each series and are sorted by marker layer,
    /// then by the owning series draw order. Label content is preserved, but measured
    /// label geometry is available only through [`Self::build_series_marker_layer_with_text_metrics`].
    pub fn build_series_marker_layer(&self, layout: &ChartLayout) -> Vec<SeriesMarkerRender> {
        self.build_series_marker_layer_impl(layout, None)
    }

    /// Resolves marker glyph and optional label geometry using backend-provided text metrics.
    ///
    /// The callback must return measured text dimensions in screen pixels for the
    /// renderer's chosen font and device scale. Non-finite or negative dimensions
    /// suppress only that label's layout; the marker glyph and original text remain.
    pub fn build_series_marker_layer_with_text_metrics<F>(
        &self,
        layout: &ChartLayout,
        mut measure_text: F,
    ) -> Vec<SeriesMarkerRender>
    where
        F: FnMut(&str) -> SeriesMarkerTextMetrics,
    {
        self.build_series_marker_layer_impl(layout, Some(&mut measure_text))
    }

    fn build_series_marker_layer_impl(
        &self,
        layout: &ChartLayout,
        mut measure_text: Option<&mut dyn FnMut(&str) -> SeriesMarkerTextMetrics>,
    ) -> Vec<SeriesMarkerRender> {
        if !layout.is_valid() || self.candle_count == 0 {
            return Vec::new();
        }

        let mut renders = Vec::new();
        for source in &self.marker_contexts {
            let Some(pane_rect) = layout.pane_rect(source.pane_id) else {
                continue;
            };
            let viewport = &source.viewport;
            let visible =
                viewport.visible_range(self.candle_count.checked_sub(1), layout.plot_width());
            if visible.is_empty() {
                continue;
            }
            let Some(base_shape_height) = marker_shape_height(viewport.candle_spacing()) else {
                continue;
            };
            let Some(shape_margin) = marker_shape_margin(viewport.candle_spacing()) else {
                continue;
            };
            let mut ordered_markers = source
                .markers
                .markers()
                .iter()
                .enumerate()
                .collect::<Vec<_>>();
            ordered_markers.sort_by_key(|(_, marker)| marker.timestamp_ms());
            let mut current_timestamp = None;
            let mut stack_offsets = MarkerStackOffsets {
                above: shape_margin,
                below: shape_margin,
            };

            for (collection_index, marker) in ordered_markers {
                if current_timestamp != Some(marker.timestamp_ms()) {
                    current_timestamp = Some(marker.timestamp_ms());
                    stack_offsets = MarkerStackOffsets {
                        above: shape_margin,
                        below: shape_margin,
                    };
                }
                let Ok(point_index) = source
                    .points
                    .binary_search_by_key(&marker.timestamp_ms(), |point| point.timestamp_ms)
                else {
                    continue;
                };
                let point = source.points[point_index];
                if point.logical_index < visible.first || point.logical_index > visible.last {
                    continue;
                }

                let price = match marker.position() {
                    SeriesMarkerPosition::AboveBar => {
                        if viewport.price_scale_inverted() {
                            point.below_price
                        } else {
                            point.above_price
                        }
                    }
                    SeriesMarkerPosition::BelowBar => {
                        if viewport.price_scale_inverted() {
                            point.above_price
                        } else {
                            point.below_price
                        }
                    }
                    SeriesMarkerPosition::InBar => point.in_bar_price,
                    SeriesMarkerPosition::AtPriceTop
                    | SeriesMarkerPosition::AtPriceBottom
                    | SeriesMarkerPosition::AtPriceMiddle => {
                        let Some(price) = marker.price() else {
                            continue;
                        };
                        price
                    }
                };
                let x = viewport.logical_to_screen(
                    point.logical_index as f64,
                    self.candle_count.checked_sub(1),
                    layout.plot_width(),
                ) + pane_rect.left;
                let Some(anchor_y) =
                    viewport.price_to_coordinate(price, pane_rect.top, pane_rect.bottom)
                else {
                    continue;
                };
                let base_size = base_shape_height * marker.size();
                let Some(shape_size) = marker_glyph_size(marker.shape(), base_size) else {
                    continue;
                };
                let half_base_size = base_size / 2.0;
                if !x.is_finite()
                    || x.abs() > f32::MAX as f64
                    || !anchor_y.is_finite()
                    || anchor_y.abs() > f32::MAX as f64
                    || !price.is_finite()
                    || !base_size.is_finite()
                    || base_size > f32::MAX as f64
                {
                    continue;
                }

                let measured_text =
                    marker
                        .text()
                        .filter(|text| !text.is_empty())
                        .and_then(|text| {
                            let metrics = measure_text.as_mut().map(|measure| measure(text))?;
                            (metrics.width.is_finite()
                                && metrics.height.is_finite()
                                && metrics.width >= 0.0
                                && metrics.height >= 0.0
                                && metrics.width <= f32::MAX
                                && metrics.height <= f32::MAX)
                                .then_some((text, metrics))
                        });

                let mut glyph_y = anchor_y;
                let mut text_y = None;
                match marker.position() {
                    SeriesMarkerPosition::AboveBar => {
                        glyph_y = anchor_y - half_base_size - stack_offsets.above;
                        if let Some((_, metrics)) = measured_text {
                            text_y =
                                Some(glyph_y - half_base_size - f64::from(metrics.height) * 0.6);
                            stack_offsets.above += f64::from(metrics.height) * 1.2;
                        }
                        stack_offsets.above += base_size + shape_margin;
                    }
                    SeriesMarkerPosition::BelowBar => {
                        glyph_y = anchor_y + half_base_size + stack_offsets.below;
                        if let Some((_, metrics)) = measured_text {
                            text_y = Some(
                                glyph_y
                                    + half_base_size
                                    + shape_margin
                                    + f64::from(metrics.height) * 0.6,
                            );
                            stack_offsets.below += f64::from(metrics.height) * 1.2;
                        }
                        stack_offsets.below += base_size + shape_margin;
                    }
                    SeriesMarkerPosition::InBar | SeriesMarkerPosition::AtPriceMiddle => {
                        if let Some((_, metrics)) = measured_text {
                            text_y = Some(
                                glyph_y
                                    + half_base_size
                                    + shape_margin
                                    + f64::from(metrics.height) * 0.6,
                            );
                        }
                    }
                    SeriesMarkerPosition::AtPriceTop => {
                        glyph_y = anchor_y - half_base_size;
                        if let Some((_, metrics)) = measured_text {
                            text_y =
                                Some(glyph_y - half_base_size - f64::from(metrics.height) * 0.6);
                        }
                    }
                    SeriesMarkerPosition::AtPriceBottom => {
                        glyph_y = anchor_y + half_base_size;
                        if let Some((_, metrics)) = measured_text {
                            text_y = Some(
                                glyph_y
                                    + half_base_size
                                    + shape_margin
                                    + f64::from(metrics.height) * 0.6,
                            );
                        }
                    }
                }
                if !glyph_y.is_finite() || glyph_y.abs() > f32::MAX as f64 {
                    continue;
                }

                let text_layout = measured_text.and_then(|(text, metrics)| {
                    let text_y = text_y?;
                    let text_x = x - f64::from(metrics.width) / 2.0;
                    (text_x.is_finite()
                        && text_y.is_finite()
                        && text_x.abs() <= f32::MAX as f64
                        && text_y.abs() <= f32::MAX as f64)
                        .then(|| SeriesMarkerTextRender {
                            content: text.to_owned(),
                            x: text_x as f32,
                            y: text_y as f32,
                            width: metrics.width,
                            height: metrics.height,
                        })
                });

                renders.push(SeriesMarkerRender {
                    series_id: source.series_id,
                    pane_id: source.pane_id,
                    price_scale_id: source.price_scale_id,
                    series_z_order: source.series_z_order,
                    z_order: source.markers.options().z_order(),
                    timestamp_ms: marker.timestamp_ms(),
                    logical_index: point.logical_index,
                    marker_id: marker.id().map(str::to_owned),
                    text: marker.text().map(str::to_owned),
                    shape: marker.shape(),
                    position: marker.position(),
                    color: marker.color(),
                    size: marker.size(),
                    price,
                    x: x as f32,
                    y: anchor_y as f32,
                    glyph_size: base_size as f32,
                    shape_size: shape_size as f32,
                    arrow_base_width: matches!(
                        marker.shape(),
                        SeriesMarkerShape::ArrowUp | SeriesMarkerShape::ArrowDown
                    )
                    .then(|| ceil_odd(base_size / 2.0) as f32)
                    .filter(|_| base_size > 0.0),
                    shape_margin: shape_margin as f32,
                    glyph_y: glyph_y as f32,
                    text_layout,
                    collection_index,
                });
            }
        }

        renders.sort_by_key(|marker| {
            let layer = match marker.z_order {
                SeriesMarkerZOrder::Normal => 0_u8,
                SeriesMarkerZOrder::AboveSeries => 1,
                SeriesMarkerZOrder::Top => 2,
            };
            (layer, marker.series_z_order)
        });
        renders
    }
    /// Builds renderer-neutral candle and volume geometry for the current scene.
    pub fn build_series_layer(&self, layout: &ChartLayout) -> RenderLayer {
        if !layout.is_valid() {
            return RenderLayer::default();
        }

        let plot_width = layout.plot_width();
        let visible = self
            .viewport
            .visible_range(self.candle_count.checked_sub(1), plot_width);
        let first_center_x = self.viewport.logical_to_screen(
            visible.first as f64,
            self.candle_count.checked_sub(1),
            plot_width,
        ) + layout.plot.left;

        let (candles, volume_bars) = if !self.candlestick_points.is_empty()
            && self.histogram_points.len() == self.candlestick_points.len()
            && self
                .histogram_points
                .iter()
                .zip(self.candlestick_points)
                .all(|(volume, candle)| volume.timestamp_ms() == candle.timestamp_ms())
            && !visible.is_empty()
            && self.price_range.is_finite()
            && self.price_range > 0.0
            && self.center_price.is_finite()
        {
            build_series_render_data(
                self.candlestick_points,
                self.histogram_points,
                SeriesRenderContext {
                    visible_range: visible,
                    first_center_x,
                    bar_spacing: self.viewport.candle_spacing(),
                    plot_top: layout.plot.top,
                    plot_height: layout.plot_height(),
                    volume_panel_height: layout.volume_panel.height(),
                    volume_panel_bottom: layout.volume_panel.bottom,
                    price_range: self.price_range,
                    center_scale_value: self.center_price,
                    zoom_y: self.viewport.zoom_y(),
                    offset_y: self.viewport.offset_y(),
                    price_scale_type: self.viewport.price_scale_type(),
                    percentage_base: self.viewport.price_scale_percentage_base(),
                    inverted: self.viewport.price_scale_inverted(),
                    max_volume: self.max_volume,
                    style: self.series_style,
                },
            )
        } else {
            (Vec::new(), Vec::new())
        };

        let mut series = self
            .series_contexts
            .iter()
            .map(|source| {
                let Some(pane_rect) = layout.pane_rect(source.pane_id) else {
                    return SeriesRenderLayer {
                        series_id: source.series_id,
                        pane_id: source.pane_id,
                        price_scale_id: source.price_scale_id,
                        z_order: source.z_order,
                        candles: Vec::new(),
                    };
                };
                let visible = source
                    .viewport
                    .visible_range(self.candle_count.checked_sub(1), plot_width);
                let first_center_x = source.viewport.logical_to_screen(
                    visible.first as f64,
                    self.candle_count.checked_sub(1),
                    plot_width,
                ) + pane_rect.left;
                let viewport = source.viewport.clone();
                let candles = build_candlestick_render_data_at_indices(
                    source.points,
                    &source.logical_indices,
                    SeriesRenderContext {
                        visible_range: visible,
                        first_center_x,
                        bar_spacing: viewport.candle_spacing(),
                        plot_top: pane_rect.top,
                        plot_height: pane_rect.height(),
                        volume_panel_height: 0.0,
                        volume_panel_bottom: pane_rect.bottom,
                        price_range: viewport.price_range(),
                        center_scale_value: viewport.center_price(),
                        zoom_y: viewport.zoom_y(),
                        offset_y: viewport.offset_y(),
                        price_scale_type: viewport.price_scale_type(),
                        percentage_base: viewport.price_scale_percentage_base(),
                        inverted: viewport.price_scale_inverted(),
                        max_volume: 0.0,
                        style: self.series_style,
                    },
                );
                SeriesRenderLayer {
                    series_id: source.series_id,
                    pane_id: source.pane_id,
                    price_scale_id: source.price_scale_id,
                    z_order: source.z_order,
                    candles,
                }
            })
            .collect::<Vec<_>>();
        series.sort_by_key(|layer| layer.z_order);

        let mut histogram_series = self
            .histogram_contexts
            .iter()
            .map(|source| {
                let Some(pane_rect) = layout.pane_rect(source.pane_id) else {
                    return HistogramRenderLayer {
                        series_id: source.series_id,
                        pane_id: source.pane_id,
                        price_scale_id: source.price_scale_id,
                        z_order: source.z_order,
                        bars: Vec::new(),
                    };
                };
                let viewport = source.viewport.clone();
                let visible = viewport.visible_range(self.candle_count.checked_sub(1), plot_width);
                let first_center_x = viewport.logical_to_screen(
                    visible.first as f64,
                    self.candle_count.checked_sub(1),
                    plot_width,
                ) + pane_rect.left;
                let style = self.series_style;
                let valid_bar_style = style.candle_width_ratio.is_finite()
                    && style.candle_width_ratio > 0.0
                    && style.min_candle_width.is_finite()
                    && style.min_candle_width > 0.0
                    && style.max_candle_width.is_finite()
                    && style.max_candle_width >= style.min_candle_width;
                let bars = if !viewport.candle_spacing().is_finite()
                    || viewport.candle_spacing() <= 0.0
                    || !valid_bar_style
                {
                    Vec::new()
                } else {
                    source
                        .points
                        .iter()
                        .zip(source.logical_indices.iter().copied())
                        .filter_map(|(point, logical_index)| {
                            if visible.is_empty()
                                || logical_index < visible.first
                                || logical_index > visible.last
                            {
                                return None;
                            }
                            let center_x = first_center_x
                                + (logical_index - visible.first) as f64
                                    * viewport.candle_spacing();
                            let baseline_y = viewport.price_to_coordinate(
                                source.baseline,
                                pane_rect.top,
                                pane_rect.bottom,
                            )?;
                            let value_y = viewport.price_to_coordinate(
                                point.value(),
                                pane_rect.top,
                                pane_rect.bottom,
                            )?;
                            let top_y = baseline_y.min(value_y).max(pane_rect.top);
                            let bottom_y = baseline_y.max(value_y).min(pane_rect.bottom);
                            if !center_x.is_finite()
                                || !top_y.is_finite()
                                || !bottom_y.is_finite()
                                || bottom_y <= top_y
                            {
                                return None;
                            }
                            Some(HistogramBarRender {
                                index: logical_index,
                                center_x: center_x as f32,
                                top_y: top_y as f32,
                                bottom_y: bottom_y as f32,
                                width: (viewport.candle_spacing()
                                    * self.series_style.candle_width_ratio)
                                    .clamp(
                                        self.series_style.min_candle_width,
                                        self.series_style.max_candle_width,
                                    ) as f32,
                                color: if point.value() >= 0.0 {
                                    self.series_style.bullish_volume_color
                                } else {
                                    self.series_style.bearish_volume_color
                                },
                            })
                        })
                        .collect()
                };
                HistogramRenderLayer {
                    series_id: source.series_id,
                    pane_id: source.pane_id,
                    price_scale_id: source.price_scale_id,
                    z_order: source.z_order,
                    bars,
                }
            })
            .collect::<Vec<_>>();
        histogram_series.sort_by_key(|layer| layer.z_order);

        RenderLayer {
            candles,
            series,
            histogram_series,
            series_markers: self.build_series_marker_layer(layout),
            volume_bars,
            ..RenderLayer::default()
        }
    }
}

#[cfg(test)]
mod model_scene_tests {
    use super::*;
    use crate::chart_model::ChartModel;
    use crate::histogram::{HistogramPoint, HistogramSeries};
    use crate::series::{CandlestickPoint, CandlestickSeries};
    use crate::time_point::TimePoint;

    #[test]
    fn marker_glyph_dimensions_match_v5_3_bar_spacing_shape_rules_and_size_bounds() {
        assert_eq!(marker_shape_height(0.5), Some(10.0));
        assert_eq!(marker_shape_height(12.0), Some(10.0));
        assert_eq!(marker_shape_height(13.5), Some(12.0));
        assert_eq!(marker_shape_height(20.0), Some(18.0));
        assert_eq!(marker_shape_height(30.0), Some(28.0));
        assert_eq!(marker_shape_height(50.0), Some(28.0));
        assert_eq!(marker_shape_height(f64::NAN), None);
        assert_eq!(marker_shape_margin(0.5), Some(3.0));
        assert_eq!(marker_shape_margin(20.0), Some(3.0));
        assert_eq!(marker_shape_margin(30.0), Some(3.0));
        assert_eq!(marker_shape_margin(f64::INFINITY), None);

        assert_eq!(
            marker_glyph_size(SeriesMarkerShape::Circle, 22.0),
            Some(17.0)
        );
        assert_eq!(
            marker_glyph_size(SeriesMarkerShape::Square, 22.0),
            Some(15.0)
        );
        assert_eq!(
            marker_glyph_size(SeriesMarkerShape::ArrowUp, 22.0),
            Some(21.0)
        );
        assert_eq!(
            marker_glyph_size(SeriesMarkerShape::ArrowDown, 22.0),
            Some(21.0)
        );
        assert_eq!(
            marker_glyph_size(SeriesMarkerShape::Circle, 18.0),
            Some(15.0)
        );
        assert_eq!(
            marker_glyph_size(SeriesMarkerShape::Square, 18.0),
            Some(13.0)
        );
        assert_eq!(
            marker_glyph_size(SeriesMarkerShape::ArrowUp, 18.0),
            Some(17.0)
        );
        assert_eq!(
            marker_glyph_size(SeriesMarkerShape::ArrowDown, 18.0),
            Some(17.0)
        );
        assert_eq!(marker_glyph_size(SeriesMarkerShape::Circle, 0.0), Some(0.0));
    }
    #[test]
    fn series_markers_resolve_owning_points_positions_metadata_and_z_order() {
        use crate::series_markers::{
            SeriesMarker, SeriesMarkerPosition as Position, SeriesMarkerShape as Shape,
            SeriesMarkerZOrder as ZOrder, SeriesMarkersOptions,
        };

        let candle_id = SeriesId::new(8_201);
        let top_series_id = SeriesId::new(8_202);
        let volume_id = SeriesId::new(8_203);
        let histogram_id = SeriesId::new(8_204);
        let pane_id = crate::pane::PaneId::new(8_205);
        let scale_id = crate::price_scale::PriceScaleId::new(8_206);
        let t0 = TimePoint::new(0, 60_000, 60_000).unwrap();
        let t1 = TimePoint::new(60_000, 120_000, 60_000).unwrap();
        let t2 = TimePoint::new(120_000, 180_000, 60_000).unwrap();

        let mut candles = CandlestickSeries::new(candle_id);
        candles
            .replace_all([
                CandlestickPoint::new(t0, 10.0, 14.0, 8.0, 12.0).unwrap(),
                CandlestickPoint::new(t2, 11.0, 15.0, 9.0, 13.0).unwrap(),
            ])
            .unwrap();
        let mut top_series = CandlestickSeries::new(top_series_id);
        top_series
            .replace_all([CandlestickPoint::new(t2, 10.0, 12.0, 8.0, 11.0).unwrap()])
            .unwrap();

        let mut histogram = HistogramSeries::new(histogram_id);
        histogram
            .replace_all([HistogramPoint::new(t1, 6.0).unwrap()])
            .unwrap();
        assert!(histogram.set_baseline(Some(2.0)));

        let mut model = ChartModel::new();
        model.add_series(candles).unwrap();
        model.add_series(top_series).unwrap();
        model
            .add_histogram_series(HistogramSeries::new(volume_id))
            .unwrap();
        model.add_histogram_series(histogram).unwrap();
        model.add_pane(pane_id, 1.0).unwrap();
        model.assign_series_to_pane(histogram_id, pane_id).unwrap();
        model
            .add_price_scale(crate::price_scale::PriceScale::new(scale_id))
            .unwrap();
        model
            .assign_series_to_scale(histogram_id, scale_id)
            .unwrap();

        let positions = [
            (Position::AboveBar, Shape::Circle, None, 8.0),
            (Position::BelowBar, Shape::Square, None, 14.0),
            (Position::InBar, Shape::ArrowUp, None, 12.0),
            (Position::AtPriceTop, Shape::ArrowDown, Some(12.5), 12.5),
            (Position::AtPriceBottom, Shape::Circle, Some(12.0), 12.0),
            (Position::AtPriceMiddle, Shape::Square, Some(11.5), 11.5),
        ];
        let candle_markers = positions
            .iter()
            .enumerate()
            .map(|(index, (position, shape, price, _))| {
                SeriesMarker::new(
                    t0.open_time_ms(),
                    *position,
                    *shape,
                    RenderColor::GREEN,
                    *price,
                )
                .unwrap()
                .with_id(format!("candle-{index}"))
                .with_text(format!("marker {index}"))
                .with_size(1.25)
                .unwrap()
            })
            .chain(std::iter::once(
                SeriesMarker::new(
                    t1.open_time_ms(),
                    Position::AboveBar,
                    Shape::Circle,
                    RenderColor::GREEN,
                    None,
                )
                .unwrap()
                .with_id("missing-from-owner"),
            ))
            .chain([
                SeriesMarker::new(
                    t0.open_time_ms(),
                    Position::AboveBar,
                    Shape::Circle,
                    RenderColor::GREEN,
                    None,
                )
                .unwrap()
                .with_id("stacked-above")
                .with_text("Stack"),
                SeriesMarker::new(
                    t0.open_time_ms(),
                    Position::BelowBar,
                    Shape::Circle,
                    RenderColor::GREEN,
                    None,
                )
                .unwrap()
                .with_id("stacked-below")
                .with_text("Stack"),
                SeriesMarker::new(
                    t0.open_time_ms(),
                    Position::InBar,
                    Shape::Circle,
                    RenderColor::GREEN,
                    None,
                )
                .unwrap()
                .with_id("zero-size")
                .with_size(0.0)
                .unwrap(),
                SeriesMarker::new(
                    t2.open_time_ms(),
                    Position::AboveBar,
                    Shape::Circle,
                    RenderColor::GREEN,
                    None,
                )
                .unwrap()
                .with_id("second-time"),
            ])
            .collect::<Vec<_>>();
        model.set_series_markers(candle_id, candle_markers).unwrap();
        let original_candle_markers = model.series_markers(candle_id).unwrap().clone();
        model
            .set_series_markers_options(
                candle_id,
                SeriesMarkersOptions::new().with_z_order(ZOrder::Normal),
            )
            .unwrap();
        model
            .set_series_markers(
                top_series_id,
                [SeriesMarker::new(
                    t2.open_time_ms(),
                    Position::AboveBar,
                    Shape::ArrowUp,
                    RenderColor::GREEN,
                    None,
                )
                .unwrap()
                .with_id("top-layer")],
            )
            .unwrap();
        model
            .set_series_markers_options(
                top_series_id,
                SeriesMarkersOptions::new().with_z_order(ZOrder::Top),
            )
            .unwrap();
        model
            .set_series_markers(
                histogram_id,
                [
                    SeriesMarker::new(
                        t1.open_time_ms(),
                        Position::AboveBar,
                        Shape::Square,
                        RenderColor::GREEN,
                        None,
                    )
                    .unwrap()
                    .with_id("histogram-above"),
                    SeriesMarker::new(
                        t1.open_time_ms(),
                        Position::BelowBar,
                        Shape::Circle,
                        RenderColor::GREEN,
                        None,
                    )
                    .unwrap()
                    .with_id("histogram-below"),
                    SeriesMarker::new(
                        t1.open_time_ms(),
                        Position::InBar,
                        Shape::ArrowDown,
                        RenderColor::GREEN,
                        None,
                    )
                    .unwrap()
                    .with_id("histogram-middle"),
                ],
            )
            .unwrap();
        model
            .set_series_markers_options(
                histogram_id,
                SeriesMarkersOptions::new().with_z_order(ZOrder::AboveSeries),
            )
            .unwrap();

        assert!(
            model
                .vertical_viewport_for_series_mut(candle_id)
                .set_reference(10.0, 11.0)
        );
        model
            .vertical_viewport_for_series_mut(candle_id)
            .set_inverted(true);
        assert!(
            model
                .vertical_viewport_for_series_mut(top_series_id)
                .set_reference(10.0, 10.0)
        );
        assert!(
            model
                .vertical_viewport_for_series_mut(histogram_id)
                .set_reference(10.0, 4.0)
        );

        let scene =
            ChartScene::from_model(&model, candle_id, volume_id, ChartSceneConfig::default())
                .unwrap();
        let (left, right) = model.price_axis_counts_for_panes();
        let layout = ChartLayout::compute_with_panes_and_price_axis_counts(
            800.0,
            500.0,
            left,
            right,
            model.panes().panes(),
        );
        let markers = scene.build_series_marker_layer(&layout);
        assert_eq!(
            model.series_markers(candle_id),
            Some(&original_candle_markers),
            "scene composition does not mutate marker collections"
        );
        assert_eq!(
            markers.len(),
            14,
            "the timestamp absent from its owning candle series must be skipped"
        );

        let normal = markers
            .iter()
            .filter(|marker| marker.z_order == ZOrder::Normal)
            .collect::<Vec<_>>();
        assert_eq!(normal.len(), 10);
        assert!(normal.windows(2).all(|pair| {
            pair[0].timestamp_ms < pair[1].timestamp_ms
                || (pair[0].timestamp_ms == pair[1].timestamp_ms
                    && pair[0].collection_index <= pair[1].collection_index)
        }));
        for (render, (position, shape, _, expected_price)) in normal.iter().zip(positions) {
            assert_eq!(render.position, position);
            assert_eq!(render.shape, shape);
            assert_eq!(render.price, expected_price);
            assert_eq!(render.logical_index, 0);
            assert_eq!(
                render.marker_id.as_deref(),
                Some(format!("candle-{}", render.collection_index).as_str())
            );
            assert_eq!(
                render.text.as_deref(),
                Some(format!("marker {}", render.collection_index).as_str())
            );
            assert_eq!(render.size, 1.25);
            assert_eq!(render.glyph_size, 22.5);
            assert_eq!(render.shape_margin, 3.0);
            assert_eq!(
                render.arrow_base_width,
                matches!(render.shape, Shape::ArrowUp | Shape::ArrowDown).then_some(11.0)
            );
            assert_eq!(render.color, RenderColor::GREEN);
            assert!(render.x.is_finite() && render.y.is_finite());
        }

        let measured = scene.build_series_marker_layer_with_text_metrics(&layout, |text| {
            SeriesMarkerTextMetrics {
                width: text.chars().count() as f32 * 8.0,
                height: 10.0,
            }
        });
        let measured_normal = measured
            .iter()
            .filter(|marker| marker.z_order == ZOrder::Normal)
            .collect::<Vec<_>>();
        assert_eq!(
            measured_normal
                .iter()
                .map(|marker| marker.shape_size)
                .collect::<Vec<_>>(),
            vec![17.0, 15.0, 23.0, 23.0, 17.0, 15.0, 15.0, 15.0, 0.0, 15.0]
        );
        assert_eq!(measured_normal[0].glyph_size, 22.5);
        assert_eq!(measured_normal[6].glyph_size, 18.0);
        assert_eq!(measured_normal[8].glyph_size, 0.0);
        assert_eq!(measured_normal[8].shape_size, 0.0);
        assert_eq!(measured_normal[8].arrow_base_width, None);
        assert!(
            measured_normal
                .iter()
                .all(|marker| marker.shape_margin == 3.0)
        );
        let above = measured_normal[0];
        assert!((above.glyph_y - (above.y - 14.25)).abs() < 0.001);
        let below = measured_normal[1];
        assert!((below.glyph_y - (below.y + 14.25)).abs() < 0.001);
        assert_eq!(measured_normal[2].glyph_y, measured_normal[2].y);
        assert!((measured_normal[3].glyph_y - (measured_normal[3].y - 11.25)).abs() < 0.001);
        assert!((measured_normal[4].glyph_y - (measured_normal[4].y + 11.25)).abs() < 0.001);
        assert_eq!(measured_normal[5].glyph_y, measured_normal[5].y);
        let stacked_above = measured_normal
            .iter()
            .find(|marker| marker.marker_id.as_deref() == Some("stacked-above"))
            .unwrap();
        assert!((stacked_above.glyph_y - (stacked_above.y - 49.5)).abs() < 0.001);
        let stacked_below = measured_normal
            .iter()
            .find(|marker| marker.marker_id.as_deref() == Some("stacked-below"))
            .unwrap();
        assert!((stacked_below.glyph_y - (stacked_below.y + 49.5)).abs() < 0.001);
        let second_time = measured_normal
            .iter()
            .find(|marker| marker.marker_id.as_deref() == Some("second-time"))
            .unwrap();
        assert!((second_time.glyph_y - (second_time.y - 12.0)).abs() < 0.001);
        let label = above.text_layout.as_ref().unwrap();
        assert_eq!(label.content, "marker 0");
        assert_eq!(label.width, 64.0);
        assert_eq!(label.height, 10.0);
        assert!((label.x - (above.x - 32.0)).abs() < 0.001);
        let above_label_offset = f64::from(above.glyph_size) / 2.0 + 6.0;
        assert!(
            (f64::from(label.y) - (f64::from(above.glyph_y) - above_label_offset)).abs() < 0.001
        );
        for marker in &measured_normal[1..6] {
            let label = marker.text_layout.as_ref().unwrap();
            let half_size = f64::from(marker.glyph_size) / 2.0;
            let expected_y = if matches!(marker.position, SeriesMarkerPosition::AtPriceTop) {
                f64::from(marker.glyph_y) - half_size - 6.0
            } else {
                f64::from(marker.glyph_y) + half_size + f64::from(marker.shape_margin) + 6.0
            };
            assert!((f64::from(label.y) - expected_y).abs() < 0.001);
            assert!((label.x - (marker.x - 32.0)).abs() < 0.001);
        }
        let zero_size = measured_normal
            .iter()
            .find(|marker| marker.marker_id.as_deref() == Some("zero-size"))
            .unwrap();
        assert_eq!(zero_size.size, 0.0);
        assert_eq!(zero_size.shape_size, 0.0);
        assert!(zero_size.text_layout.is_none());
        let invalid_metrics = scene.build_series_marker_layer_with_text_metrics(&layout, |_| {
            SeriesMarkerTextMetrics {
                width: f32::NAN,
                height: 10.0,
            }
        });
        assert!(
            invalid_metrics
                .iter()
                .filter(|marker| marker.text.is_some())
                .all(|marker| marker.text_layout.is_none())
        );
        assert!(
            scene
                .build_series_marker_layer(&layout)
                .iter()
                .filter(|marker| marker.text.is_some())
                .all(|marker| marker.text_layout.is_none())
        );

        let above_series = markers
            .iter()
            .filter(|marker| marker.z_order == ZOrder::AboveSeries)
            .collect::<Vec<_>>();
        assert_eq!(above_series.len(), 3);
        assert!(above_series.iter().all(|marker| marker.pane_id == pane_id));
        assert!(
            above_series
                .iter()
                .all(|marker| marker.price_scale_id == Some(scale_id))
        );
        assert_eq!(
            above_series
                .iter()
                .map(|marker| marker.price)
                .collect::<Vec<_>>(),
            vec![6.0, 6.0, 6.0],
        );
        let top = markers.last().unwrap();
        assert_eq!(top.z_order, ZOrder::Top);
        assert_eq!(top.marker_id.as_deref(), Some("top-layer"));

        let layer = scene.build_series_layer(&layout);
        assert_eq!(layer.series_markers.len(), markers.len());
    }
    #[test]
    fn price_axes_are_composed_for_each_pane_using_its_own_vertical_range() {
        use crate::price_scale::{PriceScale, PriceScaleId};

        let primary_id = SeriesId::new(8_111);
        let secondary_id = SeriesId::new(8_112);
        let histogram_id = SeriesId::new(8_113);
        let pane_id = crate::pane::PaneId::new(8_114);
        let scale_id = PriceScaleId::new(8_115);
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();
        let mut primary = CandlestickSeries::new(primary_id);
        primary
            .replace_all([CandlestickPoint::new(time, 9.0, 11.0, 8.0, 10.0).unwrap()])
            .unwrap();
        let mut secondary = CandlestickSeries::new(secondary_id);
        secondary
            .replace_all([CandlestickPoint::new(time, 90.0, 110.0, 80.0, 100.0).unwrap()])
            .unwrap();
        let mut model = ChartModel::new();
        model.add_series(primary).unwrap();
        model.add_series(secondary).unwrap();
        model
            .add_histogram_series(HistogramSeries::new(histogram_id))
            .unwrap();
        model.add_pane(pane_id, 1.0).unwrap();
        model.assign_series_to_pane(secondary_id, pane_id).unwrap();
        let mut secondary_scale = PriceScale::new(scale_id);
        secondary_scale.set_side(crate::price_scale::PriceScaleSide::Left);
        model.add_price_scale(secondary_scale).unwrap();
        model
            .assign_series_to_scale(secondary_id, scale_id)
            .unwrap();
        assert!(
            model
                .vertical_viewport_for_series_mut(primary_id)
                .set_reference(10.0, 10.0)
        );
        assert!(
            model
                .vertical_viewport_for_series_mut(secondary_id)
                .set_reference(40.0, 100.0)
        );
        assert!(
            model
                .pane_vertical_viewport_mut(pane_id, crate::price_scale::PriceScaleSide::Right)
                .unwrap()
                .set_reference(60.0, 80.0)
        );

        let mut scene = ChartScene::from_model(
            &model,
            primary_id,
            histogram_id,
            ChartSceneConfig::default(),
        )
        .unwrap();
        assert_eq!(
            scene
                .viewport
                .vertical_viewport_for_pane(pane_id)
                .reference(),
            model.vertical_viewport_for_series(secondary_id).reference(),
        );
        let (left_count, right_count) = model.price_axis_counts_for_panes();
        let layout = ChartLayout::compute_with_panes_and_price_axis_counts(
            800.0,
            500.0,
            left_count,
            right_count,
            model.panes().panes(),
        );
        let layer = scene.build_overlay_layer(&layout);
        assert_eq!(layer.price_axes.len(), 2);
        let primary_axis = layer
            .price_axes
            .iter()
            .find(|axis| axis.pane_id == crate::pane::PaneId::PRIMARY)
            .unwrap();
        let secondary_axis = layer
            .price_axes
            .iter()
            .find(|axis| axis.pane_id == pane_id)
            .unwrap();
        let primary_rect = layout.pane_rect(crate::pane::PaneId::PRIMARY).unwrap();
        let secondary_rect = layout.pane_rect(pane_id).unwrap();
        assert!(primary_axis.labels.iter().all(
            |label| label.y >= primary_rect.top as f32 && label.y <= primary_rect.bottom as f32
        ));
        assert!(
            secondary_axis
                .labels
                .iter()
                .all(|label| label.y >= secondary_rect.top as f32
                    && label.y <= secondary_rect.bottom as f32)
        );
        assert!(primary_axis.current_price_marker.is_some());
        assert!(secondary_axis.current_price_marker.is_some());
        assert!(layer.grid_lines.iter().any(|line| {
            line.start_y == line.end_y
                && line.start_x == primary_rect.left as f32
                && line.end_x == primary_rect.right as f32
        }));
        assert!(layer.grid_lines.iter().any(|line| {
            line.start_y == line.end_y
                && line.start_x == secondary_rect.left as f32
                && line.end_x == secondary_rect.right as f32
        }));
        scene.crosshair_pos = Some(ScreenPoint {
            x: (secondary_rect.left + secondary_rect.right) * 0.5,
            y: (secondary_rect.top + secondary_rect.bottom) * 0.5,
        });
        let crosshair = scene.build_crosshair_render(&layout).unwrap();
        assert_eq!(crosshair.pane_id, pane_id);
        assert_eq!(crosshair.horizontal_line_left, secondary_rect.left as f32);
        assert_eq!(crosshair.horizontal_line_right, secondary_rect.right as f32);
        assert_eq!(crosshair.vertical_line_top, layout.plot.top as f32);
        assert_eq!(crosshair.vertical_line_bottom, layout.plot.bottom as f32);
        assert!((crosshair.price - 100.0).abs() < 1e-9);
        assert!(
            crosshair
                .price_labels
                .iter()
                .all(|label| label.series_id == secondary_id)
        );
    }

    #[test]
    fn series_geometry_uses_assigned_pane_rectangles_and_viewports() {
        let primary_id = SeriesId::new(8_101);
        let secondary_id = SeriesId::new(8_102);
        let histogram_id = SeriesId::new(8_103);
        let pane_id = crate::pane::PaneId::new(8_104);
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();
        let mut primary = CandlestickSeries::new(primary_id);
        primary
            .replace_all([CandlestickPoint::new(time, 9.0, 11.0, 8.0, 10.0).unwrap()])
            .unwrap();
        let mut secondary = CandlestickSeries::new(secondary_id);
        secondary
            .replace_all([CandlestickPoint::new(time, 90.0, 110.0, 80.0, 100.0).unwrap()])
            .unwrap();

        let mut model = ChartModel::new();
        model.add_series(primary).unwrap();
        model.add_series(secondary).unwrap();
        model
            .add_histogram_series(HistogramSeries::new(histogram_id))
            .unwrap();
        model.add_pane(pane_id, 1.0).unwrap();
        model.assign_series_to_pane(secondary_id, pane_id).unwrap();
        assert!(
            model
                .vertical_viewport_for_series_mut(primary_id)
                .set_reference(10.0, 10.0)
        );
        assert!(
            model
                .vertical_viewport_for_series_mut(secondary_id)
                .set_reference(40.0, 100.0)
        );

        let scene = ChartScene::from_model(
            &model,
            primary_id,
            histogram_id,
            ChartSceneConfig::default(),
        )
        .unwrap();
        let layout = ChartLayout::compute_with_panes(800.0, 500.0, model.panes().panes());
        let primary_rect = layout.pane_rect(crate::pane::PaneId::PRIMARY).unwrap();
        let secondary_rect = layout.pane_rect(pane_id).unwrap();
        let layer = scene.build_series_layer(&layout);
        let primary_render = layer
            .series
            .iter()
            .find(|item| item.series_id == primary_id)
            .unwrap();
        let secondary_render = layer
            .series
            .iter()
            .find(|item| item.series_id == secondary_id)
            .unwrap();

        assert_eq!(primary_render.pane_id, crate::pane::PaneId::PRIMARY);
        assert_eq!(secondary_render.pane_id, pane_id);
        assert!(primary_render.candles.iter().all(|bar| {
            bar.high_y.min(bar.low_y) >= primary_rect.top as f32
                && bar.high_y.max(bar.low_y) <= primary_rect.bottom as f32
        }));
        assert!(secondary_render.candles.iter().all(|bar| {
            bar.high_y.min(bar.low_y) >= secondary_rect.top as f32
                && bar.high_y.max(bar.low_y) <= secondary_rect.bottom as f32
        }));
        assert!(primary_rect.bottom <= secondary_rect.top);
    }

    #[test]
    fn scene_renders_independent_histograms_on_assigned_scales_and_shared_time_indices() {
        use crate::price_scale::{PriceScale, PriceScaleId};

        let candle_id = SeriesId::new(8_001);
        let paired_histogram_id = SeriesId::new(8_002);
        let overlay_histogram_id = SeriesId::new(8_003);
        let overlay_scale_id = PriceScaleId::new(8_004);
        let times = [
            TimePoint::new(0, 60_000, 60_000).unwrap(),
            TimePoint::new(60_000, 120_000, 60_000).unwrap(),
            TimePoint::new(120_000, 180_000, 60_000).unwrap(),
        ];
        let mut candles = CandlestickSeries::new(candle_id);
        candles
            .replace_all([
                CandlestickPoint::new(times[0], 90.0, 110.0, 85.0, 100.0).unwrap(),
                CandlestickPoint::new(times[1], 100.0, 120.0, 95.0, 110.0).unwrap(),
                CandlestickPoint::new(times[2], 110.0, 130.0, 105.0, 120.0).unwrap(),
            ])
            .unwrap();
        let mut paired = HistogramSeries::new(paired_histogram_id);
        paired
            .replace_all([
                HistogramPoint::new(times[0], 10.0).unwrap(),
                HistogramPoint::new(times[1], 20.0).unwrap(),
                HistogramPoint::new(times[2], 30.0).unwrap(),
            ])
            .unwrap();
        let mut overlay = HistogramSeries::new(overlay_histogram_id);
        overlay
            .replace_all([
                HistogramPoint::new(times[0], 1_100.0).unwrap(),
                HistogramPoint::new(times[2], 1_300.0).unwrap(),
            ])
            .unwrap();
        assert!(overlay.set_baseline(Some(1_000.0)));

        let mut model = ChartModel::new();
        model.add_series(candles).unwrap();
        model.add_histogram_series(paired).unwrap();
        model.add_histogram_series(overlay).unwrap();
        model
            .add_price_scale(PriceScale::new(overlay_scale_id))
            .unwrap();
        model
            .assign_series_to_scale(overlay_histogram_id, overlay_scale_id)
            .unwrap();
        assert!(
            model
                .vertical_viewport_for_series_mut(candle_id)
                .update_auto_range(80.0, 140.0)
        );
        assert!(
            model
                .overlay_vertical_viewport_mut(overlay_scale_id)
                .unwrap()
                .update_auto_range(1_000.0, 2_000.0)
        );

        assert!(
            model
                .right_vertical_viewport_mut()
                .update_auto_range(0.0, 40.0)
        );

        let scene = ChartScene::from_model(
            &model,
            candle_id,
            paired_histogram_id,
            ChartSceneConfig {
                screen_width: 800.0,
                screen_height: 500.0,
                ..ChartSceneConfig::default()
            },
        )
        .unwrap();
        assert_eq!(
            scene
                .viewport
                .vertical_viewport_for_series(overlay_histogram_id, PaneId::PRIMARY)
                .reference(),
            model
                .vertical_viewport_for_series(overlay_histogram_id)
                .reference(),
        );
        let layout = ChartLayout::compute_with_price_axis_counts(800.0, 500.0, 0, 2);
        let layer = scene.build_series_layer(&layout);
        assert_eq!(layer.histogram_series.len(), 1);
        assert!(
            layer
                .histogram_series
                .iter()
                .all(|item| item.series_id != paired_histogram_id)
        );
        assert_eq!(layer.volume_bars.len(), 3);
        assert!(layer.volume_bars.iter().all(|bar| {
            bar.base_y >= layout.volume_panel.top as f32
                && bar.base_y <= layout.volume_panel.bottom as f32
                && bar.height.is_finite()
                && bar.height >= 0.0
        }));
        let overlay_layer = layer
            .histogram_series
            .iter()
            .find(|item| item.series_id == overlay_histogram_id)
            .unwrap();
        assert_eq!(overlay_layer.price_scale_id, Some(overlay_scale_id));
        assert_eq!(
            overlay_layer
                .bars
                .iter()
                .map(|bar| bar.index)
                .collect::<Vec<_>>(),
            vec![0, 2]
        );
        assert!(
            overlay_layer
                .bars
                .iter()
                .all(|bar| bar.top_y.is_finite() && bar.bottom_y.is_finite())
        );
        assert_eq!(overlay_layer.z_order, 2);
        assert!(overlay_layer.bars[0].bottom_y > overlay_layer.bars[0].top_y);
        let expected_baseline_y = model
            .overlay_vertical_viewport(overlay_scale_id)
            .unwrap()
            .value_to_coordinate(1_000.0, layout.plot.top, layout.plot.bottom)
            .unwrap() as f32;
        assert!((overlay_layer.bars[0].bottom_y - expected_baseline_y).abs() < 0.01);
    }

    #[test]
    fn unpaired_histogram_with_matching_length_stays_in_its_price_pane() {
        let candle_id = SeriesId::new(8_021);
        let histogram_id = SeriesId::new(8_022);
        let times = [
            TimePoint::new(0, 60_000, 60_000).unwrap(),
            TimePoint::new(60_000, 120_000, 60_000).unwrap(),
            TimePoint::new(120_000, 180_000, 60_000).unwrap(),
        ];
        let mut candles = CandlestickSeries::new(candle_id);
        candles
            .replace_all([
                CandlestickPoint::new(times[0], 9.0, 11.0, 8.0, 10.0).unwrap(),
                CandlestickPoint::new(times[1], 10.0, 12.0, 9.0, 11.0).unwrap(),
            ])
            .unwrap();
        let mut histogram = HistogramSeries::new(histogram_id);
        histogram
            .replace_all([
                HistogramPoint::new(times[1], 20.0).unwrap(),
                HistogramPoint::new(times[2], 30.0).unwrap(),
            ])
            .unwrap();
        let mut model = ChartModel::new();
        model.add_series(candles).unwrap();
        model.add_histogram_series(histogram).unwrap();

        let scene =
            ChartScene::from_model(&model, candle_id, histogram_id, ChartSceneConfig::default())
                .unwrap();
        let layout = ChartLayout::compute(800.0, 500.0);
        let layer = scene.build_series_layer(&layout);

        assert!(layer.volume_bars.is_empty());
        let histogram_layer = layer
            .histogram_series
            .iter()
            .find(|layer| layer.series_id == histogram_id)
            .unwrap();
        assert_eq!(histogram_layer.bars.len(), 2);
        assert_eq!(histogram_layer.pane_id, crate::pane::PaneId::PRIMARY);
    }

    #[test]
    fn scene_renders_each_candlestick_series_with_its_assigned_viewport() {
        use crate::price_scale::{PriceScale, PriceScaleId};

        let primary_id = SeriesId::new(1);
        let secondary_id = SeriesId::new(3);
        let volume_id = SeriesId::new(2);
        let scale_id = PriceScaleId::new(77);
        let first = TimePoint::new(0, 60_000, 60_000).unwrap();
        let second = TimePoint::new(60_000, 120_000, 60_000).unwrap();
        let third = TimePoint::new(120_000, 180_000, 60_000).unwrap();

        let primary = [
            CandlestickPoint::new(first, 100.0, 105.0, 95.0, 102.0).unwrap(),
            CandlestickPoint::new(second, 102.0, 108.0, 99.0, 105.0).unwrap(),
            CandlestickPoint::new(third, 105.0, 110.0, 101.0, 108.0).unwrap(),
        ];
        let secondary = [
            CandlestickPoint::new(first, 1_000.0, 1_050.0, 950.0, 1_020.0).unwrap(),
            CandlestickPoint::new(third, 1_020.0, 1_080.0, 990.0, 1_050.0).unwrap(),
        ];
        let volumes = [
            HistogramPoint::new(first, 400.0).unwrap(),
            HistogramPoint::new(second, 500.0).unwrap(),
            HistogramPoint::new(third, 600.0).unwrap(),
        ];

        let mut primary_series = CandlestickSeries::new(primary_id);
        primary_series.replace_all(primary).unwrap();
        let mut secondary_series = CandlestickSeries::new(secondary_id);
        secondary_series.replace_all(secondary).unwrap();
        let mut volume_series = HistogramSeries::new(volume_id);
        volume_series.replace_all(volumes).unwrap();

        let mut model = ChartModel::new();
        model.add_series(primary_series).unwrap();
        model.add_series(secondary_series).unwrap();
        model.add_histogram_series(volume_series).unwrap();
        model.add_price_scale(PriceScale::new(scale_id)).unwrap();
        model
            .assign_series_to_scale(secondary_id, scale_id)
            .unwrap();

        assert!(
            model
                .vertical_viewport_for_series_mut(primary_id)
                .set_reference(20.0, 100.0)
        );
        assert!(
            model
                .overlay_vertical_viewport_mut(scale_id)
                .unwrap()
                .set_reference(1_000.0, 900.0)
        );

        let scene = ChartScene::from_model(
            &model,
            primary_id,
            volume_id,
            ChartSceneConfig {
                screen_width: 800.0,
                screen_height: 500.0,
                ..ChartSceneConfig::default()
            },
        )
        .unwrap();
        assert_eq!(
            scene
                .viewport
                .vertical_viewport_for_series(secondary_id, PaneId::PRIMARY)
                .reference(),
            model.vertical_viewport_for_series(secondary_id).reference(),
        );
        let layout = ChartLayout::compute_with_price_axis_counts(800.0, 500.0, 0, 2);
        let layer = scene.build_series_layer(&layout);

        assert_eq!(layer.series.len(), 2);
        let primary_render = layer
            .series
            .iter()
            .find(|item| item.series_id == primary_id)
            .unwrap();
        let secondary_render = layer
            .series
            .iter()
            .find(|item| item.series_id == secondary_id)
            .unwrap();
        assert_eq!(primary_render.price_scale_id, None);
        assert_eq!(secondary_render.price_scale_id, Some(scale_id));
        assert_eq!(primary_render.z_order, 0);
        assert_eq!(secondary_render.z_order, 1);

        assert_eq!(
            secondary_render
                .candles
                .iter()
                .map(|candle| candle.index)
                .collect::<Vec<_>>(),
            vec![0, 2]
        );
        assert!(secondary_render.candles[0].center_x < secondary_render.candles[1].center_x);
        assert_ne!(
            primary_render.candles[0].close_y,
            secondary_render.candles[0].close_y
        );
    }

    #[test]
    fn assigned_series_rendering_respects_log_percentage_and_inverted_transforms() {
        use crate::price_scale::{PriceScale, PriceScaleId};
        let primary_id = SeriesId::new(7_001);
        let secondary_id = SeriesId::new(7_002);
        let histogram_id = SeriesId::new(7_003);
        let scale_id = PriceScaleId::new(7_004);
        let times = [
            TimePoint::new(0, 60_000, 60_000).unwrap(),
            TimePoint::new(60_000, 120_000, 60_000).unwrap(),
        ];
        let mut primary = CandlestickSeries::new(primary_id);
        primary
            .replace_all([
                CandlestickPoint::new(times[0], 90.0, 110.0, 85.0, 100.0).unwrap(),
                CandlestickPoint::new(times[1], 100.0, 130.0, 95.0, 120.0).unwrap(),
            ])
            .unwrap();
        let mut secondary = CandlestickSeries::new(secondary_id);
        secondary
            .replace_all([
                CandlestickPoint::new(times[0], 900.0, 1_100.0, 850.0, 1_000.0).unwrap(),
                CandlestickPoint::new(times[1], 1_000.0, 1_300.0, 950.0, 1_200.0).unwrap(),
            ])
            .unwrap();
        let mut histogram = HistogramSeries::new(histogram_id);
        histogram
            .replace_all([
                HistogramPoint::new(times[0], 400.0).unwrap(),
                HistogramPoint::new(times[1], 500.0).unwrap(),
            ])
            .unwrap();
        let mut model = ChartModel::new();
        model.add_series(primary).unwrap();
        model.add_series(secondary).unwrap();
        model.add_histogram_series(histogram).unwrap();
        model.add_price_scale(PriceScale::new(scale_id)).unwrap();
        model
            .assign_series_to_scale(secondary_id, scale_id)
            .unwrap();
        assert!(
            model
                .vertical_viewport_for_series_mut(primary_id)
                .update_auto_range(80.0, 140.0)
        );
        let viewport = model.overlay_vertical_viewport_mut(scale_id).unwrap();
        viewport.set_percentage_base(1_000.0).unwrap();
        viewport.set_scale_type(PriceScaleType::Percentage).unwrap();
        assert!(viewport.update_auto_range(800.0, 1_400.0));
        let config = ChartSceneConfig {
            screen_width: 800.0,
            screen_height: 500.0,
            ..ChartSceneConfig::default()
        };
        let layout = ChartLayout::compute_with_price_axis_counts(800.0, 500.0, 0, 2);
        let scene =
            ChartScene::from_model(&model, primary_id, histogram_id, config.clone()).unwrap();
        let percentage_layer = scene.build_series_layer(&layout);
        let percentage_secondary = percentage_layer
            .series
            .iter()
            .find(|layer| layer.series_id == secondary_id)
            .unwrap();
        assert_eq!(percentage_secondary.candles.len(), 2);
        assert!(
            percentage_secondary
                .candles
                .iter()
                .all(|candle| candle.close_y.is_finite())
        );
        model
            .overlay_vertical_viewport_mut(scale_id)
            .unwrap()
            .set_inverted(true);
        let inverted_scene =
            ChartScene::from_model(&model, primary_id, histogram_id, config.clone()).unwrap();
        let inverted_layer = inverted_scene.build_series_layer(&layout);
        let inverted_secondary = inverted_layer
            .series
            .iter()
            .find(|layer| layer.series_id == secondary_id)
            .unwrap();
        assert!(inverted_secondary.candles[1].close_y > inverted_secondary.candles[0].close_y);
        let viewport = model.overlay_vertical_viewport_mut(scale_id).unwrap();
        viewport.set_inverted(false);
        viewport
            .set_scale_type(PriceScaleType::Logarithmic)
            .unwrap();
        assert!(viewport.update_auto_range(800.0, 1_400.0));
        let logarithmic_scene =
            ChartScene::from_model(&model, primary_id, histogram_id, config).unwrap();
        let logarithmic_layer = logarithmic_scene.build_series_layer(&layout);
        let logarithmic_secondary = logarithmic_layer
            .series
            .iter()
            .find(|layer| layer.series_id == secondary_id)
            .unwrap();
        assert!(
            logarithmic_secondary
                .candles
                .iter()
                .all(|candle| candle.close_y.is_finite())
        );
        assert_ne!(
            logarithmic_secondary.candles[0].close_y,
            percentage_secondary.candles[0].close_y
        );
    }
    #[test]
    fn scene_is_composed_from_native_model_series() {
        let candle_id = SeriesId::new(1);
        let volume_id = SeriesId::new(2);
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();
        let candle = CandlestickPoint::new(time, 10.0, 12.0, 9.0, 11.0).unwrap();
        let volume = HistogramPoint::new(time, 450.0).unwrap();
        let mut candle_series = CandlestickSeries::new(candle_id);
        candle_series.replace_all([candle]).unwrap();
        let mut volume_series = HistogramSeries::new(volume_id);
        volume_series.replace_all([volume]).unwrap();
        let mut model = ChartModel::new();
        assert!(model.vertical_viewport_mut().set_reference(5.0, 10.5));
        assert!(model.horizontal_viewport_mut().set_bar_spacing(14.0));
        model.add_series(candle_series).unwrap();
        model.add_histogram_series(volume_series).unwrap();

        let scene = ChartScene::from_model(
            &model,
            candle_id,
            volume_id,
            ChartSceneConfig {
                screen_width: 640.0,
                screen_height: 480.0,
                ..ChartSceneConfig::default()
            },
        )
        .unwrap();

        assert_eq!(scene.candlestick_points, &[candle]);
        assert_eq!(scene.histogram_points, &[volume]);
        assert_eq!(scene.candle_count, 1);
        assert_eq!(scene.max_volume, 450.0);
        assert_eq!(scene.screen_width, 640.0);
        assert_eq!(scene.center_price, 10.5);
        assert_eq!(scene.price_range, 5.0);
        assert_eq!(scene.price_axis_contexts.len(), 1);
        let primary_axis = scene.price_axis_contexts[0].clone();
        assert_eq!(primary_axis.series_id, candle_id);
        assert_eq!(primary_axis.scale_id, None);
        assert_eq!(primary_axis.side, crate::price_scale::PriceScaleSide::Right);
        assert_eq!(primary_axis.last_price, Some(11.0));
        assert_eq!(primary_axis.viewport.zoom_y(), scene.viewport.zoom_y());
        assert_eq!(scene.viewport.candle_spacing(), 14.0);
    }

    #[test]
    fn time_axis_ticks_use_shared_timestamps_missing_from_the_primary_series() {
        const DAY_MS: i64 = 86_400_000;
        let candle_id = SeriesId::new(901);
        let histogram_id = SeriesId::new(902);
        let first = 1_704_067_200_000_i64;
        let candle_points = [
            CandlestickPoint::new(
                TimePoint::new(first, first + DAY_MS, DAY_MS).unwrap(),
                100.0,
                105.0,
                95.0,
                102.0,
            )
            .unwrap(),
            CandlestickPoint::new(
                TimePoint::new(first + 4 * DAY_MS, first + 5 * DAY_MS, DAY_MS).unwrap(),
                102.0,
                108.0,
                99.0,
                105.0,
            )
            .unwrap(),
        ];
        let histogram_points = (1..=3)
            .map(|day| {
                HistogramPoint::new(
                    TimePoint::new(first + day * DAY_MS, first + (day + 1) * DAY_MS, DAY_MS)
                        .unwrap(),
                    500.0,
                )
                .unwrap()
            })
            .collect::<Vec<_>>();
        let mut candles = CandlestickSeries::new(candle_id);
        candles.replace_all(candle_points).unwrap();
        let mut histogram = HistogramSeries::new(histogram_id);
        histogram.replace_all(histogram_points).unwrap();

        let mut model = ChartModel::new();
        model.add_series(candles).unwrap();
        model.add_histogram_series(histogram).unwrap();
        assert!(model.horizontal_viewport_mut().set_bar_spacing(100.0));

        let mut scene =
            ChartScene::from_model(&model, candle_id, histogram_id, ChartSceneConfig::default())
                .unwrap();
        assert_eq!(scene.candlestick_points.len(), 2);
        assert_eq!(scene.candle_count, 5);
        assert_eq!(
            scene.time_scale_timestamps,
            Some(
                &[
                    first,
                    first + DAY_MS,
                    first + 2 * DAY_MS,
                    first + 3 * DAY_MS,
                    first + 4 * DAY_MS
                ][..]
            )
        );

        let ticks = scene.build_time_axis_ticks(TimeAxisConfig {
            left: 0.0,
            right: 1_000.0,
            logical_count: scene.candle_count,
        });
        assert!(
            ticks
                .iter()
                .any(|tick| tick.timestamp_ms == first + 2 * DAY_MS)
        );

        let layout = ChartLayout::compute(1_000.0, 600.0);
        let logical_x = scene.viewport.logical_to_screen(
            2.0,
            scene.candle_count.checked_sub(1),
            layout.plot_width(),
        );
        scene.crosshair_pos = Some(ScreenPoint {
            x: layout.plot.left + logical_x,
            y: (layout.plot.top + layout.plot.bottom) * 0.5,
        });
        let crosshair = scene.build_crosshair_render(&layout).unwrap();
        assert_eq!(
            crosshair.time_label,
            crate::time_scale::TimeScale::format_timestamp_label(first + 2 * DAY_MS)
        );
    }

    #[test]
    fn overlay_layer_builds_independent_default_left_and_right_price_axes() {
        let candle_id = SeriesId::new(81);
        let histogram_id = SeriesId::new(82);
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();
        let candle = CandlestickPoint::new(time, 10.0, 12.0, 9.0, 11.0).unwrap();
        let histogram = HistogramPoint::new(time, 24.0).unwrap();
        let mut candles = CandlestickSeries::new(candle_id);
        candles.replace_all([candle]).unwrap();
        let mut histogram_series = HistogramSeries::new(histogram_id);
        histogram_series.replace_all([histogram]).unwrap();

        let mut model = ChartModel::new();
        model.add_series(candles).unwrap();
        model.add_histogram_series(histogram_series).unwrap();
        model
            .assign_series_to_default_scale(histogram_id, crate::price_scale::PriceScaleSide::Left)
            .unwrap();
        assert!(model.left_vertical_viewport_mut().set_reference(40.0, 10.0));
        assert!(model.vertical_viewport_mut().set_reference(10.0, 10.0));

        let mut scene = ChartScene::from_model(
            &model,
            candle_id,
            histogram_id,
            ChartSceneConfig {
                screen_width: 800.0,
                screen_height: 500.0,
                ..ChartSceneConfig::default()
            },
        )
        .unwrap();
        let (left_count, right_count) = model.price_axis_counts();
        let layout =
            ChartLayout::compute_with_price_axis_counts(800.0, 500.0, left_count, right_count);
        let layer = scene.build_overlay_layer(&layout);

        assert_eq!(layer.price_axes.len(), 2);
        let left = layer
            .price_axes
            .iter()
            .find(|axis| axis.side == crate::price_scale::PriceScaleSide::Left)
            .unwrap();
        let right = layer
            .price_axes
            .iter()
            .find(|axis| axis.side == crate::price_scale::PriceScaleSide::Right)
            .unwrap();
        assert_eq!(left.series_id, histogram_id);
        assert_eq!(right.series_id, candle_id);
        assert!(!left.labels.is_empty());
        assert!(!right.labels.is_empty());
        assert!(
            left.labels
                .iter()
                .all(|label| label.x < layout.plot.left as f32)
        );
        assert!(
            right
                .labels
                .iter()
                .all(|label| label.x > layout.plot.right as f32)
        );
        assert_eq!(left.current_price_marker.as_ref().unwrap().price, 24.0);
        assert_eq!(right.current_price_marker.as_ref().unwrap().price, 11.0);
        assert_ne!(
            left.current_price_marker.as_ref().unwrap().y,
            right.current_price_marker.as_ref().unwrap().y
        );
        let runtime = crate::localization_runtime::ChartLocalizationRuntime::new(
            crate::localization::LocalizationOptions::default(),
            crate::localization_runtime::ChartFormatters::new(),
        )
        .unwrap()
        .with_series_price_formatters(
            crate::localization_runtime::SeriesPriceFormatters::new().with_formatter(
                histogram_id,
                1,
                |value| format!("hist:{value:.1}"),
            ),
        );
        scene.crosshair_pos = Some(ScreenPoint {
            x: (layout.plot.left + layout.plot.right) * 0.5,
            y: (layout.plot.top + layout.plot.bottom) * 0.5,
        });
        let localized = scene.build_overlay_layer_with_runtime(&layout, &runtime);
        let crosshair = localized.crosshair.as_ref().unwrap();
        assert_eq!(crosshair.price_labels.len(), 2);
        let crosshair_left = crosshair
            .price_labels
            .iter()
            .find(|label| label.series_id == histogram_id)
            .unwrap();
        let crosshair_right = crosshair
            .price_labels
            .iter()
            .find(|label| label.series_id == candle_id)
            .unwrap();
        assert!(crosshair_left.label.starts_with("hist:"));
        assert!(!crosshair_right.label.starts_with("hist:"));
        assert!(crosshair_left.marker_right < layout.plot.left as f32);
        assert!(crosshair_right.marker_left > layout.plot.right as f32);
        let localized_left = localized
            .price_axes
            .iter()
            .find(|axis| axis.series_id == histogram_id)
            .unwrap();
        assert!(
            localized_left
                .labels
                .iter()
                .all(|label| label.text.starts_with("hist:"))
        );
        assert!(
            localized_left
                .current_price_marker
                .as_ref()
                .unwrap()
                .label
                .starts_with("hist:")
        );
    }

    #[test]
    fn explicit_right_axis_keeps_reserved_default_column_when_default_scale_is_empty() {
        let candle_id = SeriesId::new(701);
        let histogram_id = SeriesId::new(702);
        let right_scale_id = crate::price_scale::PriceScaleId::new(9702);
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();
        let candle = CandlestickPoint::new(time, 10.0, 12.0, 9.0, 11.0).unwrap();
        let histogram = HistogramPoint::new(time, 24.0).unwrap();
        let mut candles = CandlestickSeries::new(candle_id);
        candles.replace_all([candle]).unwrap();
        let mut histogram_series = HistogramSeries::new(histogram_id);
        histogram_series.replace_all([histogram]).unwrap();

        let mut model = ChartModel::new();
        model.add_series(candles).unwrap();
        model.add_histogram_series(histogram_series).unwrap();
        model
            .assign_series_to_default_scale(candle_id, crate::price_scale::PriceScaleSide::Left)
            .unwrap();
        model
            .add_price_scale(crate::price_scale::PriceScale::new(right_scale_id))
            .unwrap();
        model
            .assign_series_to_scale(histogram_id, right_scale_id)
            .unwrap();
        assert!(model.left_vertical_viewport_mut().set_reference(10.0, 10.0));
        assert!(
            model
                .overlay_vertical_viewport_mut(right_scale_id)
                .unwrap()
                .set_reference(30.0, 20.0)
        );

        let mut scene = ChartScene::from_model(
            &model,
            candle_id,
            histogram_id,
            ChartSceneConfig {
                screen_width: 900.0,
                screen_height: 600.0,
                ..ChartSceneConfig::default()
            },
        )
        .unwrap();
        let (left_count, right_count) = model.price_axis_counts();
        assert_eq!((left_count, right_count), (1, 2));
        assert_eq!(scene.price_axis_contexts.len(), 2);
        let explicit_right = scene
            .price_axis_contexts
            .iter()
            .find(|context| context.series_id == histogram_id)
            .unwrap();
        assert_eq!(explicit_right.axis_index, 1);

        let layout =
            ChartLayout::compute_with_price_axis_counts(900.0, 600.0, left_count, right_count);
        let layer = scene.build_overlay_layer(&layout);
        let axis = layer
            .price_axes
            .iter()
            .find(|axis| axis.series_id == histogram_id)
            .unwrap();
        let expected_rect = layout.right_price_axis(1).unwrap();
        assert_eq!(axis.labels[0].x, (expected_rect.left + 9.0) as f32);
        let marker = axis.current_price_marker.as_ref().unwrap();
        assert_eq!(marker.axis_marker_left, expected_rect.left as f32 + 1.0);
        assert_eq!(marker.axis_marker_right, expected_rect.right as f32 - 1.0);

        scene.crosshair_pos = Some(ScreenPoint {
            x: (layout.plot.left + layout.plot.right) * 0.5,
            y: (layout.plot.top + layout.plot.bottom) * 0.5,
        });
        let crosshair = scene.build_crosshair_render(&layout).unwrap();
        let active_pane = layout.pane_rect(crosshair.pane_id).unwrap();
        assert_eq!(crosshair.horizontal_line_left, active_pane.left as f32);
        assert_eq!(crosshair.horizontal_line_right, active_pane.right as f32);
        assert_eq!(crosshair.vertical_line_top, layout.plot.top as f32);
        assert_eq!(crosshair.vertical_line_bottom, layout.plot.bottom as f32);
        let crosshair_axis = crosshair
            .price_labels
            .iter()
            .find(|label| label.series_id == histogram_id)
            .unwrap();
        assert_eq!(crosshair_axis.marker_left, expected_rect.left as f32 + 1.0);
        assert_eq!(
            crosshair_axis.marker_right,
            expected_rect.right as f32 - 1.0
        );
    }

    #[test]
    fn scene_uses_the_viewport_of_its_assigned_default_price_scale() {
        let candle_id = SeriesId::new(71);
        let volume_id = SeriesId::new(72);
        let mut model = ChartModel::new();
        model.add_series(CandlestickSeries::new(candle_id)).unwrap();
        model
            .add_histogram_series(HistogramSeries::new(volume_id))
            .unwrap();
        model
            .assign_series_to_default_scale(candle_id, crate::price_scale::PriceScaleSide::Left)
            .unwrap();
        assert!(model.left_vertical_viewport_mut().set_reference(25.0, 12.5));
        assert!(model.vertical_viewport_mut().set_reference(250.0, 125.0));

        let scene =
            ChartScene::from_model(&model, candle_id, volume_id, ChartSceneConfig::default())
                .unwrap();

        assert_eq!(scene.price_range, 25.0);
        assert_eq!(scene.center_price, 12.5);
        assert_eq!(
            scene.viewport.zoom_y(),
            model.left_vertical_viewport().zoom()
        );
    }

    #[test]
    fn scene_config_can_preserve_a_visible_window_volume_scale() {
        let candle_id = SeriesId::new(1);
        let volume_id = SeriesId::new(2);
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();
        let candle = CandlestickPoint::new(time, 10.0, 12.0, 9.0, 11.0).unwrap();
        let volume = HistogramPoint::new(time, 450.0).unwrap();
        let mut candle_series = CandlestickSeries::new(candle_id);
        candle_series.replace_all([candle]).unwrap();
        let mut volume_series = HistogramSeries::new(volume_id);
        volume_series.replace_all([volume]).unwrap();
        let mut model = ChartModel::new();
        model.add_series(candle_series).unwrap();
        model.add_histogram_series(volume_series).unwrap();

        let scene = ChartScene::from_model(
            &model,
            candle_id,
            volume_id,
            ChartSceneConfig {
                max_volume: Some(125.0),
                ..ChartSceneConfig::default()
            },
        )
        .unwrap();

        assert_eq!(scene.max_volume, 125.0);
    }

    #[test]
    fn scene_captures_price_formats_from_its_model_series() {
        let candle_id = SeriesId::new(31);
        let volume_id = SeriesId::new(32);
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();
        let candle = CandlestickPoint::new(time, 10.0, 12.0, 9.0, 11.0).unwrap();
        let volume = HistogramPoint::new(time, 450.0).unwrap();
        let mut candle_series = CandlestickSeries::new(candle_id);
        candle_series.replace_all([candle]).unwrap();
        let mut volume_series = HistogramSeries::new(volume_id);
        volume_series.replace_all([volume]).unwrap();
        let mut model = ChartModel::new();
        model.add_series(candle_series).unwrap();
        model.add_histogram_series(volume_series).unwrap();
        let price_format = PriceFormat::new(
            crate::price_format::PriceFormatKind::Price,
            Some(4),
            0.0001,
            None,
        )
        .unwrap();
        let volume_format = PriceFormat::new(
            crate::price_format::PriceFormatKind::Volume,
            Some(1),
            1.0,
            None,
        )
        .unwrap();
        model
            .set_series_price_format(candle_id, price_format)
            .unwrap();
        model
            .set_series_price_format(volume_id, volume_format)
            .unwrap();

        let scene =
            ChartScene::from_model(&model, candle_id, volume_id, ChartSceneConfig::default())
                .unwrap();

        assert_eq!(scene.price_format, price_format);
        assert_eq!(scene.volume_format, volume_format);
    }
    #[test]
    fn shared_scale_uses_lowest_z_order_series_price_formatter_source() {
        let first_id = SeriesId::new(41);
        let second_id = SeriesId::new(42);
        let volume_id = SeriesId::new(43);
        let scale_id = crate::price_scale::PriceScaleId::new(9);
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();
        let candle = CandlestickPoint::new(time, 10.0, 12.0, 9.0, 11.0).unwrap();
        let volume = HistogramPoint::new(time, 450.0).unwrap();
        let mut first = CandlestickSeries::new(first_id);
        first.replace_all([candle]).unwrap();
        let mut second = CandlestickSeries::new(second_id);
        second.replace_all([candle]).unwrap();
        let mut histogram = HistogramSeries::new(volume_id);
        histogram.replace_all([volume]).unwrap();
        let first_format = PriceFormat::new(
            crate::price_format::PriceFormatKind::Price,
            Some(2),
            0.01,
            None,
        )
        .unwrap();
        let second_format = PriceFormat::new(
            crate::price_format::PriceFormatKind::Price,
            Some(5),
            0.00001,
            None,
        )
        .unwrap();
        first.set_price_format(first_format);
        second.set_price_format(second_format);

        let mut model = ChartModel::new();
        model.add_series(first).unwrap();
        model.add_series(second).unwrap();
        model.add_histogram_series(histogram).unwrap();
        model
            .add_price_scale(crate::price_scale::PriceScale::new(scale_id))
            .unwrap();
        model.assign_series_to_scale(first_id, scale_id).unwrap();
        model.assign_series_to_scale(second_id, scale_id).unwrap();

        let scene =
            ChartScene::from_model(&model, second_id, volume_id, ChartSceneConfig::default())
                .unwrap();

        assert_eq!(scene.price_format, first_format);
        assert_ne!(scene.price_format, second_format);
        assert_eq!(scene.price_axis_contexts.len(), 2);
        let axis = scene
            .price_axis_contexts
            .iter()
            .find(|axis| axis.scale_id == Some(scale_id))
            .cloned()
            .expect("explicit scale axis context");
        assert_eq!(axis.series_id, first_id);
        assert_eq!(axis.side, crate::price_scale::PriceScaleSide::Right);
        assert_eq!(axis.last_price, Some(11.0));
        assert!(
            scene
                .price_axis_contexts
                .iter()
                .any(|axis| axis.scale_id.is_none() && axis.series_id == volume_id)
        );
    }
    #[test]
    fn scene_model_constructor_rejects_wrong_series_kinds() {
        let candle_id = SeriesId::new(1);
        let volume_id = SeriesId::new(2);
        let mut model = ChartModel::new();
        model.add_series(CandlestickSeries::new(candle_id)).unwrap();
        model
            .add_histogram_series(HistogramSeries::new(volume_id))
            .unwrap();

        assert_eq!(
            ChartScene::from_model(&model, volume_id, candle_id, ChartSceneConfig::default(),)
                .unwrap_err(),
            ChartSceneModelError::ExpectedCandlestickSeries(volume_id)
        );
        assert_eq!(
            ChartScene::from_model(
                &model,
                candle_id,
                SeriesId::new(99),
                ChartSceneConfig::default(),
            )
            .unwrap_err(),
            ChartSceneModelError::UnknownHistogramSeries(SeriesId::new(99))
        );
    }
}
