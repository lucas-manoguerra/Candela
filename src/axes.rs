//! Tick generation and label formatting for price, time, and volume axes.

use crate::price_scale::PriceScaleType;
use crate::scene::ChartViewportSnapshot;
use crate::series::CandlestickPoint;
use crate::tick_marks::{TickMarkSelectionRequest, TickMarks};
use crate::time_scale::TimeScale;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriceAxisConfig {
    pub top: f64,
    pub bottom: f64,
    pub center_price: f64,
    pub offset: f64,
    pub price_range: f64,
    pub zoom: f64,
    pub minimum_tick: f64,
    pub scale_type: PriceScaleType,
    pub inverted: bool,
    pub percentage_base: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriceAxisTick {
    pub value: f64,
    pub scale_value: f64,
    pub coordinate: f64,
    pub label_step: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeAxisTick {
    pub timestamp_ms: i64,
    pub coordinate: f64,
    pub label: String,
    pub weight: crate::time::TickMarkWeight,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeAxisConfig {
    pub left: f64,
    pub right: f64,
    pub logical_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumeAxisConfig {
    pub top: f64,
    pub bottom: f64,
    pub max_volume: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VolumeAxisTick {
    pub value: f64,
    pub coordinate: f64,
    pub label: String,
}

pub fn volume_axis_ticks(config: VolumeAxisConfig) -> Vec<VolumeAxisTick> {
    let height = config.bottom - config.top;
    if !height.is_finite()
        || height <= 0.0
        || !config.max_volume.is_finite()
        || config.max_volume <= 0.0
    {
        return Vec::new();
    }

    let target = ((height / 22.0).floor() as usize).clamp(2, 4);
    let step = nice_tick_step(config.max_volume, target);
    if !step.is_finite() || step <= 0.0 {
        return Vec::new();
    }

    let mut ticks = Vec::with_capacity(target + 1);
    let mut value = 0.0;
    for _ in 0..(target + 2) {
        if value > config.max_volume + step * 1e-9 {
            break;
        }
        let fraction = value / config.max_volume;
        let coordinate = config.bottom - fraction * height;
        let label = if value >= 1_000_000.0 {
            format!("{:.1}M", value / 1_000_000.0)
        } else if value >= 1_000.0 {
            format!("{:.1}K", value / 1_000.0)
        } else {
            format!("{value:.0}")
        };
        ticks.push(VolumeAxisTick {
            value,
            coordinate,
            label,
        });
        value += step;
    }
    ticks
}

pub fn price_axis_ticks(config: PriceAxisConfig) -> Vec<PriceAxisTick> {
    let height = config.bottom - config.top;
    if !height.is_finite()
        || height <= 0.0
        || !config.price_range.is_finite()
        || config.price_range <= 0.0
        || !config.center_price.is_finite()
        || !config.offset.is_finite()
        || !config.zoom.is_finite()
        || config.zoom <= 0.0
    {
        return Vec::new();
    }

    let half_range = config.price_range / (2.0 * config.zoom);
    let visible_center = config.center_price + config.offset * config.price_range;
    let min_visible = visible_center - half_range;
    let max_visible = visible_center + half_range;
    let target_ticks = ((height / 56.0).floor() as usize).clamp(4, 8);
    let pixels_per_unit = height / config.price_range * config.zoom;
    let direction = if config.inverted { -1.0 } else { 1.0 };
    let coordinate = |value: f64| {
        config.top + height / 2.0 - (value - visible_center) * pixels_per_unit * direction
    };
    let mut ticks = Vec::with_capacity(target_ticks + 2);

    match config.scale_type {
        PriceScaleType::Linear | PriceScaleType::Percentage => {
            let step = if config.scale_type == PriceScaleType::Linear {
                price_tick_span(
                    max_visible,
                    min_visible,
                    (max_visible - min_visible) * 22.0 / height,
                    price_base_from_minimum_tick(config.minimum_tick),
                )
            } else {
                price_tick_span(
                    max_visible,
                    min_visible,
                    (max_visible - min_visible) * 22.0 / height,
                    100.0,
                )
            };
            if !step.is_finite() || step <= 0.0 {
                return Vec::new();
            }
            let mut value = (min_visible / step).ceil() * step;
            for _ in 0..(target_ticks + 4) {
                if !value.is_finite() || value > max_visible + step * 1e-9 {
                    break;
                }
                ticks.push(PriceAxisTick {
                    value,
                    scale_value: value,
                    coordinate: coordinate(value),
                    label_step: step,
                });
                value += step;
            }
        }
        PriceScaleType::Logarithmic => {
            let Some(min_price) = config
                .scale_type
                .from_scale_value(min_visible, config.percentage_base)
            else {
                return Vec::new();
            };
            let Some(max_price) = config
                .scale_type
                .from_scale_value(max_visible, config.percentage_base)
            else {
                return Vec::new();
            };
            if max_price < min_price {
                return Vec::new();
            }

            let min_magnitude = [min_price.abs(), max_price.abs()]
                .into_iter()
                .filter(|value| *value > 0.0)
                .fold(f64::INFINITY, f64::min);
            let max_magnitude = min_price.abs().max(max_price.abs());
            if !min_magnitude.is_finite() || !max_magnitude.is_finite() || max_magnitude <= 0.0 {
                if min_price <= 0.0 && max_price >= 0.0 {
                    ticks.push(PriceAxisTick {
                        value: 0.0,
                        scale_value: 0.0,
                        coordinate: coordinate(0.0),
                        label_step: config.minimum_tick,
                    });
                }
                return ticks;
            }

            let first = min_magnitude.log10().floor() as i32 - 1;
            let last = max_magnitude.log10().ceil() as i32 + 1;
            let count = (last - first + 1).max(1) as usize;
            let stride = count.div_ceil(target_ticks.max(1)).max(1);
            let signs: &[f64] = if min_price < 0.0 && max_price > 0.0 {
                &[-1.0, 1.0]
            } else if max_price <= 0.0 {
                &[-1.0]
            } else {
                &[1.0]
            };
            if min_price <= 0.0 && max_price >= 0.0 {
                ticks.push(PriceAxisTick {
                    value: 0.0,
                    scale_value: 0.0,
                    coordinate: coordinate(0.0),
                    label_step: config.minimum_tick,
                });
            }
            for sign in signs {
                for exponent in (first..=last).step_by(stride) {
                    let decade = 10.0_f64.powi(exponent);
                    if !decade.is_finite() || decade <= 0.0 {
                        continue;
                    }
                    for multiplier in [1.0, 2.0, 5.0] {
                        let price = sign * decade * multiplier;
                        if price < min_price || price > max_price {
                            continue;
                        }
                        let Some(scale_value) = config
                            .scale_type
                            .to_scale_value(price, config.percentage_base)
                        else {
                            continue;
                        };
                        if scale_value < min_visible - 1e-10 || scale_value > max_visible + 1e-10 {
                            continue;
                        }
                        ticks.push(PriceAxisTick {
                            value: price,
                            scale_value,
                            coordinate: coordinate(scale_value),
                            label_step: config.minimum_tick,
                        });
                    }
                }
            }
            ticks.sort_by(|a, b| a.scale_value.total_cmp(&b.scale_value));
            ticks.dedup_by(|a, b| (a.scale_value - b.scale_value).abs() <= 1e-12);
        }
    }
    ticks
}

pub fn time_axis_ticks(
    config: TimeAxisConfig,
    viewport: &ChartViewportSnapshot,
    points: &[CandlestickPoint],
) -> Vec<TimeAxisTick> {
    let width = config.right - config.left;
    if !width.is_finite() || width <= 0.0 || config.logical_count == 0 || points.is_empty() {
        return Vec::new();
    }

    let visible = viewport.visible_range(config.logical_count.checked_sub(1), width);
    if visible.is_empty() || visible.first >= points.len() {
        return Vec::new();
    }
    let last_visible = visible.last.min(points.len() - 1);
    if visible.first > last_visible {
        return Vec::new();
    }

    let timestamps: Vec<i64> = points.iter().map(|point| point.timestamp_ms()).collect();
    let weights = crate::time::fill_tick_mark_weights_milliseconds(&timestamps, 0);
    let mut marks = TickMarks::new();
    marks.set_time_scale_points(&timestamps, &weights, 0);

    let spacing = viewport.candle_spacing();
    let max_label_width = 96.0;
    let data_indices: HashSet<usize> = (0..points.len()).collect();
    let selected = marks.build_visible(
        TickMarkSelectionRequest {
            spacing,
            max_label_width,
            first_visible_index: visible.first,
            last_visible_index: last_visible,
            ignore_whitespace_indices: false,
            indices_with_data_revision: 0,
        },
        &data_indices,
    );

    let mut ticks = Vec::with_capacity(selected.len());
    let mut previous_timestamp = None;
    for mark in selected {
        let x = viewport.logical_to_screen(
            mark.index as f64,
            config.logical_count.checked_sub(1),
            width,
        ) + config.left;
        if !x.is_finite() || x < config.left + 4.0 || x > config.right - 4.0 {
            continue;
        }
        let interval = tick_interval_milliseconds(mark.weight);
        let label =
            TimeScale::format_time_axis_label(mark.timestamp_ms, interval, previous_timestamp);
        ticks.push(TimeAxisTick {
            timestamp_ms: mark.timestamp_ms,
            coordinate: x,
            label,
            weight: mark.weight,
        });
        previous_timestamp = Some(mark.timestamp_ms);
    }
    ticks
}

fn tick_interval_milliseconds(weight: crate::time::TickMarkWeight) -> i64 {
    use crate::time::TickMarkWeight as Weight;

    match weight {
        Weight::LessThanSecond => 1,
        Weight::Second => 1_000,
        Weight::Minute1 => 60_000,
        Weight::Minute5 => 5 * 60_000,
        Weight::Minute30 => 30 * 60_000,
        Weight::Hour1 => 60 * 60_000,
        Weight::Hour3 => 3 * 60 * 60_000,
        Weight::Hour6 => 6 * 60 * 60_000,
        Weight::Hour12 => 12 * 60 * 60_000,
        Weight::Day => 86_400_000,
        Weight::Month => 28 * 86_400_000,
        Weight::Year => 365 * 86_400_000,
    }
}

pub fn format_price_tick(value: f64, step: f64, minimum_tick: f64) -> String {
    if !value.is_finite() {
        return String::new();
    }
    let decimals = decimal_places(step)
        .max(decimal_places(minimum_tick))
        .clamp(2, 12);
    format!("{:.*}", decimals, value)
}

pub fn format_price_axis_label(
    value: f64,
    step: f64,
    minimum_tick: f64,
    scale_type: PriceScaleType,
) -> String {
    match scale_type {
        PriceScaleType::Percentage => format!("{value:+.2}%"),
        PriceScaleType::Linear | PriceScaleType::Logarithmic => {
            format_price_tick(value, step, minimum_tick)
        }
    }
}

pub fn nice_tick_step(range: f64, target: usize) -> f64 {
    if !range.is_finite() || range <= 0.0 || target == 0 {
        return 1.0;
    }
    let raw = range / target as f64;
    if !raw.is_finite() || raw <= 0.0 {
        return range;
    }
    let magnitude = 10.0_f64.powi(raw.log10().floor() as i32);
    if !magnitude.is_finite() || magnitude <= 0.0 {
        return raw;
    }
    let residual = raw / magnitude;
    if residual < 1.5 {
        magnitude
    } else if residual < 3.0 {
        2.0 * magnitude
    } else if residual < 7.0 {
        5.0 * magnitude
    } else {
        10.0 * magnitude
    }
}

fn price_base_from_minimum_tick(minimum_tick: f64) -> f64 {
    if minimum_tick.is_finite() && minimum_tick > 0.0 {
        (1.0 / minimum_tick).round().max(1.0)
    } else {
        100.0
    }
}

fn price_fractional_dividers(base: f64) -> Vec<f64> {
    if base > 1e18 || (base.log10() - base.log10().round()).abs() < 1e-14 {
        return vec![2.0, 2.5, 2.0];
    }

    let mut remainder = base.round();
    let mut dividers = Vec::new();
    while remainder > 1.0 {
        if (remainder % 2.0).abs() < f64::EPSILON {
            dividers.push(2.0);
            remainder /= 2.0;
        } else if (remainder % 5.0).abs() < f64::EPSILON {
            dividers.extend([2.0, 2.5]);
            remainder /= 5.0;
        } else {
            return Vec::new();
        }
        if dividers.len() > 100 {
            return Vec::new();
        }
    }
    dividers
}

fn price_tick_span(high: f64, low: f64, max_tick_span: f64, base: f64) -> f64 {
    const EPSILON: f64 = 1e-14;
    if !high.is_finite() || !low.is_finite() || high <= low {
        return 1.0;
    }

    let base = if base.is_finite() && base > 0.0 {
        base.round().max(1.0)
    } else {
        100.0
    };
    let min_movement = 1.0 / base;
    let result = 10.0_f64.powf((high - low).log10().ceil().max(0.0));
    if !result.is_finite() || result <= 0.0 {
        return min_movement.max(1.0);
    }

    let divider_sequences = [[2.0, 2.5, 2.0], [2.0, 2.0, 2.5], [2.5, 2.0, 2.0]];
    let mut candidates = Vec::with_capacity(divider_sequences.len());
    for dividers in divider_sequences {
        let mut span = result;
        let mut index = 0;
        let mut divider = dividers[0];
        loop {
            let above_minimum = span >= min_movement - EPSILON && span > min_movement + EPSILON;
            let above_density = span >= max_tick_span * divider - EPSILON;
            let above_one = span >= 1.0 - EPSILON;
            if !(above_minimum && above_density && above_one) {
                break;
            }
            span /= divider;
            index += 1;
            divider = dividers[index % dividers.len()];
        }
        if span <= min_movement + EPSILON {
            span = min_movement;
        }
        span = span.max(1.0);

        if (span - 1.0).abs() < EPSILON {
            let fractional_dividers = price_fractional_dividers(base);
            if !fractional_dividers.is_empty() {
                let mut fractional_index = 0;
                let mut fractional_divider = fractional_dividers[0];
                while span >= max_tick_span * fractional_divider - EPSILON
                    && span > min_movement + EPSILON
                {
                    span /= fractional_divider;
                    fractional_index += 1;
                    fractional_divider =
                        fractional_dividers[fractional_index % fractional_dividers.len()];
                }
            }
        }
        candidates.push(span);
    }

    candidates.into_iter().fold(f64::INFINITY, f64::min)
}

fn decimal_places(increment: f64) -> usize {
    if !increment.is_finite() || increment <= 0.0 {
        return 2;
    }
    for decimals in 0_i32..=12 {
        let scale = 10.0_f64.powi(decimals);
        let scaled = increment * scale;
        if scaled.is_finite()
            && (scaled - scaled.round()).abs() <= f64::EPSILON * scaled.abs().max(1.0) * 8.0
        {
            return decimals as usize;
        }
    }
    12
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_ticks_are_ordered_and_aligned_to_minimum_increment() {
        let ticks = price_axis_ticks(PriceAxisConfig {
            top: 0.0,
            bottom: 600.0,
            center_price: 100.0,
            offset: 0.0,
            price_range: 20.0,
            zoom: 1.0,
            minimum_tick: 0.25,
            scale_type: PriceScaleType::Linear,
            inverted: false,
            percentage_base: None,
        });
        assert!(!ticks.is_empty());
        assert!(ticks.windows(2).all(|pair| pair[0].value < pair[1].value));
        assert!(
            ticks
                .iter()
                .all(|tick| ((tick.value / 0.25).round() - tick.value / 0.25).abs() < 1e-8)
        );
    }

    #[test]
    fn logarithmic_ticks_cover_negative_zero_and_positive_prices() {
        let ticks = price_axis_ticks(PriceAxisConfig {
            top: 0.0,
            bottom: 600.0,
            center_price: 0.0,
            offset: 0.0,
            price_range: 12.0,
            zoom: 0.9,
            minimum_tick: 0.01,
            scale_type: PriceScaleType::Logarithmic,
            inverted: false,
            percentage_base: None,
        });
        assert!(!ticks.is_empty());
        assert!(
            ticks
                .windows(2)
                .all(|pair| pair[0].scale_value < pair[1].scale_value)
        );
        assert!(ticks.iter().any(|tick| tick.value < 0.0));
        assert!(ticks.iter().any(|tick| tick.value == 0.0));
        assert!(ticks.iter().any(|tick| tick.value > 0.0));
        assert!(ticks.iter().all(|tick| tick.coordinate.is_finite()));
    }
    #[test]
    fn price_tick_span_respects_base_minimum_movement() {
        let decimal_base = price_tick_span(1.0, 0.0, 0.0001, 100.0);
        let finer_base = price_tick_span(1.0, 0.0, 0.0001, 1_000.0);
        assert!(decimal_base >= 0.01 - 1e-12);
        assert!(finer_base >= 0.001 - 1e-12);
        assert!(finer_base <= decimal_base);
    }

    #[test]
    fn price_tick_span_uses_base_compatible_fractional_steps() {
        let span = price_tick_span(1.0, 0.0, 0.03, 20.0);
        assert!(span.is_finite() && span > 0.0);
        assert!((span / 0.05 - (span / 0.05).round()).abs() < 1e-8);
    }

    #[test]
    fn invalid_price_axis_geometry_returns_no_ticks() {
        let ticks = price_axis_ticks(PriceAxisConfig {
            top: 10.0,
            bottom: 10.0,
            center_price: 1.0,
            offset: 0.0,
            price_range: 1.0,
            zoom: 1.0,
            minimum_tick: 0.01,
            scale_type: PriceScaleType::Linear,
            inverted: false,
            percentage_base: None,
        });
        assert!(ticks.is_empty());
    }

    #[test]
    fn volume_ticks_are_ordered_and_scale_to_panel_geometry() {
        let ticks = volume_axis_ticks(VolumeAxisConfig {
            top: 10.0,
            bottom: 90.0,
            max_volume: 5_000.0,
        });
        assert!(!ticks.is_empty());
        assert_eq!(ticks[0].value, 0.0);
        assert_eq!(ticks[0].coordinate, 90.0);
        assert!(ticks.windows(2).all(|pair| pair[0].value < pair[1].value));
        assert!(ticks.iter().all(|tick| tick.coordinate.is_finite()));
        assert_eq!(ticks[0].label, "0");
        assert!(ticks.last().unwrap().coordinate >= 10.0);
    }

    #[test]
    fn volume_ticks_reject_invalid_geometry_and_maximum() {
        for config in [
            VolumeAxisConfig {
                top: 10.0,
                bottom: 10.0,
                max_volume: 100.0,
            },
            VolumeAxisConfig {
                top: 10.0,
                bottom: 0.0,
                max_volume: 100.0,
            },
            VolumeAxisConfig {
                top: 0.0,
                bottom: 10.0,
                max_volume: 0.0,
            },
            VolumeAxisConfig {
                top: 0.0,
                bottom: 10.0,
                max_volume: f64::NAN,
            },
        ] {
            assert!(volume_axis_ticks(config).is_empty());
        }
    }

    #[test]
    fn volume_tick_labels_use_compact_suffixes() {
        assert_eq!(
            volume_axis_ticks(VolumeAxisConfig {
                top: 0.0,
                bottom: 44.0,
                max_volume: 2_000_000.0,
            })
            .last()
            .unwrap()
            .label,
            "2.0M"
        );
        assert!(
            volume_axis_ticks(VolumeAxisConfig {
                top: 0.0,
                bottom: 44.0,
                max_volume: 5_000.0,
            })
            .iter()
            .any(|tick| tick.label.ends_with('K'))
        );
    }

    fn daily_points(start_ms: i64, count: usize) -> Vec<CandlestickPoint> {
        const DAY_MS: i64 = 86_400_000;
        (0..count)
            .map(|index| {
                let open = start_ms + index as i64 * DAY_MS;
                let time = crate::time_point::TimePoint::new(open, open + DAY_MS, DAY_MS)
                    .expect("valid daily time point");
                CandlestickPoint::new(time, 100.0, 105.0, 95.0, 102.0).expect("valid OHLC point")
            })
            .collect()
    }

    #[test]
    fn time_axis_ticks_prioritize_calendar_boundaries_and_avoid_label_collisions() {
        let points = daily_points(1_704_067_200_000, 120);
        let viewport = ChartViewportSnapshot::new(
            crate::horizontal_viewport::HorizontalViewport::new(),
            crate::vertical_viewport::VerticalViewport::new(),
        );
        let ticks = time_axis_ticks(
            TimeAxisConfig {
                left: 0.0,
                right: 1_000.0,
                logical_count: points.len(),
            },
            &viewport,
            &points,
        );

        assert!(!ticks.is_empty());
        assert!(
            ticks
                .iter()
                .any(|tick| tick.weight == crate::time::TickMarkWeight::Month)
        );
        assert!(ticks.iter().any(|tick| tick.label == "04/2024"));
        assert!(
            ticks
                .windows(2)
                .all(|pair| pair[1].coordinate - pair[0].coordinate >= 96.0)
        );
    }

    #[test]
    fn time_axis_ticks_use_intraday_granularity_for_intraday_data() {
        const MINUTE_MS: i64 = 60_000;
        let points: Vec<_> = (0..240)
            .map(|index| {
                let open = 1_704_067_200_000 + index * MINUTE_MS;
                let time = crate::time_point::TimePoint::new(open, open + MINUTE_MS, MINUTE_MS)
                    .expect("valid minute time point");
                CandlestickPoint::new(time, 100.0, 101.0, 99.0, 100.5).expect("valid OHLC point")
            })
            .collect();
        let viewport = ChartViewportSnapshot::new(
            crate::horizontal_viewport::HorizontalViewport::new(),
            crate::vertical_viewport::VerticalViewport::new(),
        );
        let ticks = time_axis_ticks(
            TimeAxisConfig {
                left: 0.0,
                right: 1_000.0,
                logical_count: points.len(),
            },
            &viewport,
            &points,
        );

        assert!(!ticks.is_empty());
        assert!(ticks.iter().all(|tick| {
            matches!(
                tick.weight,
                crate::time::TickMarkWeight::Minute1
                    | crate::time::TickMarkWeight::Minute5
                    | crate::time::TickMarkWeight::Minute30
                    | crate::time::TickMarkWeight::Hour1
                    | crate::time::TickMarkWeight::Hour3
                    | crate::time::TickMarkWeight::Hour6
                    | crate::time::TickMarkWeight::Hour12
            )
        }));
        assert!(
            ticks
                .windows(2)
                .all(|pair| pair[1].coordinate > pair[0].coordinate)
        );
    }

    #[test]
    fn percentage_labels_keep_sign_and_precision() {
        assert_eq!(
            format_price_axis_label(1.5, 1.0, 0.01, PriceScaleType::Percentage),
            "+1.50%"
        );
    }
}
