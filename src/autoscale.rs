//! Visible-data range calculation for candlestick and histogram price series.

use crate::chart_model::ChartModel;
use crate::logical_range::LogicalRange;
use crate::pane::PaneId;
use crate::price_scale::{PriceScaleId, PriceScaleRange, PriceScaleRangeError};
use crate::price_scale_collection::PriceScaleCollection;
use crate::series::SeriesId;
use crate::series_collection::{ChartSeriesRef, SeriesCollection};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
/// Policy that selects which candlestick values contribute to a visible price range.
#[allow(missing_docs)]
pub enum CandlestickAutoscaleMode {
    #[default]
    HighLow,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Outcome of a visible-data price range calculation.
#[allow(missing_docs)]
pub enum AutoscaleResult {
    Range(PriceScaleRange),
    Empty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Errors returned when visible series data cannot produce a valid price range.
#[allow(missing_docs)]
pub enum AutoscaleError {
    NonFiniteHistogramBaseline,
    RangeOverflow,
    InvalidRange(PriceScaleRangeError),
    UnknownPriceScaleId(PriceScaleId),
    UnknownAssignedSeries(SeriesId),
    UnknownPaneId(PaneId),
}

impl From<PriceScaleRangeError> for AutoscaleError {
    fn from(error: PriceScaleRangeError) -> Self {
        Self::InvalidRange(error)
    }
}

/// Recalculates automatic ranges and applies marker-driven pixel margins using chart geometry.
///
/// Unlike the geometry-independent range updater, this entry point can convert the
/// upstream marker margins from pixels into proportional viewport margins per pane.
/// The layout must describe the same pane arrangement as the model.
pub fn update_model_auto_ranges_with_layout(
    model: &mut ChartModel,
    visible_range: LogicalRange,
    layout: &crate::layout::ChartLayout,
) -> Result<usize, AutoscaleError> {
    if !layout.is_valid() {
        let pane_ids = model
            .panes()
            .panes()
            .iter()
            .map(|pane| pane.id())
            .collect::<Vec<_>>();
        let overlay_ids = model
            .price_scales()
            .scales()
            .map(|scale| scale.id())
            .collect::<Vec<_>>();
        for pane_id in pane_ids {
            for side in [
                crate::price_scale::PriceScaleSide::Left,
                crate::price_scale::PriceScaleSide::Right,
            ] {
                if let Some(viewport) = model.pane_vertical_viewport_mut(pane_id, side) {
                    viewport.set_marker_margins_px(0.0, 0.0, 1.0);
                }
            }
            for scale_id in &overlay_ids {
                if let Some(viewport) = model.pane_overlay_vertical_viewport_mut(pane_id, *scale_id)
                {
                    viewport.set_marker_margins_px(0.0, 0.0, 1.0);
                }
            }
        }
        return update_model_auto_ranges(model, visible_range);
    }
    // Apply marker margins only when visible data exists. Empty passes must not
    // shift an inverted viewport's reference center.
    let mut updated = 0;
    let bar_spacing = model.candle_spacing();
    let mode = model.candlestick_autoscale_mode();
    let pane_ids = model
        .panes()
        .panes()
        .iter()
        .map(|pane| pane.id())
        .collect::<Vec<_>>();
    let overlay_ids = model
        .price_scales()
        .scales()
        .map(|scale| scale.id())
        .collect::<Vec<_>>();

    for pane_id in pane_ids {
        let Some(pane_height) = layout.pane_rect(pane_id).map(|rect| rect.height()) else {
            continue;
        };
        for side in [
            crate::price_scale::PriceScaleSide::Left,
            crate::price_scale::PriceScaleSide::Right,
        ] {
            if let AutoscaleResult::Range(range) =
                calculate_visible_price_range_for_pane_default_scale(
                    model,
                    pane_id,
                    side,
                    visible_range,
                    mode,
                    None,
                )?
            {
                let (above, below) =
                    marker_margins_for_scale(model, pane_id, None, Some(side), bar_spacing);
                if let Some(viewport) = model.pane_vertical_viewport_mut(pane_id, side) {
                    let before = (viewport.reference(), viewport.zoom(), viewport.offset());
                    viewport.set_marker_margins_px(above, below, pane_height);
                    viewport.update_auto_range(range.min(), range.max());
                    let after = (viewport.reference(), viewport.zoom(), viewport.offset());
                    if before != after {
                        updated += 1;
                    }
                }
            }
        }
        for scale_id in &overlay_ids {
            if let AutoscaleResult::Range(range) =
                calculate_visible_price_range_for_pane_overlay_scale(
                    model,
                    pane_id,
                    *scale_id,
                    visible_range,
                    mode,
                    None,
                )?
            {
                let (above, below) =
                    marker_margins_for_scale(model, pane_id, Some(*scale_id), None, bar_spacing);
                if let Some(viewport) = model.pane_overlay_vertical_viewport_mut(pane_id, *scale_id)
                {
                    let before = (viewport.reference(), viewport.zoom(), viewport.offset());
                    viewport.set_marker_margins_px(above, below, pane_height);
                    viewport.update_auto_range(range.min(), range.max());
                    let after = (viewport.reference(), viewport.zoom(), viewport.offset());
                    if before != after {
                        updated += 1;
                    }
                }
            }
        }
    }

    Ok(updated)
}

fn marker_margins_for_scale(
    model: &ChartModel,
    pane_id: PaneId,
    overlay_id: Option<PriceScaleId>,
    default_side: Option<crate::price_scale::PriceScaleSide>,
    bar_spacing: f64,
) -> (f64, f64) {
    let mut above: f64 = 0.0;
    let mut below: f64 = 0.0;
    for series in model.series().iter() {
        let series_id = series.id();
        if model.pane_for_series(series_id) != pane_id {
            continue;
        }
        let assigned = model.price_scales().scale_for_series(series_id);
        let matches_scale = match (overlay_id, default_side) {
            (Some(scale_id), None) => assigned == Some(scale_id),
            (None, Some(side)) => {
                assigned.is_none() && model.default_scale_side_for_series(series_id) == side
            }
            _ => false,
        };
        if !matches_scale {
            continue;
        }
        let timestamps = match model.series_by_id(series_id) {
            Some(crate::ChartSeriesRef::Candlestick(series)) => series
                .points()
                .iter()
                .map(|point| point.timestamp_ms())
                .collect::<Vec<_>>(),
            Some(crate::ChartSeriesRef::Histogram(series)) => series
                .points()
                .iter()
                .map(|point| point.timestamp_ms())
                .collect::<Vec<_>>(),
            None => continue,
        };
        if let Some((series_above, series_below)) = model
            .series_markers(series_id)
            .and_then(|markers| markers.auto_scale_margins_for_timestamps(bar_spacing, &timestamps))
        {
            above = above.max(series_above);
            below = below.max(series_below);
        }
    }
    (above, below)
}
/// Recalculates every automatically scaled pane/price-scale viewport for a visible range.
///
/// Each pane's default left/right scales and each explicit overlay scale are fitted
/// independently. Viewports in manual mode are left untouched. Empty data ranges also
/// leave their previous viewport reference unchanged. The return value is the number
/// of viewports whose automatic reference changed.
pub fn update_model_auto_ranges(
    model: &mut ChartModel,
    visible_range: LogicalRange,
) -> Result<usize, AutoscaleError> {
    let mode = model.candlestick_autoscale_mode();
    let panes = model
        .panes()
        .panes()
        .iter()
        .map(|pane| pane.id())
        .collect::<Vec<_>>();
    let overlay_scales = model
        .price_scales()
        .scales()
        .map(|scale| scale.id())
        .collect::<Vec<_>>();
    let mut updated = 0;

    for pane_id in panes {
        for side in [
            crate::price_scale::PriceScaleSide::Left,
            crate::price_scale::PriceScaleSide::Right,
        ] {
            let range = calculate_visible_price_range_for_pane_default_scale(
                model,
                pane_id,
                side,
                visible_range,
                mode,
                None,
            )?;
            if let AutoscaleResult::Range(range) = range
                && model
                    .pane_vertical_viewport_mut(pane_id, side)
                    .is_some_and(|viewport| viewport.update_auto_range(range.min(), range.max()))
            {
                updated += 1;
            }
        }

        for scale_id in &overlay_scales {
            let range = calculate_visible_price_range_for_pane_overlay_scale(
                model,
                pane_id,
                *scale_id,
                visible_range,
                mode,
                None,
            )?;
            if let AutoscaleResult::Range(range) = range
                && model
                    .pane_overlay_vertical_viewport_mut(pane_id, *scale_id)
                    .is_some_and(|viewport| viewport.update_auto_range(range.min(), range.max()))
            {
                updated += 1;
            }
        }
    }

    Ok(updated)
}

/// Calculates the price range of all supported series intersecting a logical visible range.
pub fn calculate_visible_price_range(
    collection: &SeriesCollection,
    visible_range: LogicalRange,
    candlestick_mode: CandlestickAutoscaleMode,
    histogram_baseline: Option<f64>,
) -> Result<AutoscaleResult, AutoscaleError> {
    calculate_range_for_series(
        collection,
        collection.iter(),
        visible_range,
        candlestick_mode,
        histogram_baseline,
    )
}

/// Calculates a visible price range from candlestick observations only.
pub fn calculate_visible_candlestick_price_range(
    model: &ChartModel,
    visible_range: LogicalRange,
    candlestick_mode: CandlestickAutoscaleMode,
) -> Result<AutoscaleResult, AutoscaleError> {
    calculate_range_for_series(
        model.series(),
        model
            .series()
            .iter()
            .filter(|series| matches!(series, ChartSeriesRef::Candlestick(_))),
        visible_range,
        candlestick_mode,
        None,
    )
}

/// Calculates the visible range for series assigned to a specific explicit price scale.
pub fn calculate_visible_price_range_for_chart_model(
    model: &ChartModel,
    scale_id: PriceScaleId,
    visible_range: LogicalRange,
    candlestick_mode: CandlestickAutoscaleMode,
    histogram_baseline: Option<f64>,
) -> Result<AutoscaleResult, AutoscaleError> {
    calculate_visible_price_range_for_collections(
        model.series(),
        model.price_scales(),
        scale_id,
        visible_range,
        candlestick_mode,
        histogram_baseline,
    )
}

/// Calculates the visible range for the default left or right scale within one pane.
pub fn calculate_visible_price_range_for_pane_default_scale(
    model: &ChartModel,
    pane_id: PaneId,
    side: crate::price_scale::PriceScaleSide,
    visible_range: LogicalRange,
    candlestick_mode: CandlestickAutoscaleMode,
    histogram_baseline: Option<f64>,
) -> Result<AutoscaleResult, AutoscaleError> {
    if !model.panes().contains(pane_id) {
        return Err(AutoscaleError::UnknownPaneId(pane_id));
    }
    if side == crate::price_scale::PriceScaleSide::Overlay {
        return Ok(AutoscaleResult::Empty);
    }
    let assigned_series = model.series().iter().filter(|series| {
        model.pane_for_series(series.id()) == pane_id
            && model.price_scales().scale_for_series(series.id()).is_none()
            && model.default_scale_side_for_series(series.id()) == side
    });
    calculate_range_for_series(
        model.series(),
        assigned_series,
        visible_range,
        candlestick_mode,
        histogram_baseline,
    )
}

/// Calculates the visible range for an explicit overlay scale within one pane.
pub fn calculate_visible_price_range_for_pane_overlay_scale(
    model: &ChartModel,
    pane_id: PaneId,
    scale_id: PriceScaleId,
    visible_range: LogicalRange,
    candlestick_mode: CandlestickAutoscaleMode,
    histogram_baseline: Option<f64>,
) -> Result<AutoscaleResult, AutoscaleError> {
    if !model.panes().contains(pane_id) {
        return Err(AutoscaleError::UnknownPaneId(pane_id));
    }
    if model.price_scales().scale(scale_id).is_none() {
        return Err(AutoscaleError::UnknownPriceScaleId(scale_id));
    }
    let assigned_series = model.series().iter().filter(|series| {
        model.pane_for_series(series.id()) == pane_id
            && model.price_scales().scale_for_series(series.id()) == Some(scale_id)
    });
    calculate_range_for_series(
        model.series(),
        assigned_series,
        visible_range,
        candlestick_mode,
        histogram_baseline,
    )
}

/// Calculates the visible range for one overlay price scale.
pub fn calculate_visible_price_range_for_overlay_scale(
    model: &ChartModel,
    scale_id: crate::price_scale::PriceScaleId,
    visible_range: LogicalRange,
    candlestick_mode: CandlestickAutoscaleMode,
    histogram_baseline: Option<f64>,
) -> Result<AutoscaleResult, AutoscaleError> {
    if model.price_scales().scale(scale_id).is_none() {
        return Ok(AutoscaleResult::Empty);
    }

    let assigned_series = model
        .series()
        .iter()
        .filter(|series| model.price_scales().scale_for_series(series.id()) == Some(scale_id));

    calculate_range_for_series(
        model.series(),
        assigned_series,
        visible_range,
        candlestick_mode,
        histogram_baseline,
    )
}

/// Calculates the visible range for the selected default left or right price scale.
pub fn calculate_visible_price_range_for_default_scale(
    model: &ChartModel,
    side: crate::price_scale::PriceScaleSide,
    visible_range: LogicalRange,
    candlestick_mode: CandlestickAutoscaleMode,
    histogram_baseline: Option<f64>,
) -> Result<AutoscaleResult, AutoscaleError> {
    if side == crate::price_scale::PriceScaleSide::Overlay {
        return Ok(AutoscaleResult::Empty);
    }

    let assigned_series = model.series().iter().filter(|series| {
        model.price_scales().scale_for_series(series.id()).is_none()
            && model.default_scale_side_for_series(series.id()) == side
    });

    calculate_range_for_series(
        model.series(),
        assigned_series,
        visible_range,
        candlestick_mode,
        histogram_baseline,
    )
}

fn calculate_visible_price_range_for_collections(
    series_collection: &SeriesCollection,
    price_scales: &PriceScaleCollection,
    scale_id: PriceScaleId,
    visible_range: LogicalRange,
    candlestick_mode: CandlestickAutoscaleMode,
    histogram_baseline: Option<f64>,
) -> Result<AutoscaleResult, AutoscaleError> {
    if price_scales.scale(scale_id).is_none() {
        return Err(AutoscaleError::UnknownPriceScaleId(scale_id));
    }

    let assigned_series = price_scales
        .series_for_scale(scale_id)
        .map(|series_id| {
            series_collection
                .series(series_id)
                .ok_or(AutoscaleError::UnknownAssignedSeries(series_id))
        })
        .collect::<Result<Vec<_>, _>>()?;

    calculate_range_for_series(
        series_collection,
        assigned_series,
        visible_range,
        candlestick_mode,
        histogram_baseline,
    )
}

fn calculate_range_for_series<'a>(
    collection: &SeriesCollection,
    series: impl IntoIterator<Item = ChartSeriesRef<'a>>,
    visible_range: LogicalRange,
    candlestick_mode: CandlestickAutoscaleMode,
    histogram_baseline: Option<f64>,
) -> Result<AutoscaleResult, AutoscaleError> {
    if histogram_baseline.is_some_and(|baseline| !baseline.is_finite()) {
        return Err(AutoscaleError::NonFiniteHistogramBaseline);
    }

    let Some(indices) = visible_range.strict_indices(collection.time_scale().len()) else {
        return Ok(AutoscaleResult::Empty);
    };

    let timestamps = collection.time_scale().timestamps();
    let first_timestamp = timestamps[*indices.start()];
    let last_timestamp = timestamps[*indices.end()];
    let mut bounds: Option<(f64, f64)> = None;

    for series in series {
        match series {
            ChartSeriesRef::Candlestick(series) => {
                let points = series.points();
                let first_point =
                    points.partition_point(|point| point.timestamp_ms() < first_timestamp);
                let after_last_point =
                    points.partition_point(|point| point.timestamp_ms() <= last_timestamp);
                for point in &points[first_point..after_last_point] {
                    let (min, max) = match candlestick_mode {
                        CandlestickAutoscaleMode::HighLow => (point.low(), point.high()),
                        CandlestickAutoscaleMode::Close => (point.close(), point.close()),
                    };
                    include_value(&mut bounds, min, max);
                }
            }
            ChartSeriesRef::Histogram(series) => {
                let points = series.points();
                let first_point =
                    points.partition_point(|point| point.timestamp_ms() < first_timestamp);
                let after_last_point =
                    points.partition_point(|point| point.timestamp_ms() <= last_timestamp);
                for point in &points[first_point..after_last_point] {
                    include_value(&mut bounds, point.value(), point.value());
                    if let Some(baseline) = series.baseline().or(histogram_baseline) {
                        include_value(&mut bounds, baseline, baseline);
                    }
                }
            }
        }
    }

    let Some((min, max)) = bounds else {
        return Ok(AutoscaleResult::Empty);
    };

    if !(max - min).is_finite() {
        return Err(AutoscaleError::RangeOverflow);
    }

    Ok(AutoscaleResult::Range(PriceScaleRange::new(min, max)?))
}

fn include_value(bounds: &mut Option<(f64, f64)>, min: f64, max: f64) {
    *bounds = Some(match *bounds {
        Some((current_min, current_max)) => (current_min.min(min), current_max.max(max)),
        None => (min, max),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::histogram::{HistogramPoint, HistogramSeries};
    use crate::series::{CandlestickPoint, CandlestickSeries, SeriesId};
    use crate::time_point::TimePoint;

    fn time(timestamp_ms: i64) -> TimePoint {
        TimePoint::new(timestamp_ms, timestamp_ms + 1, 1).unwrap()
    }

    fn candle(timestamp_ms: i64, open: f64, high: f64, low: f64, close: f64) -> CandlestickPoint {
        CandlestickPoint::new(time(timestamp_ms), open, high, low, close).unwrap()
    }

    fn histogram(timestamp_ms: i64, value: f64) -> HistogramPoint {
        HistogramPoint::new(time(timestamp_ms), value).unwrap()
    }

    fn collection_with_candles(points: Vec<CandlestickPoint>) -> SeriesCollection {
        let mut series = CandlestickSeries::new(SeriesId::new(1));
        series.replace_all(points).unwrap();
        let mut collection = SeriesCollection::new();
        collection.add_series(series).unwrap();
        collection
    }

    #[test]
    fn marker_autoscale_margins_are_isolated_by_pane_and_assigned_scale() {
        use crate::RenderColor;
        use crate::pane::PaneId;
        use crate::price_scale::{PriceScale, PriceScaleId, PriceScaleSide};
        use crate::series_markers::{SeriesMarker, SeriesMarkerPosition, SeriesMarkerShape};

        let primary_right = SeriesId::new(9_481);
        let primary_left = SeriesId::new(9_482);
        let secondary = SeriesId::new(9_483);
        let overlay = SeriesId::new(9_484);
        let pane_id = PaneId::new(9_485);
        let scale_id = PriceScaleId::new(9_486);
        let mut model = ChartModel::new();
        for id in [primary_right, primary_left, secondary, overlay] {
            let mut series = CandlestickSeries::new(id);
            series
                .replace_all([candle(0, 100.0, 120.0, 90.0, 110.0)])
                .unwrap();
            model.add_series(series).unwrap();
        }
        model.add_pane(pane_id, 1.0).unwrap();
        model.assign_series_to_pane(secondary, pane_id).unwrap();
        model.assign_series_to_pane(overlay, pane_id).unwrap();
        model
            .assign_series_to_default_scale(primary_left, PriceScaleSide::Left)
            .unwrap();
        model.add_price_scale(PriceScale::new(scale_id)).unwrap();
        model.assign_series_to_scale(overlay, scale_id).unwrap();

        let make_marker = |position| {
            SeriesMarker::new(
                0,
                position,
                SeriesMarkerShape::Circle,
                RenderColor::GREEN,
                None,
            )
            .unwrap()
        };
        model
            .set_series_markers(primary_right, [make_marker(SeriesMarkerPosition::AboveBar)])
            .unwrap();
        model
            .set_series_markers(primary_left, [make_marker(SeriesMarkerPosition::BelowBar)])
            .unwrap();
        model
            .set_series_markers(secondary, [make_marker(SeriesMarkerPosition::BelowBar)])
            .unwrap();
        model
            .set_series_markers(overlay, [make_marker(SeriesMarkerPosition::AboveBar)])
            .unwrap();

        assert_eq!(
            marker_margins_for_scale(
                &model,
                PaneId::PRIMARY,
                None,
                Some(PriceScaleSide::Right),
                20.0
            ),
            (23.5, 0.0)
        );
        assert_eq!(
            marker_margins_for_scale(
                &model,
                PaneId::PRIMARY,
                None,
                Some(PriceScaleSide::Left),
                20.0
            ),
            (0.0, 23.5)
        );
        assert_eq!(
            marker_margins_for_scale(&model, pane_id, None, Some(PriceScaleSide::Right), 20.0),
            (0.0, 23.5)
        );
        assert_eq!(
            marker_margins_for_scale(&model, pane_id, Some(scale_id), None, 20.0),
            (23.5, 0.0)
        );
    }
    #[test]
    fn layout_aware_autoscale_applies_and_removes_marker_pixel_margins() {
        use crate::RenderColor;
        use crate::series_markers::{SeriesMarker, SeriesMarkerPosition, SeriesMarkerShape};

        let series_id = SeriesId::new(9_499);
        let mut series = CandlestickSeries::new(series_id);
        series
            .replace_all([candle(0, 100.0, 120.0, 90.0, 110.0)])
            .unwrap();
        let mut model = ChartModel::new();
        model.add_series(series).unwrap();
        let marker = SeriesMarker::new(
            0,
            SeriesMarkerPosition::AboveBar,
            SeriesMarkerShape::Circle,
            RenderColor::GREEN,
            None,
        )
        .unwrap();
        model.set_series_markers(series_id, [marker]).unwrap();

        let layout = crate::layout::ChartLayout::compute(1200.0, 800.0);
        let visible = LogicalRange::new(0.0, 0.0).unwrap();
        assert_eq!(
            update_model_auto_ranges_with_layout(&mut model, visible, &layout),
            Ok(1)
        );
        let marker_zoom = model.vertical_viewport_for_series(series_id).zoom();
        assert!(
            marker_zoom < 0.9,
            "marker pixel margin must extend the default 5% margins"
        );

        model.set_series_markers(series_id, []).unwrap();
        assert_eq!(
            update_model_auto_ranges_with_layout(&mut model, visible, &layout),
            Ok(1)
        );
        let restored_zoom = model.vertical_viewport_for_series(series_id).zoom();
        assert!(
            (restored_zoom - 0.9).abs() < 1e-12,
            "removing markers must restore base margins"
        );
    }
    #[test]
    fn empty_layout_aware_autoscale_does_not_shift_inverted_viewport() {
        use crate::RenderColor;
        use crate::series_markers::{SeriesMarker, SeriesMarkerPosition, SeriesMarkerShape};

        let series_id = SeriesId::new(9_498);
        let mut model = ChartModel::new();
        model.add_series(CandlestickSeries::new(series_id)).unwrap();
        model.set_series_price_scale_inverted(series_id, true);
        model
            .set_series_markers(
                series_id,
                [SeriesMarker::new(
                    0,
                    SeriesMarkerPosition::AboveBar,
                    SeriesMarkerShape::Circle,
                    RenderColor::GREEN,
                    None,
                )
                .unwrap()],
            )
            .unwrap();

        let layout = crate::layout::ChartLayout::compute(1200.0, 800.0);
        let visible = LogicalRange::new(0.0, 1.0).unwrap();
        let before = model.vertical_viewport_for_series(series_id).reference();
        for _ in 0..3 {
            assert_eq!(
                update_model_auto_ranges_with_layout(&mut model, visible, &layout),
                Ok(0)
            );
        }
        assert_eq!(
            model.vertical_viewport_for_series(series_id).reference(),
            before
        );
    }

    #[test]
    fn high_low_mode_includes_visible_candle_wicks() {
        let collection = collection_with_candles(vec![
            candle(0, 100.0, 130.0, 90.0, 110.0),
            candle(1, 110.0, 125.0, 95.0, 105.0),
        ]);
        let range = LogicalRange::new(0.0, 1.0).unwrap();

        assert_eq!(
            calculate_visible_price_range(
                &collection,
                range,
                CandlestickAutoscaleMode::HighLow,
                None
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(90.0, 130.0).unwrap()
            ))
        );
    }

    #[test]
    fn model_auto_range_updates_each_pane_and_preserves_manual_viewports() {
        use crate::pane::PaneId;
        use crate::price_scale::{PriceScale, PriceScaleId, PriceScaleSide};

        let primary_id = SeriesId::new(9_411);
        let secondary_id = SeriesId::new(9_412);
        let overlay_id = PriceScaleId::new(9_413);
        let secondary_pane = PaneId::new(9_414);
        let mut primary = CandlestickSeries::new(primary_id);
        primary
            .replace_all([candle(0, 10.0, 12.0, 8.0, 10.0)])
            .unwrap();
        let mut secondary = CandlestickSeries::new(secondary_id);
        secondary
            .replace_all([candle(0, 100.0, 120.0, 80.0, 100.0)])
            .unwrap();
        let mut model = ChartModel::new();
        model.add_series(primary).unwrap();
        model.add_series(secondary).unwrap();
        model.add_pane(secondary_pane, 1.0).unwrap();
        model
            .assign_series_to_pane(secondary_id, secondary_pane)
            .unwrap();
        model.add_price_scale(PriceScale::new(overlay_id)).unwrap();
        model
            .assign_series_to_scale(secondary_id, overlay_id)
            .unwrap();
        let visible = LogicalRange::new(0.0, 0.0).unwrap();

        assert_eq!(update_model_auto_ranges(&mut model, visible), Ok(2));
        assert_eq!(
            model
                .pane_vertical_viewport(PaneId::PRIMARY, PriceScaleSide::Right)
                .unwrap()
                .reference(),
            (4.0, 10.0)
        );
        assert_eq!(
            model
                .pane_overlay_vertical_viewport(secondary_pane, overlay_id)
                .unwrap()
                .reference(),
            (40.0, 100.0)
        );

        let primary_viewport = model
            .pane_vertical_viewport_mut(PaneId::PRIMARY, PriceScaleSide::Right)
            .unwrap();
        assert!(primary_viewport.set_reference(7.0, 8.0));
        primary_viewport.set_auto_scale(false);
        assert_eq!(update_model_auto_ranges(&mut model, visible), Ok(0));
        assert_eq!(
            model
                .pane_vertical_viewport(PaneId::PRIMARY, PriceScaleSide::Right)
                .unwrap()
                .reference(),
            (7.0, 8.0)
        );
    }

    #[test]
    fn pane_autoscale_isolated_between_panes_and_overlay_scales() {
        use crate::pane::PaneId;
        use crate::price_scale::{PriceScale, PriceScaleId, PriceScaleSide};

        let primary_id = SeriesId::new(9_401);
        let secondary_id = SeriesId::new(9_402);
        let primary_overlay_id = PriceScaleId::new(9_403);
        let secondary_overlay_id = PriceScaleId::new(9_404);
        let pane_id = PaneId::new(9_405);
        let mut primary = CandlestickSeries::new(primary_id);
        primary
            .replace_all([candle(0, 10.0, 12.0, 8.0, 10.0)])
            .unwrap();
        let mut secondary = CandlestickSeries::new(secondary_id);
        secondary
            .replace_all([candle(0, 100.0, 120.0, 80.0, 100.0)])
            .unwrap();
        let mut model = ChartModel::new();
        model.add_series(primary).unwrap();
        model.add_series(secondary).unwrap();
        model.add_pane(pane_id, 1.0).unwrap();
        model.assign_series_to_pane(secondary_id, pane_id).unwrap();
        model
            .add_price_scale(PriceScale::new(primary_overlay_id))
            .unwrap();
        model
            .add_price_scale(PriceScale::new(secondary_overlay_id))
            .unwrap();
        model
            .assign_series_to_scale(primary_id, primary_overlay_id)
            .unwrap();
        model
            .assign_series_to_scale(secondary_id, secondary_overlay_id)
            .unwrap();
        let visible = LogicalRange::new(0.0, 0.0).unwrap();

        assert_eq!(
            calculate_visible_price_range_for_pane_overlay_scale(
                &model,
                PaneId::PRIMARY,
                primary_overlay_id,
                visible,
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(8.0, 12.0).unwrap()
            ))
        );
        assert_eq!(
            calculate_visible_price_range_for_pane_overlay_scale(
                &model,
                pane_id,
                secondary_overlay_id,
                visible,
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(80.0, 120.0).unwrap()
            ))
        );
        assert_eq!(
            calculate_visible_price_range_for_pane_default_scale(
                &model,
                pane_id,
                PriceScaleSide::Right,
                visible,
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Ok(AutoscaleResult::Empty)
        );
        assert_eq!(
            calculate_visible_price_range_for_pane_default_scale(
                &model,
                PaneId::new(99_999),
                PriceScaleSide::Right,
                visible,
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Err(AutoscaleError::UnknownPaneId(PaneId::new(99_999)))
        );
    }

    #[test]
    fn default_scale_autoscale_isolated_between_left_and_right() {
        let mut left = CandlestickSeries::new(SeriesId::new(101));
        left.replace_all([candle(0, 100.0, 110.0, 90.0, 105.0)])
            .unwrap();
        let mut right = CandlestickSeries::new(SeriesId::new(102));
        right
            .replace_all([candle(0, 1_000.0, 1_100.0, 900.0, 1_050.0)])
            .unwrap();
        let mut model = ChartModel::new();
        model.add_series(left).unwrap();
        model.add_series(right).unwrap();
        model
            .assign_series_to_default_scale(
                SeriesId::new(101),
                crate::price_scale::PriceScaleSide::Left,
            )
            .unwrap();
        let visible = LogicalRange::new(0.0, 0.0).unwrap();

        assert_eq!(
            calculate_visible_price_range_for_default_scale(
                &model,
                crate::price_scale::PriceScaleSide::Left,
                visible,
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(90.0, 110.0).unwrap()
            ))
        );
        assert_eq!(
            calculate_visible_price_range_for_default_scale(
                &model,
                crate::price_scale::PriceScaleSide::Right,
                visible,
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(900.0, 1_100.0).unwrap()
            ))
        );
    }

