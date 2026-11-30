use crate::axes::{
    PriceAxisConfig, TimeAxisConfig, VolumeAxisConfig, format_price_axis_label, price_axis_ticks,
    time_axis_ticks, volume_axis_ticks,
};
use crate::chart_model::ChartModel;
use crate::coordinates::{ScreenPoint, VisibleRange, screen_to_chart_point};
use crate::histogram::HistogramPoint;
use crate::horizontal_viewport::HorizontalViewport;
use crate::icu_localization::IcuDateTimeFormatter;
use crate::layout::ChartLayout;
use crate::price_format::PriceFormat;
use crate::price_scale::PriceScaleType;
use crate::rendering::{CandleRender, VolumeBarRender};
use crate::series::CandlestickPoint;
use crate::series::SeriesId;
use crate::series_collection::ChartSeriesRef;
use crate::series_rendering::{SeriesRenderContext, SeriesRenderStyle, build_series_render_data};
use crate::vertical_viewport::VerticalViewport;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartViewportSnapshot {
    horizontal: HorizontalViewport,
    vertical: VerticalViewport,
}

impl ChartViewportSnapshot {
    pub fn new(horizontal: HorizontalViewport, vertical: VerticalViewport) -> Self {
        Self {
            horizontal,
            vertical,
        }
    }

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

    pub fn logical_to_screen(&self, logical: f64, last: Option<usize>, width: f64) -> f64 {
        self.horizontal
            .logical_to_coordinate(logical, last, width)
            .unwrap_or(width / 2.0)
    }

    pub fn right_offset(&self) -> f64 {
        self.horizontal.right_offset()
    }

    pub fn candle_spacing(&self) -> f64 {
        self.horizontal.bar_spacing()
    }
    pub fn screen_to_logical(&self, x: f64, last: Option<usize>, width: f64) -> f64 {
        self.horizontal
            .coordinate_to_logical(x, last, width)
            .unwrap_or_default()
    }

    pub fn zoom_x(&self) -> f64 {
        self.horizontal.bar_spacing() / crate::horizontal_viewport::DEFAULT_BAR_SPACING
    }

    pub fn scale_value_to_price(&self, value: f64) -> Option<f64> {
        self.vertical
            .scale_type()
            .from_scale_value(value, self.vertical.percentage_base())
    }

    pub fn price_to_scale_value(&self, price: f64) -> Option<f64> {
        self.vertical.to_scale_value(price)
    }

    pub fn price_at_coordinate(&self, y: f64, top: f64, bottom: f64) -> Option<f64> {
        self.vertical.coordinate_to_value(y, top, bottom)
    }

    pub fn price_to_coordinate(&self, price: f64, top: f64, bottom: f64) -> Option<f64> {
        self.vertical.value_to_coordinate(price, top, bottom)
    }

    pub fn zoom_y(&self) -> f64 {
        self.vertical.zoom()
    }
    pub fn offset_y(&self) -> f64 {
        self.vertical.offset()
    }
    pub fn price_scale_type(&self) -> PriceScaleType {
        self.vertical.scale_type()
    }
    pub fn price_scale_percentage_base(&self) -> Option<f64> {
        self.vertical.percentage_base()
    }
    pub fn price_scale_inverted(&self) -> bool {
        self.vertical.is_inverted()
    }
}

use crate::rendering::RenderColor;

#[derive(Debug, Clone)]
pub struct PriceAxisLabel {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub right_aligned: bool,
    pub color: RenderColor,
}

#[derive(Debug, Clone)]
pub struct TimeAxisLabel {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub color: RenderColor,
}

