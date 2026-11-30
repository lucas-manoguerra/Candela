use crate::autoscale::CandlestickAutoscaleMode;
use crate::histogram::{HistogramPoint, HistogramSeries};
use crate::horizontal_viewport::HorizontalViewport;
use crate::price_scale::{PriceScale, PriceScaleId};
use crate::price_scale_collection::{PriceScaleCollection, PriceScaleCollectionError};
use crate::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use crate::series_collection::{ChartSeries, SeriesCollection, SeriesCollectionError};
use crate::vertical_viewport::VerticalViewport;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartModelError {
    UnknownSeriesId(SeriesId),
    Series(SeriesCollectionError),
    PriceScale(PriceScaleCollectionError),
}

impl From<SeriesCollectionError> for ChartModelError {
    fn from(error: SeriesCollectionError) -> Self {
        Self::Series(error)
    }
}

impl From<PriceScaleCollectionError> for ChartModelError {
    fn from(error: PriceScaleCollectionError) -> Self {
        Self::PriceScale(error)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartModel {
    series: SeriesCollection,
    price_scales: PriceScaleCollection,
    horizontal_viewport: HorizontalViewport,
    vertical_viewport: VerticalViewport,
    candlestick_autoscale_mode: CandlestickAutoscaleMode,
    zoom_step: f64,
}

impl Default for ChartModel {
    fn default() -> Self {
        let mut horizontal_viewport = HorizontalViewport::default();
        let _ = horizontal_viewport.set_bar_spacing_limits(
            crate::horizontal_viewport::DEFAULT_BAR_SPACING * 0.1,
            crate::horizontal_viewport::DEFAULT_BAR_SPACING * 2.5,
        );

        Self {
            series: SeriesCollection::default(),
            price_scales: PriceScaleCollection::default(),
            horizontal_viewport,
            vertical_viewport: VerticalViewport::default(),
            candlestick_autoscale_mode: CandlestickAutoscaleMode::default(),
            zoom_step: 0.08,
        }
    }
}

impl ChartModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_series(&mut self, series: CandlestickSeries) -> Result<(), ChartModelError> {
        self.series.add_series(series)?;
        Ok(())
    }

    pub fn add_histogram_series(&mut self, series: HistogramSeries) -> Result<(), ChartModelError> {
        self.series.add_histogram_series(series)?;
        Ok(())
    }

    pub fn add_chart_series(&mut self, series: ChartSeries) -> Result<(), ChartModelError> {
        self.series.add_chart_series(series)?;
        Ok(())
    }

    pub fn replace_paired_points<C, H>(
        &mut self,
        candlestick_id: SeriesId,
        candlestick_points: C,
        histogram_id: SeriesId,
        histogram_points: H,
    ) -> Result<(), ChartModelError>
    where
        C: IntoIterator<Item = CandlestickPoint>,
        H: IntoIterator<Item = HistogramPoint>,
    {
        self.series.replace_paired_points(
            candlestick_id,
            candlestick_points,
            histogram_id,
            histogram_points,
        )?;
        Ok(())
    }

    pub fn upsert_paired_points(
        &mut self,
        candlestick_id: SeriesId,
        candlestick_point: CandlestickPoint,
        histogram_id: SeriesId,
        histogram_point: HistogramPoint,
    ) -> Result<(), ChartModelError> {
        self.series.upsert_paired_points(
            candlestick_id,
            candlestick_point,
            histogram_id,
            histogram_point,
        )?;
        Ok(())
    }

    pub fn update_last_paired_points(
        &mut self,
        candlestick_id: SeriesId,
        candlestick_point: CandlestickPoint,
        histogram_id: SeriesId,
        histogram_point: HistogramPoint,
    ) -> Result<(), ChartModelError> {
        self.series.update_last_paired_points(
            candlestick_id,
            candlestick_point,
            histogram_id,
            histogram_point,
        )?;
        Ok(())
    }

    pub fn remove_series(&mut self, id: SeriesId) -> Option<ChartSeries> {
        let removed = self.series.remove_series(id)?;
        self.price_scales.unassign_series(id);
        Some(removed)
    }

    pub fn add_price_scale(&mut self, scale: PriceScale) -> Result<(), ChartModelError> {
        self.price_scales.add_scale(scale)?;
        Ok(())
    }

    pub fn remove_price_scale(
        &mut self,
        id: PriceScaleId,
    ) -> Result<Option<PriceScale>, ChartModelError> {
        Ok(self.price_scales.remove_scale(id)?)
    }

    pub fn assign_series_to_scale(
        &mut self,
        series_id: SeriesId,
        scale_id: PriceScaleId,
    ) -> Result<Option<PriceScaleId>, ChartModelError> {
        if self.series.series(series_id).is_none() {
            return Err(ChartModelError::UnknownSeriesId(series_id));
        }
        Ok(self.price_scales.assign_series(series_id, scale_id)?)
    }

    pub fn unassign_series_from_scale(&mut self, series_id: SeriesId) -> Option<PriceScaleId> {
        self.price_scales.unassign_series(series_id)
    }

    pub fn series(&self) -> &SeriesCollection {
        &self.series
    }

    pub fn price_scales(&self) -> &PriceScaleCollection {
        &self.price_scales
    }

    pub fn horizontal_viewport(&self) -> &HorizontalViewport {
        &self.horizontal_viewport
    }

    pub fn horizontal_viewport_mut(&mut self) -> &mut HorizontalViewport {
        &mut self.horizontal_viewport
    }

    pub fn vertical_viewport(&self) -> &VerticalViewport {
        &self.vertical_viewport
    }

    pub fn vertical_viewport_mut(&mut self) -> &mut VerticalViewport {
        &mut self.vertical_viewport
    }

    pub fn candlestick_autoscale_mode(&self) -> CandlestickAutoscaleMode {
        self.candlestick_autoscale_mode
    }

    pub fn set_candlestick_autoscale_mode(&mut self, mode: CandlestickAutoscaleMode) {
        self.candlestick_autoscale_mode = mode;
    }

    pub fn zoom_step(&self) -> f64 {
        self.zoom_step
    }

    pub fn set_zoom_step(&mut self, value: f64) -> bool {
        if !value.is_finite() || !(0.01..=0.50).contains(&value) {
            return false;
        }
        self.zoom_step = value;
        true
    }

    pub fn zoom_x(&self) -> f64 {
        self.horizontal_viewport.bar_spacing() / crate::horizontal_viewport::DEFAULT_BAR_SPACING
    }
    pub fn zoom_y(&self) -> f64 {
        self.vertical_viewport.zoom()
    }
    pub fn right_offset(&self) -> f64 {
        self.horizontal_viewport.right_offset()
    }
    pub fn offset_y(&self) -> f64 {
        self.vertical_viewport.offset()
    }
    pub fn candle_spacing(&self) -> f64 {
        self.horizontal_viewport.bar_spacing()
    }
    pub fn price_scale_auto(&self) -> bool {
        self.vertical_viewport.is_auto_scaled()
    }
    pub fn price_scale_locked(&self) -> bool {
        self.vertical_viewport.is_locked()
    }
    pub fn price_scale_inverted(&self) -> bool {
        self.vertical_viewport.is_inverted()
    }
    pub fn set_price_scale_auto(&mut self, enabled: bool) {
        self.vertical_viewport.set_auto_scale(enabled);
        if enabled {
            let (top, bottom) = self.vertical_viewport.margins();
            let _ = self.vertical_viewport.set_margins(top, bottom);
        }
    }
    pub fn set_price_scale_locked(&mut self, locked: bool) {
        self.vertical_viewport.set_locked(locked);
    }
    pub fn set_price_scale_inverted(&mut self, inverted: bool) {
        self.vertical_viewport.set_inverted(inverted);
    }
    pub fn set_zoom(&mut self, x: f64, y: f64) {
        self.set_zoom_x(x);
        self.set_zoom_y(y);
    }
    pub fn set_zoom_x(&mut self, value: f64) -> bool {
        if !value.is_finite() || value <= 0.0 {
            return false;
        }
        self.horizontal_viewport
            .set_bar_spacing(crate::horizontal_viewport::DEFAULT_BAR_SPACING * value)
    }
    pub fn set_zoom_y(&mut self, value: f64) -> bool {
        self.vertical_viewport.set_zoom_preserving_auto_scale(value)
    }
    pub fn set_right_offset(&mut self, value: f64) -> bool {
        self.horizontal_viewport.set_right_offset(value)
    }
    pub fn set_offset_y(&mut self, value: f64) -> bool {
        self.vertical_viewport
            .set_offset_preserving_auto_scale(value)
    }
    pub fn clamp_pan_to_candles(
        &mut self,
        last_logical_index: Option<usize>,
        screen_width: f64,
    ) -> bool {
        self.horizontal_viewport
            .clamp_pan_to_data(last_logical_index, screen_width, 0.05)
    }
    pub fn clamp_zoom_to_candles(&mut self, candle_count: usize, screen_width: f64) -> bool {
        if candle_count == 0 || !screen_width.is_finite() || screen_width <= 0.0 {
            return false;
        }
        self.horizontal_viewport
            .set_bar_spacing(self.horizontal_viewport.bar_spacing())
    }
    #[expect(clippy::too_many_arguments)]
    pub fn zoom_to_at_normalized(
        &mut self,
        zoom_x: f64,
        zoom_y: f64,
        center_x: f64,
        center_y: f64,
        screen_width: f64,
        screen_height: f64,
        last_logical_index: Option<usize>,
    ) -> bool {
        if !screen_height.is_finite() || screen_height <= 0.0 {
            return false;
        }
        let min_zoom = self.horizontal_viewport.min_bar_spacing()
            / crate::horizontal_viewport::DEFAULT_BAR_SPACING;
        let max_zoom = self.horizontal_viewport.max_bar_spacing()
            / crate::horizontal_viewport::DEFAULT_BAR_SPACING;
        let next_x = zoom_x.clamp(min_zoom, max_zoom);
        let changed_x = self.horizontal_viewport.zoom_to_at(
            crate::horizontal_viewport::DEFAULT_BAR_SPACING * next_x,
            center_x.clamp(0.0, 1.0) * screen_width,
            last_logical_index,
            screen_width,
        );
        let changed_y = self
            .vertical_viewport
            .zoom_to_at(zoom_y, center_y.clamp(0.0, 1.0));
        changed_x || changed_y
    }
    pub fn pan_by_chart_pixels(&mut self, dx: f64, dy: f64, screen_height: f64) -> (bool, bool) {
        (
            self.horizontal_viewport.pan_by_pixels(dx),
            self.vertical_viewport.pan_by_pixels(dy, screen_height),
        )
    }
    pub fn zoom_to_at(
        &mut self,
        horizontal_spacing: f64,
        horizontal_anchor: f64,
        vertical_zoom: f64,
        vertical_anchor: f64,
        last_logical_index: Option<usize>,
        screen_width: f64,
    ) -> (bool, bool) {
        let horizontal_changed = self.horizontal_viewport.zoom_to_at(
            horizontal_spacing,
            horizontal_anchor,
            last_logical_index,
            screen_width,
        );
        let vertical_changed = self
            .vertical_viewport
            .zoom_to_at(vertical_zoom, vertical_anchor);
        (horizontal_changed, vertical_changed)
    }

    pub fn pan_by_pixels(
        &mut self,
        delta_x: f64,
        delta_y: f64,
        screen_height: f64,
    ) -> (bool, bool) {
        (
            self.horizontal_viewport.pan_by_pixels(delta_x),
            self.vertical_viewport.pan_by_pixels(delta_y, screen_height),
        )
    }

    pub fn center_on_logical(
        &mut self,
        logical_index: f64,
        last_logical_index: Option<usize>,
        screen_width: f64,
    ) -> bool {
        self.horizontal_viewport
            .center_on_logical(logical_index, last_logical_index, screen_width)
    }

    pub fn fit_logical_range(
        &mut self,
        range: crate::logical_range::LogicalRange,
        last_logical_index: Option<usize>,
        screen_width: f64,
    ) -> bool {
        self.horizontal_viewport
            .fit_logical_range(range, last_logical_index, screen_width)
    }

    pub fn fit_content(&mut self, logical_count: usize, screen_width: f64) -> bool {
        self.horizontal_viewport
            .fit_content(logical_count, screen_width)
    }

    pub fn reset_viewports(&mut self) {
        self.horizontal_viewport.reset();
        self.vertical_viewport.reset();
    }

    pub fn resize_horizontal(
        &mut self,
        previous_width: f64,
        next_width: f64,
        last_logical_index: Option<usize>,
    ) -> bool {
        self.horizontal_viewport.resize_on_container_change(
            previous_width,
            next_width,
            last_logical_index,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::price_scale::PriceScale;
    use crate::series::CandlestickSeries;

    #[test]
    fn interaction_facing_model_api_exposes_native_viewport_operations() {
        let mut model = ChartModel::new();
        assert_eq!(model.zoom_x(), 1.0);
        assert_eq!(model.zoom_y(), 1.0);
        assert!(model.set_zoom_step(0.12));
        assert_eq!(model.zoom_step(), 0.12);
        model.set_zoom(1.5, 2.0);
        assert!((model.zoom_x() - 1.5).abs() < f64::EPSILON);
        assert!((model.zoom_y() - 2.0).abs() < f64::EPSILON);
        assert!(model.set_right_offset(-3.0));
        assert_eq!(model.right_offset(), -3.0);
        assert!(model.set_offset_y(0.25));
        assert_eq!(model.offset_y(), 0.25);
        model.set_price_scale_locked(true);
        assert!(model.price_scale_locked());
        model.set_price_scale_inverted(true);
        assert!(model.price_scale_inverted());
        model.set_price_scale_auto(true);
        assert!(model.price_scale_auto());
        assert_eq!(
            model.candle_spacing(),
            model.horizontal_viewport().bar_spacing()
        );
    }
    #[test]
    fn chart_model_owns_independent_time_and_price_viewports() {
        let mut model = ChartModel::new();
        assert_eq!(model.horizontal_viewport().bar_spacing(), 20.0);
        assert!(model.vertical_viewport().is_auto_scaled());

        assert!(model.horizontal_viewport_mut().set_bar_spacing(12.0));
        assert!(model.vertical_viewport_mut().set_reference(25.0, 150.0));

        assert_eq!(model.horizontal_viewport().bar_spacing(), 12.0);
        assert_eq!(model.vertical_viewport().reference(), (25.0, 150.0));
    }

    #[test]
    fn candlestick_autoscale_mode_is_owned_by_the_native_model() {
        let mut model = ChartModel::new();
        assert_eq!(
            model.candlestick_autoscale_mode(),
            CandlestickAutoscaleMode::HighLow
        );
        model.set_candlestick_autoscale_mode(CandlestickAutoscaleMode::Close);
        assert_eq!(
            model.candlestick_autoscale_mode(),
            CandlestickAutoscaleMode::Close
        );
        model.reset_viewports();
        assert_eq!(
            model.candlestick_autoscale_mode(),
            CandlestickAutoscaleMode::Close
        );
    }

    #[test]
    fn removing_a_series_also_removes_its_scale_assignment() {
        let mut model = ChartModel::new();
        let series_id = SeriesId::new(1);
        let scale_id = PriceScaleId::new(10);
        model.add_series(CandlestickSeries::new(series_id)).unwrap();
        model.add_price_scale(PriceScale::new(scale_id)).unwrap();
        model.assign_series_to_scale(series_id, scale_id).unwrap();

        assert!(model.remove_series(series_id).is_some());
        assert_eq!(model.price_scales().scale_for_series(series_id), None);
        assert!(
            model
                .price_scales()
                .series_for_scale(scale_id)
                .next()
                .is_none()
        );
        assert!(model.series().is_empty());
    }

    #[test]
    fn unknown_series_cannot_be_assigned_to_a_scale() {
        let mut model = ChartModel::new();
        let scale_id = PriceScaleId::new(10);
        model.add_price_scale(PriceScale::new(scale_id)).unwrap();

        assert_eq!(
            model.assign_series_to_scale(SeriesId::new(99), scale_id),
            Err(ChartModelError::UnknownSeriesId(SeriesId::new(99)))
        );
        assert_eq!(
            model.price_scales().scale_for_series(SeriesId::new(99)),
            None
        );
    }

    #[test]
    fn unknown_scale_does_not_change_series_assignments() {
        let mut model = ChartModel::new();
        let series_id = SeriesId::new(1);
        model.add_series(CandlestickSeries::new(series_id)).unwrap();

        assert_eq!(
            model.assign_series_to_scale(series_id, PriceScaleId::new(99)),
            Err(ChartModelError::PriceScale(
                PriceScaleCollectionError::UnknownPriceScaleId(PriceScaleId::new(99))
            ))
        );
        assert_eq!(model.price_scales().scale_for_series(series_id), None);
    }

    #[test]
    fn assigned_scales_cannot_be_removed() {
        let mut model = ChartModel::new();
        let series_id = SeriesId::new(1);
        let scale_id = PriceScaleId::new(10);
        model.add_series(CandlestickSeries::new(series_id)).unwrap();
        model.add_price_scale(PriceScale::new(scale_id)).unwrap();
        model.assign_series_to_scale(series_id, scale_id).unwrap();

        assert_eq!(
            model.remove_price_scale(scale_id),
            Err(ChartModelError::PriceScale(
                PriceScaleCollectionError::PriceScaleInUse(scale_id)
            ))
        );
    }

    #[test]
    fn removing_an_unknown_series_does_not_change_assignments() {
        let mut model = ChartModel::new();
        let series_id = SeriesId::new(1);
        let scale_id = PriceScaleId::new(10);
        model.add_series(CandlestickSeries::new(series_id)).unwrap();
        model.add_price_scale(PriceScale::new(scale_id)).unwrap();
        model.assign_series_to_scale(series_id, scale_id).unwrap();

        assert_eq!(model.remove_series(SeriesId::new(99)), None);
        assert_eq!(
            model.price_scales().scale_for_series(series_id),
            Some(scale_id)
        );
    }

    #[test]
    fn native_model_zoom_preserves_both_axis_anchors() {
        let mut model = ChartModel::new();
        model.horizontal_viewport_mut().set_bar_spacing(8.0);
        model.horizontal_viewport_mut().set_right_offset(3.5);
        model.vertical_viewport_mut().set_reference(100.0, 50.0);
        model.vertical_viewport_mut().set_auto_scale(false);
        let logical_before = model
            .horizontal_viewport()
            .coordinate_to_logical(275.0, Some(100), 900.0)
            .unwrap();
        let price_before = model
            .vertical_viewport()
            .coordinate_to_value(0.3, 0.0, 1.0)
            .unwrap();

        let changed = model.zoom_to_at(16.0, 275.0, 2.0, 0.3, Some(100), 900.0);

        assert_eq!(changed, (true, true));
        let logical_after = model
            .horizontal_viewport()
            .coordinate_to_logical(275.0, Some(100), 900.0)
            .unwrap();
        let price_after = model
            .vertical_viewport()
            .coordinate_to_value(0.3, 0.0, 1.0)
            .unwrap();
        assert!((logical_before - logical_after).abs() < 1e-10);
        assert!((price_before - price_after).abs() < 1e-10);
    }

    #[test]
    fn native_horizontal_zoom_limits_match_legacy_interaction_bounds() {
        let mut model = ChartModel::new();

        assert!((model.horizontal_viewport().min_bar_spacing() - 2.0).abs() < f64::EPSILON);
        assert!((model.horizontal_viewport().max_bar_spacing() - 50.0).abs() < f64::EPSILON);

        assert!(model.set_zoom_x(0.01));
        assert!((model.zoom_x() - 0.1).abs() < f64::EPSILON);
        assert!(model.set_zoom_x(10.0));
        assert!((model.zoom_x() - 2.5).abs() < f64::EPSILON);
    }

    #[test]
    fn normalized_horizontal_zoom_uses_horizontal_limits_not_price_scale_limits() {
        let mut model = ChartModel::new();
        model
            .vertical_viewport_mut()
            .set_zoom_limits(0.5, 0.75)
            .unwrap();
        model.vertical_viewport_mut().set_auto_scale(false);

        assert!(model.zoom_to_at_normalized(2.0, 1.0, 0.5, 0.5, 1_000.0, 500.0, Some(99)));
        assert!((model.zoom_x() - 2.0).abs() < f64::EPSILON);
        assert!((model.zoom_y() - 0.75).abs() < f64::EPSILON);
    }

    #[test]
    fn native_model_pan_and_fit_operations_update_owned_viewports() {
        let mut model = ChartModel::new();
        assert_eq!(model.pan_by_pixels(40.0, 20.0, 400.0), (true, true));
        assert!(model.horizontal_viewport().right_offset() < 0.0);
        assert_ne!(model.vertical_viewport().offset(), 0.0);
        assert!(model.fit_content(50, 1_000.0));
        let visible = model
            .horizontal_viewport()
            .visible_range(Some(49), 1_000.0)
            .unwrap();
        assert!(visible.from() <= 0.0);
        assert!(visible.to() >= 49.0);
        model.reset_viewports();
        assert_eq!(model.horizontal_viewport().bar_spacing(), 20.0);
        assert!(model.vertical_viewport().is_auto_scaled());
    }
}