    #[test]
    fn overlay_scale_autoscale_isolated_per_scale() {
        let mut first = CandlestickSeries::new(SeriesId::new(111));
        first
            .replace_all([candle(0, 100.0, 110.0, 90.0, 105.0)])
            .unwrap();
        let mut second = CandlestickSeries::new(SeriesId::new(112));
        second
            .replace_all([candle(0, 1_000.0, 1_100.0, 900.0, 1_050.0)])
            .unwrap();
        let mut model = ChartModel::new();
        model.add_series(first).unwrap();
        model.add_series(second).unwrap();
        let first_scale = crate::price_scale::PriceScaleId::new(9111);
        let second_scale = crate::price_scale::PriceScaleId::new(9112);
        model
            .add_price_scale(crate::price_scale::PriceScale::new(first_scale))
            .unwrap();
        model
            .add_price_scale(crate::price_scale::PriceScale::new(second_scale))
            .unwrap();
        model
            .assign_series_to_scale(SeriesId::new(111), first_scale)
            .unwrap();
        model
            .assign_series_to_scale(SeriesId::new(112), second_scale)
            .unwrap();
        let visible = LogicalRange::new(0.0, 0.0).unwrap();

        assert_eq!(
            calculate_visible_price_range_for_overlay_scale(
                &model,
                first_scale,
                visible,
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(90.0, 110.0).unwrap()
            ))
        );
        assert_eq!(
            calculate_visible_price_range_for_overlay_scale(
                &model,
                second_scale,
                visible,
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(900.0, 1_100.0).unwrap()
            ))
        );
    }

    #[test]
    fn candlestick_only_autoscale_ignores_histogram_values() {
        let mut candles = CandlestickSeries::new(SeriesId::new(1));
        candles
            .replace_all([candle(0, 100.0, 110.0, 90.0, 105.0)])
            .unwrap();
        let mut histogram_series = HistogramSeries::new(SeriesId::new(2));
        histogram_series
            .replace_all([histogram(0, 10_000.0)])
            .unwrap();
        let mut model = ChartModel::new();
        model.add_series(candles).unwrap();
        model.add_histogram_series(histogram_series).unwrap();

        assert_eq!(
            calculate_visible_candlestick_price_range(
                &model,
                LogicalRange::new(0.0, 0.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(90.0, 110.0).unwrap()
            ))
        );
    }

    #[test]
    fn close_mode_ignores_wicks_outside_visible_closes() {
        let collection = collection_with_candles(vec![
            candle(0, 100.0, 130.0, 90.0, 110.0),
            candle(1, 110.0, 125.0, 95.0, 105.0),
        ]);
        let range = LogicalRange::new(0.0, 1.0).unwrap();

        assert_eq!(
            calculate_visible_price_range(
                &collection,
                range,
                CandlestickAutoscaleMode::Close,
                None
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(105.0, 110.0).unwrap()
            ))
        );
    }

    #[test]
    fn sparse_series_use_the_shared_time_scale_logical_indices() {
        let mut candles = CandlestickSeries::new(SeriesId::new(1));
        candles
            .replace_all([
                candle(0, 10.0, 11.0, 9.0, 10.0),
                candle(30, 30.0, 31.0, 29.0, 30.0),
            ])
            .unwrap();
        let mut histogram_series = HistogramSeries::new(SeriesId::new(2));
        histogram_series
            .replace_all([histogram(10, 4.0), histogram(20, 6.0), histogram(40, 8.0)])
            .unwrap();

        let mut collection = SeriesCollection::new();
        collection.add_series(candles).unwrap();
        collection.add_histogram_series(histogram_series).unwrap();

        assert_eq!(collection.time_scale().timestamps(), &[0, 10, 20, 30, 40]);
        assert_eq!(
            calculate_visible_price_range(
                &collection,
                LogicalRange::new(1.2, 3.1).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(4.0, 31.0).unwrap()
            ))
        );
    }

    #[test]
    fn narrow_fractional_ranges_include_adjacent_logical_points() {
        let collection = collection_with_candles(vec![
            candle(0, 10.0, 11.0, 9.0, 10.0),
            candle(1, 20.0, 21.0, 19.0, 20.0),
            candle(2, 30.0, 31.0, 29.0, 30.0),
        ]);

        assert_eq!(
            calculate_visible_price_range(
                &collection,
                LogicalRange::new(1.2, 1.8).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(19.0, 31.0).unwrap()
            ))
        );
    }

    #[test]
    fn histogram_baseline_is_included_only_when_explicitly_supplied() {
        let mut series = HistogramSeries::new(SeriesId::new(2));
        series
            .replace_all([histogram(0, 4.0), histogram(1, 8.0)])
            .unwrap();
        let mut collection = SeriesCollection::new();
        collection.add_histogram_series(series).unwrap();
        let visible = LogicalRange::new(0.0, 1.0).unwrap();

        assert_eq!(
            calculate_visible_price_range(
                &collection,
                visible,
                CandlestickAutoscaleMode::HighLow,
                None
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(4.0, 8.0).unwrap()
            ))
        );
        assert_eq!(
            calculate_visible_price_range(
                &collection,
                visible,
                CandlestickAutoscaleMode::HighLow,
                Some(-2.0)
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(-2.0, 8.0).unwrap()
            ))
        );
    }

    #[test]
    fn configured_histogram_baseline_participates_in_autoscale_without_global_override() {
        let mut series = HistogramSeries::new(SeriesId::new(22));
        series
            .replace_all([histogram(0, 4.0), histogram(1, 8.0)])
            .unwrap();
        assert!(series.set_baseline(Some(-2.0)));
        let mut collection = SeriesCollection::new();
        collection.add_histogram_series(series).unwrap();

        assert_eq!(
            calculate_visible_price_range(
                &collection,
                LogicalRange::new(0.0, 1.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(-2.0, 8.0).unwrap()
            )),
        );
    }

    #[test]
    fn empty_visible_data_returns_an_explicit_empty_result() {
        let collection = collection_with_candles(Vec::new());

        assert_eq!(
            calculate_visible_price_range(
                &collection,
                LogicalRange::new(0.0, 2.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None
            ),
            Ok(AutoscaleResult::Empty)
        );
    }

    #[test]
    fn invalid_baselines_and_overflow_are_reported() {
        let collection = collection_with_candles(Vec::new());
        assert_eq!(
            calculate_visible_price_range(
                &collection,
                LogicalRange::new(0.0, 1.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                Some(f64::NAN)
            ),
            Err(AutoscaleError::NonFiniteHistogramBaseline)
        );

        let extreme = collection_with_candles(vec![candle(0, 0.0, f64::MAX, -f64::MAX, 0.0)]);
        assert_eq!(
            calculate_visible_price_range(
                &extreme,
                LogicalRange::new(0.0, 0.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None
            ),
            Err(AutoscaleError::RangeOverflow)
        );
    }

    #[test]
    fn chart_model_autoscale_uses_model_owned_series_and_scales() {
        let mut candles = CandlestickSeries::new(SeriesId::new(1));
        candles
            .replace_all([candle(0, 100.0, 120.0, 90.0, 110.0)])
            .unwrap();
        let mut model = ChartModel::new();
        model.add_series(candles).unwrap();
        model
            .add_price_scale(crate::price_scale::PriceScale::new(PriceScaleId::new(10)))
            .unwrap();
        model
            .assign_series_to_scale(SeriesId::new(1), PriceScaleId::new(10))
            .unwrap();

        assert_eq!(
            calculate_visible_price_range_for_chart_model(
                &model,
                PriceScaleId::new(10),
                LogicalRange::new(0.0, 0.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(90.0, 120.0).unwrap()
            ))
        );
    }

    #[test]
    fn scale_autoscale_ignores_series_assigned_to_other_scales() {
        let mut candles = CandlestickSeries::new(SeriesId::new(1));
        candles
            .replace_all([candle(0, 100.0, 120.0, 90.0, 110.0)])
            .unwrap();
        let mut histogram_series = HistogramSeries::new(SeriesId::new(2));
        histogram_series.replace_all([histogram(0, 5.0)]).unwrap();
        let mut series = SeriesCollection::new();
        series.add_series(candles).unwrap();
        series.add_histogram_series(histogram_series).unwrap();

        let mut scales = PriceScaleCollection::new();
        scales
            .add_scale(crate::price_scale::PriceScale::new(PriceScaleId::new(10)))
            .unwrap();
        scales
            .add_scale(crate::price_scale::PriceScale::new(PriceScaleId::new(20)))
            .unwrap();
        scales
            .assign_series(SeriesId::new(1), PriceScaleId::new(10))
            .unwrap();
        scales
            .assign_series(SeriesId::new(2), PriceScaleId::new(20))
            .unwrap();

        assert_eq!(
            calculate_visible_price_range_for_collections(
                &series,
                &scales,
                PriceScaleId::new(10),
                LogicalRange::new(0.0, 0.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(90.0, 120.0).unwrap()
            ))
        );
        assert_eq!(
            calculate_visible_price_range_for_collections(
                &series,
                &scales,
                PriceScaleId::new(20),
                LogicalRange::new(0.0, 0.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(5.0, 5.0).unwrap()
            ))
        );
    }

    #[test]
    fn scale_autoscale_combines_only_series_sharing_that_scale() {
        let mut candles = CandlestickSeries::new(SeriesId::new(1));
        candles
            .replace_all([candle(0, 100.0, 120.0, 90.0, 110.0)])
            .unwrap();
        let mut histogram_series = HistogramSeries::new(SeriesId::new(2));
        histogram_series.replace_all([histogram(0, 5.0)]).unwrap();
        let mut series = SeriesCollection::new();
        series.add_series(candles).unwrap();
        series.add_histogram_series(histogram_series).unwrap();

        let mut scales = PriceScaleCollection::new();
        scales
            .add_scale(crate::price_scale::PriceScale::new(PriceScaleId::new(10)))
            .unwrap();
        scales
            .assign_series(SeriesId::new(1), PriceScaleId::new(10))
            .unwrap();
        scales
            .assign_series(SeriesId::new(2), PriceScaleId::new(10))
            .unwrap();

        assert_eq!(
            calculate_visible_price_range_for_collections(
                &series,
                &scales,
                PriceScaleId::new(10),
                LogicalRange::new(0.0, 0.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                Some(0.0),
            ),
            Ok(AutoscaleResult::Range(
                PriceScaleRange::new(0.0, 120.0).unwrap()
            ))
        );
    }

    #[test]
    fn scale_autoscale_reports_unknown_scale_and_stale_series_assignments() {
        let series = collection_with_candles(vec![candle(0, 10.0, 11.0, 9.0, 10.0)]);
        let mut scales = PriceScaleCollection::new();
        scales
            .add_scale(crate::price_scale::PriceScale::new(PriceScaleId::new(10)))
            .unwrap();

        assert_eq!(
            calculate_visible_price_range_for_collections(
                &series,
                &scales,
                PriceScaleId::new(20),
                LogicalRange::new(0.0, 0.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Err(AutoscaleError::UnknownPriceScaleId(PriceScaleId::new(20)))
        );

        scales
            .assign_series(SeriesId::new(99), PriceScaleId::new(10))
            .unwrap();
        assert_eq!(
            calculate_visible_price_range_for_collections(
                &series,
                &scales,
                PriceScaleId::new(10),
                LogicalRange::new(0.0, 0.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Err(AutoscaleError::UnknownAssignedSeries(SeriesId::new(99)))
        );
    }

    #[test]
    fn scale_without_assignments_returns_empty() {
        let series = collection_with_candles(vec![candle(0, 10.0, 11.0, 9.0, 10.0)]);
        let mut scales = PriceScaleCollection::new();
        scales
            .add_scale(crate::price_scale::PriceScale::new(PriceScaleId::new(10)))
            .unwrap();

        assert_eq!(
            calculate_visible_price_range_for_collections(
                &series,
                &scales,
                PriceScaleId::new(10),
                LogicalRange::new(0.0, 0.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None,
            ),
            Ok(AutoscaleResult::Empty)
        );
    }

    #[test]
    fn out_of_data_visible_ranges_return_empty() {
        let collection = collection_with_candles(vec![candle(0, 10.0, 11.0, 9.0, 10.0)]);

        assert_eq!(
            calculate_visible_price_range(
                &collection,
                LogicalRange::new(2.0, 4.0).unwrap(),
                CandlestickAutoscaleMode::HighLow,
                None
            ),
            Ok(AutoscaleResult::Empty)
        );
    }
}