#[derive(Debug, Clone)]
pub struct VolumeAxisLabel {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub color: RenderColor,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AxisTickMarkRender {
    pub start_x: f32,
    pub start_y: f32,
    pub end_x: f32,
    pub end_y: f32,
    pub color: RenderColor,
    pub width: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceRender {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub color: RenderColor,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DividerRender {
    pub start_x: f32,
    pub start_y: f32,
    pub end_x: f32,
    pub end_y: f32,
    pub color: RenderColor,
    pub width: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridLineRender {
    pub start_x: f32,
    pub start_y: f32,
    pub end_x: f32,
    pub end_y: f32,
    pub color: RenderColor,
    pub width: f32,
}

#[derive(Debug, Clone)]
pub struct CurrentPriceMarker {
    pub price: f64,
    pub y: f32,
    pub line_start_x: f32,
    pub line_end_x: f32,
    pub axis_marker_left: f32,
    pub axis_marker_right: f32,
    pub axis_marker_top: f32,
    pub axis_marker_bottom: f32,
    pub axis_on_left: bool,
    pub label: String,
    pub color: RenderColor,
    pub line_color: RenderColor,
    pub line_width: f32,
    pub marker_corner_radius: u8,
    pub label_font_size: f32,
    pub label_color: RenderColor,
}

#[derive(Debug, Clone)]
pub struct CrosshairRender {
    pub x: f32,
    pub y: f32,
    pub plot_left: f32,
    pub plot_right: f32,
    pub plot_top: f32,
    pub plot_bottom: f32,
    pub price_marker_left: f32,
    pub price_marker_right: f32,
    pub price_marker_top: f32,
    pub price_marker_bottom: f32,
    pub time_marker_left: f32,
    pub time_marker_right: f32,
    pub time_marker_top: f32,
    pub time_marker_bottom: f32,
    pub price: f64,
    pub index: usize,
    pub price_label: String,
    pub time_label: String,
    pub color: RenderColor,
    pub line_width: f32,
    pub marker_corner_radius: u8,
    pub label_font_size: f32,
    pub label_color: RenderColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InvalidationReason {
    #[default]
    None,
    CursorOnly,
    Overlay,
    SeriesData,
    ScaleLayout,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InvalidationMask {
    pub level: InvalidationReason,
}

impl InvalidationMask {
    pub fn none() -> Self {
        Self {
            level: InvalidationReason::None,
        }
    }

    pub fn is_none(&self) -> bool {
        self.level == InvalidationReason::None
    }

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
            price_format: PriceFormat::default(),
            price_formatter_source: SeriesId::new(0),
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
        let scene = sample_scene(&candles, &volumes);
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
pub struct RenderLayer {
    pub candles: Vec<CandleRender>,
    pub volume_bars: Vec<VolumeBarRender>,
    pub price_axis_labels: Vec<PriceAxisLabel>,
    pub time_axis_labels: Vec<TimeAxisLabel>,
    pub volume_axis_labels: Vec<VolumeAxisLabel>,
    pub price_axis_tick_marks: Vec<AxisTickMarkRender>,
    pub time_axis_tick_marks: Vec<AxisTickMarkRender>,
    pub surfaces: Vec<SurfaceRender>,
    pub dividers: Vec<DividerRender>,
    pub grid_lines: Vec<GridLineRender>,
    pub current_price_marker: Option<CurrentPriceMarker>,
    pub crosshair: Option<CrosshairRender>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartSceneConfig {
    pub price_tick_size: f64,
    pub screen_width: f64,
    pub screen_height: f64,
    pub crosshair_pos: Option<ScreenPoint>,
    pub invalidation_mask: InvalidationMask,
    pub series_style: SeriesRenderStyle,
    pub max_volume: Option<f64>,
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
pub enum ChartSceneModelError {
    UnknownCandlestickSeries(SeriesId),
    UnknownHistogramSeries(SeriesId),
    ExpectedCandlestickSeries(SeriesId),
    ExpectedHistogramSeries(SeriesId),
}

#[derive(Debug, Clone)]
pub struct ChartScene<'a> {
    pub candlestick_points: &'a [CandlestickPoint],
    pub histogram_points: &'a [HistogramPoint],
    pub price_format: PriceFormat,
    pub price_formatter_source: SeriesId,
    pub volume_format: PriceFormat,
    pub viewport: ChartViewportSnapshot,
    pub price_range: f64,
    pub center_price: f64,
    pub price_tick_size: f64,
    pub max_volume: f64,
    pub candle_count: usize,
    pub screen_width: f64,
    pub screen_height: f64,
    pub crosshair_pos: Option<ScreenPoint>,
    pub invalidation_mask: InvalidationMask,
    pub series_style: SeriesRenderStyle,
    pub localization: crate::localization::LocalizationOptions,
}

impl<'a> ChartScene<'a> {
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

        Ok(Self {
            candlestick_points,
            histogram_points,
            price_format,
            price_formatter_source,
            volume_format,
            viewport: ChartViewportSnapshot::new(
                *model.horizontal_viewport(),
                *model.vertical_viewport_for_series(candlestick_id),
            ),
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
    pub fn with_series_style(mut self, style: SeriesRenderStyle) -> Self {
        self.series_style = style;
        self
    }

    pub fn set_series_style(&mut self, style: SeriesRenderStyle) {
        self.series_style = style;
    }

    pub fn empty() -> Self {
        Self {
            candlestick_points: &[],
            histogram_points: &[],
            price_format: PriceFormat::default(),
            price_formatter_source: SeriesId::new(0),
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
    pub fn build_overlay_layer(&self, layout: &ChartLayout) -> RenderLayer {
        if !layout.is_valid() {
            return RenderLayer::default();
        }

        let left_price_axis = layout.plot.left > 24.0;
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
        let time_ticks = time_axis_ticks(
            TimeAxisConfig {
                left: layout.plot.left,
                right: layout.plot.right,
                logical_count: self.candle_count,
            },
            &self.viewport,
            self.candlestick_points,
        );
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
                    x: if left_price_axis {
                        (layout.plot.left - 9.0) as f32
                    } else {
                        (layout.price_axis_right.left + 9.0) as f32
                    },
                    y: tick.coordinate as f32,
                    right_aligned: left_price_axis,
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
            .filter(|tick| tick.y >= layout.plot.top as f32 && tick.y <= layout.plot.bottom as f32)
            .map(|tick| AxisTickMarkRender {
                start_x: if left_price_axis {
                    layout.plot.left as f32
                } else {
                    layout.plot.right as f32
                },
                start_y: tick.y,
                end_x: if left_price_axis {
                    (layout.plot.left - 5.0) as f32
                } else {
                    (layout.plot.right + 5.0) as f32
                },
                end_y: tick.y,
                color: RenderColor::rgba(191, 198, 208, 255),
                width: 1.0,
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
        if left_price_axis {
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
        if left_price_axis {
            dividers.push(divider(
                layout.plot.left,
                layout.plot.top,
                layout.plot.left,
                layout.volume_panel.bottom,
            ));
        }
        let mut grid_lines = Vec::with_capacity(price_axis_labels.len() + time_axis_labels.len());
        for tick in &price_axis_labels {
            if tick.y >= layout.plot.top as f32 && tick.y <= layout.plot.bottom as f32 {
                grid_lines.push(GridLineRender {
                    start_x: layout.plot.left as f32,
                    start_y: tick.y,
                    end_x: layout.plot.right as f32,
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

    pub fn build_configured_overlay_layer(
        &self,
        layout: &ChartLayout,
    ) -> Result<RenderLayer, crate::icu_localization::IcuLocalizationError> {
        let localization = crate::localization::ChartLocalization::new(self.localization.clone())?;
        Ok(self.build_overlay_layer_with_chart_localization(layout, &localization))
    }

    pub fn build_overlay_layer_with_runtime(
        &self,
        layout: &ChartLayout,
        runtime: &crate::localization_runtime::ChartLocalizationRuntime,
    ) -> RenderLayer {
        let localization = runtime.localization();
        let mut layer = self.build_overlay_layer_with_chart_localization(layout, localization);
        let ticks = time_axis_ticks(
            TimeAxisConfig {
                left: layout.plot.left,
                right: layout.plot.right,
                logical_count: self.candle_count,
            },
            &self.viewport,
            self.candlestick_points,
        );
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
    pub fn set_localization_options(&mut self, options: crate::localization::LocalizationOptions) {
        self.localization = options;
    }

    pub fn build_overlay_layer_with_chart_localization(
        &self,
        layout: &ChartLayout,
        localization: &crate::localization::ChartLocalization,
    ) -> RenderLayer {
        let mut layer = self.build_overlay_layer(layout);
        let ticks = time_axis_ticks(
            TimeAxisConfig {
                left: layout.plot.left,
                right: layout.plot.right,
                logical_count: self.candle_count,
            },
            &self.viewport,
            self.candlestick_points,
        );
        for (label, tick) in layer.time_axis_labels.iter_mut().zip(ticks.iter()) {
            if let Some(formatted) = localization.format_axis_tick(tick.timestamp_ms, tick.weight) {
                label.text = formatted;
            }
        }
        layer.crosshair = self.build_crosshair_render_with_chart_localization(layout, localization);
        layer
    }
    pub fn build_overlay_layer_with_localization(
        &self,
        layout: &ChartLayout,
        formatter: &IcuDateTimeFormatter,
    ) -> RenderLayer {
        let mut layer = self.build_overlay_layer(layout);
        layer.crosshair = self.build_crosshair_render_with_formatter(layout, Some(formatter));
        layer
    }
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
            axis_marker_left: if layout.plot.left > 24.0 {
                layout.price_axis_left.left as f32 + 1.0
            } else {
                layout.price_axis_right.left as f32 + 1.0
            },
            axis_marker_right: if layout.plot.left > 24.0 {
                layout.plot.left as f32 - 1.0
            } else {
                layout.price_axis_right.right as f32 - 1.0
            },
            axis_marker_top: y as f32 - 9.0,
            axis_marker_bottom: y as f32 + 9.0,
            axis_on_left: layout.plot.left > 24.0,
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

    pub fn build_crosshair_render(&self, layout: &ChartLayout) -> Option<CrosshairRender> {
        self.build_crosshair_render_with_formatter(layout, None)
    }

    pub fn build_crosshair_render_with_formatter(
        &self,
        layout: &ChartLayout,
        formatter: Option<&IcuDateTimeFormatter>,
    ) -> Option<CrosshairRender> {
        self.build_crosshair_render_with_time_formatter(layout, |timestamp| {
            formatter.and_then(|formatter| formatter.format_crosshair_time_label(timestamp).ok())
        })
    }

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
            || self.candlestick_points.is_empty()
            || self.candle_count == 0
            || !self.price_range.is_finite()
            || self.price_range <= 0.0
            || !self.center_price.is_finite()
        {
            return None;
        }

        let point = screen_to_chart_point(screen, layout.plot.left, layout.plot.top);
        if !point.x.is_finite()
            || !point.y.is_finite()
            || point.x < 0.0
            || point.x > layout.plot_width()
            || point.y < 0.0
            || point.y > layout.plot_height()
        {
            return None;
        }

        let price = self
            .viewport
            .price_at_coordinate(point.y, 0.0, layout.plot_height())?;
        let scale_value = self.viewport.price_to_scale_value(price)?;
        let logical = self.viewport.screen_to_logical(
            point.x,
            self.candle_count.checked_sub(1),
            layout.plot_width(),
        );
        if !logical.is_finite() {
            return None;
        }
        let price_label_value = if self.viewport.price_scale_type() == PriceScaleType::Percentage {
            scale_value
        } else {
            price
        };
        let price_label = if self.viewport.price_scale_type() == PriceScaleType::Percentage {
            format_price_axis_label(
                price_label_value,
                self.price_tick_size,
                self.price_tick_size,
                self.viewport.price_scale_type(),
            )
        } else {
            self.price_format
                .format(price_label_value)
                .unwrap_or_else(|| {
                    format_price_axis_label(
                        price_label_value,
                        self.price_tick_size,
                        self.price_tick_size,
                        self.viewport.price_scale_type(),
                    )
                })
        };
        let time_label = crate::time_scale::TimeScale::logical_time_timestamp_ms(
            self.candlestick_points,
            logical,
        )
        .and_then(formatter)
        .unwrap_or_else(|| {
            crate::time_scale::TimeScale::format_logical_time_label(
                self.candlestick_points,
                logical,
            )
        });
        let time_axis_width = layout.time_axis.right - layout.time_axis.left;
        let time_center = if time_axis_width >= 112.0 {
            screen
                .x
                .clamp(layout.time_axis.left + 56.0, layout.time_axis.right - 56.0)
        } else {
            (layout.time_axis.left + layout.time_axis.right) * 0.5
        };
        Some(CrosshairRender {
            x: screen.x as f32,
            y: screen.y as f32,
            plot_left: layout.plot.left as f32,
            plot_right: layout.plot.right as f32,
            plot_top: layout.plot.top as f32,
            plot_bottom: layout.volume_panel.bottom as f32,
            price_marker_left: layout.price_axis_right.left as f32 + 1.0,
            price_marker_right: layout.price_axis_right.right as f32 - 1.0,
            price_marker_top: screen.y as f32 - 9.0,
            price_marker_bottom: screen.y as f32 + 9.0,
            time_marker_left: time_center as f32 - 55.0,
            time_marker_right: time_center as f32 + 55.0,
            time_marker_top: layout.time_axis.top as f32 + 3.0,
            time_marker_bottom: layout.time_axis.bottom as f32 - 3.0,
            price,
            index: logical.round().clamp(0.0, (self.candle_count - 1) as f64) as usize,
            price_label,
            time_label,
            color: RenderColor::rgba(104, 116, 132, 255),
            line_width: 1.0,
            marker_corner_radius: 2,
            label_font_size: 11.0,
            label_color: RenderColor::rgba(255, 255, 255, 255),
        })
    }

    pub fn build_series_layer(&self, layout: &ChartLayout) -> RenderLayer {
        if self.candlestick_points.is_empty()
            || self.histogram_points.len() != self.candlestick_points.len()
            || !self.price_range.is_finite()
            || self.price_range <= 0.0
            || !self.center_price.is_finite()
        {
            return RenderLayer::default();
        }

        let plot_width = layout.plot_width();
        let visible = self
            .viewport
            .visible_range(self.candle_count.checked_sub(1), plot_width);
        if visible.is_empty() {
            return RenderLayer::default();
        }

        let first_center_x = self.viewport.logical_to_screen(
            visible.first as f64,
            self.candle_count.checked_sub(1),
            plot_width,
        ) + layout.plot.left;
        let (candles, volume_bars) = build_series_render_data(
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
        );

        RenderLayer {
            candles,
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
        assert_eq!(scene.viewport.candle_spacing(), 14.0);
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
