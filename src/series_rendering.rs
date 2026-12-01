//! Renderer-neutral candle and histogram render data generation.

use crate::coordinates::VisibleRange;
use crate::histogram::HistogramPoint;
use crate::price_scale::PriceScaleType;
use crate::rendering::{CandleRender, RenderColor, VolumeBarRender};
use crate::series::CandlestickPoint;

#[derive(Debug, Clone, Copy, PartialEq)]
/// Visual parameters applied when converting candlestick and histogram data into render primitives.
#[allow(missing_docs)]
pub struct SeriesRenderStyle {
    pub bullish_color: RenderColor,
    pub bearish_color: RenderColor,
    pub bullish_volume_color: RenderColor,
    pub bearish_volume_color: RenderColor,
    pub candle_width_ratio: f64,
    pub min_candle_width: f64,
    pub max_candle_width: f64,
    pub wick_width: f32,
}

impl Default for SeriesRenderStyle {
    fn default() -> Self {
        Self {
            bullish_color: RenderColor::rgba(8, 153, 129, 255),
            bearish_color: RenderColor::rgba(242, 54, 69, 255),
            bullish_volume_color: RenderColor::rgba(8, 153, 129, 90),
            bearish_volume_color: RenderColor::rgba(242, 54, 69, 90),
            candle_width_ratio: 0.6,
            min_candle_width: 4.0,
            max_candle_width: 40.0,
            wick_width: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeriesRenderContext {
    pub visible_range: VisibleRange,
    pub first_center_x: f64,
    pub bar_spacing: f64,
    pub plot_top: f64,
    pub plot_height: f64,
    pub volume_panel_height: f64,
    pub volume_panel_bottom: f64,
    pub price_range: f64,
    pub center_scale_value: f64,
    pub zoom_y: f64,
    pub offset_y: f64,
    pub price_scale_type: PriceScaleType,
    pub percentage_base: Option<f64>,
    pub inverted: bool,
    pub max_volume: f64,
    pub style: SeriesRenderStyle,
}

/// Builds candlestick geometry using indices from the chart-wide logical time scale.
pub fn build_candlestick_render_data_at_indices(
    candlesticks: &[CandlestickPoint],
    logical_indices: &[usize],
    context: SeriesRenderContext,
) -> Vec<CandleRender> {
    if candlesticks.is_empty()
        || candlesticks.len() != logical_indices.len()
        || context.visible_range.is_empty()
        || !context.first_center_x.is_finite()
        || !context.bar_spacing.is_finite()
        || context.bar_spacing <= 0.0
        || !context.plot_top.is_finite()
        || !context.plot_height.is_finite()
        || context.plot_height <= 0.0
        || !context.price_range.is_finite()
        || context.price_range <= 0.0
        || !context.center_scale_value.is_finite()
        || !context.zoom_y.is_finite()
        || context.zoom_y <= 0.0
        || !context.offset_y.is_finite()
    {
        return Vec::new();
    }

    let style = context.style;
    if !style.candle_width_ratio.is_finite()
        || style.candle_width_ratio <= 0.0
        || !style.min_candle_width.is_finite()
        || !style.max_candle_width.is_finite()
        || style.min_candle_width <= 0.0
        || style.max_candle_width < style.min_candle_width
        || !style.wick_width.is_finite()
        || style.wick_width <= 0.0
    {
        return Vec::new();
    }

    let candle_width = (context.bar_spacing * style.candle_width_ratio)
        .clamp(style.min_candle_width, style.max_candle_width) as f32;
    let pixels_per_unit = context.plot_height / context.price_range * context.zoom_y;
    let direction = if context.inverted { -1.0 } else { 1.0 };
    let mut renders = Vec::with_capacity(candlesticks.len());

    for (point, logical_index) in candlesticks.iter().zip(logical_indices.iter().copied()) {
        if logical_index < context.visible_range.first || logical_index > context.visible_range.last
        {
            continue;
        }
        let price_to_y = |price: f64| -> f32 {
            let Some(value) = context
                .price_scale_type
                .to_scale_value(price, context.percentage_base)
            else {
                return f32::NAN;
            };
            let relative =
                value - context.center_scale_value - context.offset_y * context.price_range;
            (context.plot_top + context.plot_height / 2.0 - relative * pixels_per_unit * direction)
                as f32
        };
        let bullish = point.close() >= point.open();
        renders.push(CandleRender {
            index: logical_index,
            open_y: price_to_y(point.open()),
            high_y: price_to_y(point.high()),
            low_y: price_to_y(point.low()),
            close_y: price_to_y(point.close()),
            center_x: (context.first_center_x
                + (logical_index - context.visible_range.first) as f64 * context.bar_spacing)
                as f32,
            body_width: candle_width,
            wick_width: style.wick_width,
            color: if bullish {
                style.bullish_color
            } else {
                style.bearish_color
            },
            volume: 0.0,
        });
    }

    renders
}

pub fn build_series_render_data(
    candlesticks: &[CandlestickPoint],
    histograms: &[HistogramPoint],
    context: SeriesRenderContext,
) -> (Vec<CandleRender>, Vec<VolumeBarRender>) {
    if candlesticks.is_empty()
        || histograms.len() != candlesticks.len()
        || context.visible_range.is_empty()
        || !context.first_center_x.is_finite()
        || !context.bar_spacing.is_finite()
        || context.bar_spacing <= 0.0
        || !context.plot_top.is_finite()
        || !context.plot_height.is_finite()
        || context.plot_height <= 0.0
        || !context.volume_panel_height.is_finite()
        || context.volume_panel_height < 0.0
        || !context.volume_panel_bottom.is_finite()
        || !context.price_range.is_finite()
        || context.price_range <= 0.0
        || !context.center_scale_value.is_finite()
        || !context.zoom_y.is_finite()
        || context.zoom_y <= 0.0
        || !context.offset_y.is_finite()
    {
        return (Vec::new(), Vec::new());
    }

    let center_scale_value = context.center_scale_value;
    let price_pixels_per_unit = context.plot_height / context.price_range * context.zoom_y;
    let direction = if context.inverted { -1.0 } else { 1.0 };
    let style = context.style;
    if !style.candle_width_ratio.is_finite()
        || style.candle_width_ratio <= 0.0
        || !style.min_candle_width.is_finite()
        || !style.max_candle_width.is_finite()
        || style.min_candle_width <= 0.0
        || style.max_candle_width < style.min_candle_width
        || !style.wick_width.is_finite()
        || style.wick_width <= 0.0
    {
        return (Vec::new(), Vec::new());
    }
    let candle_width = (context.bar_spacing * style.candle_width_ratio)
        .clamp(style.min_candle_width, style.max_candle_width) as f32;
    let first = context.visible_range.first;
    let last = context.visible_range.last.min(candlesticks.len() - 1);
    if first > last {
        return (Vec::new(), Vec::new());
    }

    let capacity = last - first + 1;
    let mut candles = Vec::with_capacity(capacity);
    let mut volume_bars = Vec::with_capacity(capacity);

    for index in first..=last {
        let point = &candlesticks[index];
        let volume_point = &histograms[index];
        let center_x = context.first_center_x + (index - first) as f64 * context.bar_spacing;
        let price_to_y = |price: f64| -> f32 {
            let Some(scale_value) = context
                .price_scale_type
                .to_scale_value(price, context.percentage_base)
            else {
                return f32::NAN;
            };
            let relative_price =
                scale_value - center_scale_value - context.offset_y * context.price_range;
            (context.plot_top + context.plot_height / 2.0
                - relative_price * price_pixels_per_unit * direction) as f32
        };
        let bullish = point.close() >= point.open();
        let color = if bullish {
            style.bullish_color
        } else {
            style.bearish_color
        };
        let volume_color = if bullish {
            style.bullish_volume_color
        } else {
            style.bearish_volume_color
        };
        let volume = volume_point.value();
        let volume_fraction = if context.max_volume.is_finite() && context.max_volume > 0.0 {
            (volume / context.max_volume).max(0.0)
        } else {
            0.0
        };
        let volume_height = (volume_fraction * context.volume_panel_height).max(1.0) as f32;

        candles.push(CandleRender {
            index,
            open_y: price_to_y(point.open()),
            high_y: price_to_y(point.high()),
            low_y: price_to_y(point.low()),
            close_y: price_to_y(point.close()),
            center_x: center_x as f32,
            body_width: candle_width,
            wick_width: style.wick_width,
            color,
            volume,
        });
        volume_bars.push(VolumeBarRender {
            index,
            center_x: center_x as f32,
            height: volume_height,
            base_y: context.volume_panel_bottom as f32,
            color: volume_color,
        });
    }

    (candles, volume_bars)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time_point::TimePoint;

    fn context(visible_range: VisibleRange) -> SeriesRenderContext {
        SeriesRenderContext {
            visible_range,
            first_center_x: 100.0,
            bar_spacing: 20.0,
            plot_top: 10.0,
            plot_height: 200.0,
            volume_panel_height: 40.0,
            volume_panel_bottom: 260.0,
            price_range: 10.0,
            center_scale_value: 102.0,
            zoom_y: 1.0,
            offset_y: 0.0,
            price_scale_type: PriceScaleType::Linear,
            percentage_base: None,
            inverted: false,
            max_volume: 1_000.0,
            style: SeriesRenderStyle::default(),
        }
    }

    fn points() -> (Vec<CandlestickPoint>, Vec<HistogramPoint>) {
        let time_a = TimePoint::new(0, 60_000, 60_000).unwrap();
        let time_b = TimePoint::new(60_000, 120_000, 60_000).unwrap();
        (
            vec![
                CandlestickPoint::new(time_a, 100.0, 105.0, 99.0, 103.0).unwrap(),
                CandlestickPoint::new(time_b, 103.0, 108.0, 100.0, 101.0).unwrap(),
            ],
            vec![
                HistogramPoint::new(time_a, 500.0).unwrap(),
                HistogramPoint::new(time_b, 700.0).unwrap(),
            ],
        )
    }

    #[test]
    fn builds_aligned_candles_and_volume_bars_for_visible_indices() {
        let (candles, histograms) = points();
        let (renders, bars) =
            build_series_render_data(&candles, &histograms, context(VisibleRange::new(0, 1)));
        assert_eq!(renders.len(), 2);
        assert_eq!(bars.len(), 2);
        assert_eq!(renders[1].index, bars[1].index);
        assert_eq!(renders[1].volume, 700.0);
        assert_eq!(renders[0].center_x, 100.0);
        assert_eq!(renders[1].center_x, 120.0);
        assert_eq!(renders[0].color, SeriesRenderStyle::default().bullish_color);
        assert_eq!(renders[1].color, SeriesRenderStyle::default().bearish_color);
        assert_eq!(
            bars[0].color,
            SeriesRenderStyle::default().bullish_volume_color
        );
        assert_eq!(
            bars[1].color,
            SeriesRenderStyle::default().bearish_volume_color
        );
    }

    #[test]
    fn custom_series_style_controls_direction_colors_and_geometry_widths() {
        let (candles, histograms) = points();
        let mut render_context = context(VisibleRange::new(0, 1));
        render_context.style = SeriesRenderStyle {
            bullish_color: RenderColor::rgba(1, 2, 3, 255),
            bearish_color: RenderColor::rgba(4, 5, 6, 255),
            bullish_volume_color: RenderColor::rgba(7, 8, 9, 80),
            bearish_volume_color: RenderColor::rgba(10, 11, 12, 80),
            candle_width_ratio: 0.5,
            min_candle_width: 2.0,
            max_candle_width: 12.0,
            wick_width: 2.5,
        };
        let (renders, bars) = build_series_render_data(&candles, &histograms, render_context);
        assert_eq!(renders[0].color, RenderColor::rgba(1, 2, 3, 255));
        assert_eq!(renders[1].color, RenderColor::rgba(4, 5, 6, 255));
        assert_eq!(bars[0].color, RenderColor::rgba(7, 8, 9, 80));
        assert_eq!(bars[1].color, RenderColor::rgba(10, 11, 12, 80));
        assert_eq!(renders[0].body_width, 10.0);
        assert_eq!(renders[0].wick_width, 2.5);
    }

    #[test]
    fn clips_visible_range_to_available_series_points() {
        let (candles, histograms) = points();
        let (renders, bars) =
            build_series_render_data(&candles, &histograms, context(VisibleRange::new(1, 20)));
        assert_eq!(renders.len(), 1);
        assert_eq!(renders[0].index, 1);
        assert_eq!(bars.len(), 1);
    }

    #[test]
    fn logarithmic_and_percentage_scales_transform_prices() {
        let (candles, histograms) = points();
        let mut logarithmic = context(VisibleRange::new(0, 0));
        logarithmic.price_scale_type = PriceScaleType::Logarithmic;
        logarithmic.center_scale_value = 102.0_f64.ln();
        let (log_renders, _) = build_series_render_data(&candles, &histograms, logarithmic);
        assert!(log_renders[0].open_y.is_finite());

        let mut percentage = context(VisibleRange::new(0, 0));
        percentage.price_scale_type = PriceScaleType::Percentage;
        percentage.percentage_base = Some(100.0);
        percentage.center_scale_value = 2.0;
        let (percentage_renders, _) = build_series_render_data(&candles, &histograms, percentage);
        assert!(percentage_renders[0].open_y.is_finite());
        assert_ne!(log_renders[0].open_y, percentage_renders[0].open_y);
    }

    #[test]
    fn inverted_scale_reverses_vertical_direction() {
        let (candles, histograms) = points();
        let normal =
            build_series_render_data(&candles, &histograms, context(VisibleRange::new(0, 0))).0;
        let mut inverted_context = context(VisibleRange::new(0, 0));
        inverted_context.inverted = true;
        let inverted = build_series_render_data(&candles, &histograms, inverted_context).0;
        assert!(normal[0].open_y > normal[0].close_y);
        assert!(inverted[0].open_y < inverted[0].close_y);
    }

    #[test]
    fn rejects_invalid_context_and_mismatched_series() {
        let (candles, histograms) = points();
        assert!(
            build_series_render_data(&candles, &histograms[..1], context(VisibleRange::new(0, 1)))
                .0
                .is_empty()
        );
        let mut invalid = context(VisibleRange::new(0, 1));
        invalid.price_range = f64::NAN;
        assert!(
            build_series_render_data(&candles, &histograms, invalid)
                .0
                .is_empty()
        );
    }

    #[test]
    fn logarithmic_series_rendering_supports_negative_prices() {
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();
        let candles = [CandlestickPoint::new(time, -2.0, -1.0, -3.0, -2.5).unwrap()];
        let histograms = [HistogramPoint::new(time, 10.0).unwrap()];
        let mut scale_context = context(VisibleRange::new(0, 0));
        scale_context.price_scale_type = PriceScaleType::Logarithmic;
        let (renders, _) = build_series_render_data(&candles, &histograms, scale_context);
        assert!(renders[0].open_y.is_finite());
    }
}
