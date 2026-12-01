//! Authoritative mutable chart state, including series, scales, and viewports.

use crate::autoscale::CandlestickAutoscaleMode;
use crate::histogram::{HistogramPoint, HistogramSeries};
use crate::horizontal_viewport::HorizontalViewport;
use crate::layout::PriceAxisHit;
use crate::pane::{Pane, PaneCollection, PaneCollectionError, PaneId};
use crate::price_format::PriceFormat;
use crate::price_scale::{PriceScale, PriceScaleId, PriceScaleSide};
use crate::price_scale_collection::{PriceScaleCollection, PriceScaleCollectionError};
use crate::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use crate::series_collection::{ChartSeries, SeriesCollection, SeriesCollectionError};
use crate::series_markers::{SeriesMarker, SeriesMarkers, SeriesMarkersOptions};
use crate::vertical_viewport::VerticalViewport;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Errors produced when chart model state or series assignments are invalid.
pub enum ChartModelError {
    /// The referenced series does not exist in the model.
    UnknownSeriesId(SeriesId),
    /// A series collection operation failed.
    Series(SeriesCollectionError),
    /// A price scale collection operation failed.
    PriceScale(PriceScaleCollectionError),
    /// The requested side is not valid for a default price scale.
    InvalidDefaultPriceScaleSide(PriceScaleSide),
    /// A pane registry operation failed.
    Pane(PaneCollectionError),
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

impl From<PaneCollectionError> for ChartModelError {
    fn from(error: PaneCollectionError) -> Self {
        Self::Pane(error)
    }
}

/// Series targets for the visible left and right price-axis columns.
pub type PriceAxisSeriesTargets = (Vec<Option<SeriesId>>, Vec<Option<SeriesId>>);

/// Resolved series target for a visible price-axis column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriceAxisTarget {
    pane_id: PaneId,
    side: PriceScaleSide,
    axis_index: usize,
    series_id: SeriesId,
}

impl PriceAxisTarget {
    /// Returns the pane owning the selected price axis.
    pub fn pane_id(self) -> PaneId {
        self.pane_id
    }

    /// Returns the visible side of the selected price axis.
    pub fn side(self) -> PriceScaleSide {
        self.side
    }

    /// Returns the zero-based axis column index on the selected side.
    pub fn axis_index(self) -> usize {
        self.axis_index
    }

    /// Returns the series whose assigned scale is represented by this axis.
    pub fn series_id(self) -> SeriesId {
        self.series_id
    }
}

#[derive(Debug, Clone, PartialEq)]
struct PaneVerticalViewports {
    left: VerticalViewport,
    right: VerticalViewport,
    overlays: HashMap<PriceScaleId, VerticalViewport>,
}

impl PaneVerticalViewports {
    fn new(scale_ids: impl IntoIterator<Item = PriceScaleId>) -> Self {
        Self {
            left: VerticalViewport::default(),
            right: VerticalViewport::default(),
            overlays: scale_ids
                .into_iter()
                .map(|id| (id, VerticalViewport::default()))
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
/// Owns chart series, price scales, viewports, and chart-wide navigation state.
///
/// Mutations are applied to the model so renderers and interaction adapters can
/// derive a consistent scene from one authoritative state.
pub struct ChartModel {
    series: SeriesCollection,
    series_markers: HashMap<SeriesId, SeriesMarkers>,
    panes: PaneCollection,
    price_scales: PriceScaleCollection,
    horizontal_viewport: HorizontalViewport,
    vertical_viewport: VerticalViewport,
    left_vertical_viewport: VerticalViewport,
    overlay_vertical_viewports: HashMap<PriceScaleId, VerticalViewport>,
    pane_vertical_viewports: HashMap<PaneId, PaneVerticalViewports>,
    default_scale_assignments: Vec<(SeriesId, PriceScaleSide)>,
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
            series_markers: HashMap::new(),
            panes: PaneCollection::default(),
            price_scales: PriceScaleCollection::default(),
            horizontal_viewport,
            vertical_viewport: VerticalViewport::default(),
            left_vertical_viewport: VerticalViewport::default(),
            overlay_vertical_viewports: HashMap::new(),
            pane_vertical_viewports: HashMap::new(),
            default_scale_assignments: Vec::new(),
            candlestick_autoscale_mode: CandlestickAutoscaleMode::default(),
            zoom_step: 0.08,
        }
    }
}

impl ChartModel {
    /// Creates an empty chart model with default horizontal and right-side vertical viewports.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the model-owned pane registry.
    pub fn panes(&self) -> &PaneCollection {
        &self.panes
    }

    /// Registers a new pane with a relative layout height weight.
    pub fn add_pane(&mut self, id: PaneId, height_weight: f64) -> Result<(), ChartModelError> {
        self.panes.add_pane(id, height_weight)?;
        self.pane_vertical_viewports.insert(
            id,
            PaneVerticalViewports::new(self.price_scales.scales().map(PriceScale::id)),
        );
        Ok(())
    }

    /// Updates the relative height weight of a registered pane.
    pub fn set_pane_height_weight(
        &mut self,
        id: PaneId,
        height_weight: f64,
    ) -> Result<(), ChartModelError> {
        self.panes.set_height_weight(id, height_weight)?;
        Ok(())
    }

    /// Removes an empty non-primary pane.
    pub fn remove_pane(&mut self, id: PaneId) -> Result<Option<Pane>, ChartModelError> {
        let removed = self.panes.remove_pane(id)?;
        if removed.is_some() {
            self.pane_vertical_viewports.remove(&id);
        }
        Ok(removed)
    }

    /// Returns the pane assigned to a series, defaulting to the primary pane.
    pub fn pane_for_series(&self, series_id: SeriesId) -> PaneId {
        self.panes.pane_for_series(series_id)
    }

    /// Assigns a registered series to a pane and returns its previous pane.
    pub fn assign_series_to_pane(
        &mut self,
        series_id: SeriesId,
        pane_id: PaneId,
    ) -> Result<PaneId, ChartModelError> {
        if self.series.series(series_id).is_none() {
            return Err(ChartModelError::UnknownSeriesId(series_id));
        }
        Ok(self.panes.assign_series(series_id, pane_id)?)
    }

    /// Adds a candlestick series. Series identifiers must be unique across all series kinds.
    pub fn add_series(&mut self, series: CandlestickSeries) -> Result<(), ChartModelError> {
        self.series.add_series(series)?;
        Ok(())
    }

    /// Adds a histogram series. Its identifier must be unique across all series kinds.
    pub fn add_histogram_series(&mut self, series: HistogramSeries) -> Result<(), ChartModelError> {
        self.series.add_histogram_series(series)?;
        Ok(())
    }

    /// Adds a typed chart series while preserving the shared series identity namespace.
    pub fn add_chart_series(&mut self, series: ChartSeries) -> Result<(), ChartModelError> {
        self.series.add_chart_series(series)?;
        Ok(())
    }

    /// Atomically replaces candlestick and histogram data using matching timestamps.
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

    /// Atomically inserts or replaces one matching candlestick and histogram observation.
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

    /// Atomically appends or replaces the latest matching candlestick and histogram observations.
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

    /// Replaces all observations in a registered candlestick series.
    pub fn replace_candlestick_points<I>(
        &mut self,
        id: SeriesId,
        points: I,
    ) -> Result<(), ChartModelError>
    where
        I: IntoIterator<Item = CandlestickPoint>,
    {
        self.series.replace_candlestick_points(id, points)?;
        Ok(())
    }

    /// Replaces all observations in a registered histogram series.
    pub fn replace_histogram_points<I>(
        &mut self,
        id: SeriesId,
        points: I,
    ) -> Result<(), ChartModelError>
    where
        I: IntoIterator<Item = HistogramPoint>,
    {
        self.series.replace_histogram_points(id, points)?;
        Ok(())
    }

    /// Inserts or replaces one observation in a candlestick series.
    pub fn upsert_candlestick_point(
        &mut self,
        id: SeriesId,
        point: CandlestickPoint,
    ) -> Result<(), ChartModelError> {
        self.series.upsert_candlestick_point(id, point)?;
        Ok(())
    }

    /// Inserts or replaces one observation in a histogram series.
    pub fn upsert_histogram_point(
        &mut self,
        id: SeriesId,
        point: HistogramPoint,
    ) -> Result<(), ChartModelError> {
        self.series.upsert_histogram_point(id, point)?;
        Ok(())
    }

    /// Appends or replaces the latest observation in a candlestick series.
    pub fn update_last_candlestick_point(
        &mut self,
        id: SeriesId,
        point: CandlestickPoint,
    ) -> Result<(), ChartModelError> {
        self.series.update_last_candlestick_point(id, point)?;
        Ok(())
    }

    /// Appends or replaces the latest observation in a histogram series.
    pub fn update_last_histogram_point(
        &mut self,
        id: SeriesId,
        point: HistogramPoint,
    ) -> Result<(), ChartModelError> {
        self.series.update_last_histogram_point(id, point)?;
        Ok(())
    }
    /// Removes a series and its scale assignment, returning the removed series when present.
    pub fn remove_series(&mut self, id: SeriesId) -> Option<ChartSeries> {
        let removed = self.series.remove_series(id)?;
        self.series_markers.remove(&id);
        self.price_scales.unassign_series(id);
        self.panes.unassign_series(id);
        self.default_scale_assignments
            .retain(|(series_id, _)| *series_id != id);
        Some(removed)
    }

    /// Replaces the marker list owned by the specified series.
    ///
    /// Marker state is independent from series observations. An empty list clears
    /// the visible markers while retaining the marker collection and its options.
    pub fn set_series_markers<I>(
        &mut self,
        series_id: SeriesId,
        markers: I,
    ) -> Result<(), ChartModelError>
    where
        I: IntoIterator<Item = SeriesMarker>,
    {
        if self.series.series(series_id).is_none() {
            return Err(ChartModelError::UnknownSeriesId(series_id));
        }
        self.series_markers
            .entry(series_id)
            .or_default()
            .set_markers(markers);
        Ok(())
    }

    /// Returns the marker collection owned by the specified series, when present.
    pub fn series_markers(&self, series_id: SeriesId) -> Option<&SeriesMarkers> {
        self.series_markers.get(&series_id)
    }

    /// Replaces the shared options for a series marker collection.
    ///
    /// Calling this method creates an empty marker collection when the series has
    /// no markers yet.
    pub fn set_series_markers_options(
        &mut self,
        series_id: SeriesId,
        options: SeriesMarkersOptions,
    ) -> Result<(), ChartModelError> {
        if self.series.series(series_id).is_none() {
            return Err(ChartModelError::UnknownSeriesId(series_id));
        }
        self.series_markers
            .entry(series_id)
            .or_default()
            .set_options(options);
        Ok(())
    }

    /// Detaches the marker collection from a series and returns its previous state.
    pub fn clear_series_markers(
        &mut self,
        series_id: SeriesId,
    ) -> Result<Option<SeriesMarkers>, ChartModelError> {
        if self.series.series(series_id).is_none() {
            return Err(ChartModelError::UnknownSeriesId(series_id));
        }
        Ok(self.series_markers.remove(&series_id))
    }
    /// Sets the price format owned by the specified series.
    pub fn set_series_price_format(
        &mut self,
        series_id: SeriesId,
        price_format: PriceFormat,
    ) -> Result<(), ChartModelError> {
        self.series.set_price_format(series_id, price_format)?;
        Ok(())
    }
    /// Registers an independent explicit price scale.
    pub fn add_price_scale(&mut self, scale: PriceScale) -> Result<(), ChartModelError> {
        let id = scale.id();
        self.price_scales.add_scale(scale)?;
        self.overlay_vertical_viewports
            .insert(id, VerticalViewport::default());
        for pane in self.pane_vertical_viewports.values_mut() {
            pane.overlays.insert(id, VerticalViewport::default());
        }
        Ok(())
    }

    /// Removes an explicit price scale when no series remain assigned to it.
    pub fn remove_price_scale(
        &mut self,
        id: PriceScaleId,
    ) -> Result<Option<PriceScale>, ChartModelError> {
        let removed = self.price_scales.remove_scale(id)?;
        if removed.is_some() {
            self.overlay_vertical_viewports.remove(&id);
            for pane in self.pane_vertical_viewports.values_mut() {
                pane.overlays.remove(&id);
            }
        }
        Ok(removed)
    }

    /// Assigns a series to an explicit price scale and returns its previous assignment.
    pub fn assign_series_to_scale(
        &mut self,
        series_id: SeriesId,
        scale_id: PriceScaleId,
    ) -> Result<Option<PriceScaleId>, ChartModelError> {
        if self.series.series(series_id).is_none() {
            return Err(ChartModelError::UnknownSeriesId(series_id));
        }
        self.default_scale_assignments
            .retain(|(id, _)| *id != series_id);
        Ok(self.price_scales.assign_series(series_id, scale_id)?)
    }

    /// Assigns a series to the default left or right scale and returns its previous side.
    pub fn assign_series_to_default_scale(
        &mut self,
        series_id: SeriesId,
        side: PriceScaleSide,
    ) -> Result<Option<PriceScaleSide>, ChartModelError> {
        if self.series.series(series_id).is_none() {
            return Err(ChartModelError::UnknownSeriesId(series_id));
        }
        if side == PriceScaleSide::Overlay {
            return Err(ChartModelError::InvalidDefaultPriceScaleSide(side));
        }
        self.price_scales.unassign_series(series_id);
        if let Some((_, current_side)) = self
            .default_scale_assignments
            .iter_mut()
            .find(|(id, _)| *id == series_id)
        {
            let previous = *current_side;
            *current_side = side;
            return Ok(Some(previous));
        }
        self.default_scale_assignments.push((series_id, side));
        Ok(None)
    }

    /// Returns the default left or right side used by a series without an explicit scale.
    pub fn default_scale_side_for_series(&self, series_id: SeriesId) -> PriceScaleSide {
        self.default_scale_assignments
            .iter()
            .find_map(|(id, side)| (*id == series_id).then_some(*side))
            .unwrap_or(PriceScaleSide::Right)
    }

    /// Returns the visible axis side resolved for the specified series.
    pub fn price_axis_side_for_series(&self, series_id: SeriesId) -> PriceScaleSide {
        self.price_scales
            .scale_for_series(series_id)
            .and_then(|scale_id| self.price_scales.scale(scale_id))
            .map(PriceScale::side)
            .unwrap_or_else(|| self.default_scale_side_for_series(series_id))
    }

    /// Returns the vertical viewport assigned to a series, scoped to its pane.
    pub fn vertical_viewport_for_series(&self, series_id: SeriesId) -> &VerticalViewport {
        let pane_id = self.pane_for_series(series_id);
        match self.pane_vertical_viewports.get(&pane_id) {
            Some(pane) if pane_id != PaneId::PRIMARY => {
                if let Some(scale_id) = self.price_scales.scale_for_series(series_id) {
                    return pane
                        .overlays
                        .get(&scale_id)
                        .unwrap_or(&self.vertical_viewport);
                }
                return match self.default_scale_side_for_series(series_id) {
                    PriceScaleSide::Left => &pane.left,
                    PriceScaleSide::Right | PriceScaleSide::Overlay => &pane.right,
                };
            }
            _ => {}
        }
        if let Some(scale_id) = self.price_scales.scale_for_series(series_id) {
            return self
                .overlay_vertical_viewports
                .get(&scale_id)
                .unwrap_or(&self.vertical_viewport);
        }
        match self.default_scale_side_for_series(series_id) {
            PriceScaleSide::Left => &self.left_vertical_viewport,
            PriceScaleSide::Right | PriceScaleSide::Overlay => &self.vertical_viewport,
        }
    }

    /// Returns mutable access to the vertical viewport assigned to a series and its pane.
    pub fn vertical_viewport_for_series_mut(
        &mut self,
        series_id: SeriesId,
    ) -> &mut VerticalViewport {
        let pane_id = self.pane_for_series(series_id);
        let scale_id = self.price_scales.scale_for_series(series_id);
        let side = self.default_scale_side_for_series(series_id);
        match self.pane_vertical_viewports.get_mut(&pane_id) {
            Some(pane) if pane_id != PaneId::PRIMARY => {
                if let Some(scale_id) = scale_id {
                    return pane.overlays.entry(scale_id).or_default();
                }
                return match side {
                    PriceScaleSide::Left => &mut pane.left,
                    PriceScaleSide::Right | PriceScaleSide::Overlay => &mut pane.right,
                };
            }
            _ => {}
        }
        if let Some(scale_id) = scale_id {
            return self.overlay_vertical_viewports.entry(scale_id).or_default();
        }
        match side {
            PriceScaleSide::Left => &mut self.left_vertical_viewport,
            PriceScaleSide::Right | PriceScaleSide::Overlay => &mut self.vertical_viewport,
        }
    }

    /// Returns a pane's default left or right price viewport.
    pub fn pane_vertical_viewport(
        &self,
        pane_id: PaneId,
        side: PriceScaleSide,
    ) -> Option<&VerticalViewport> {
        if !self.panes.contains(pane_id) || side == PriceScaleSide::Overlay {
            return None;
        }
        if pane_id == PaneId::PRIMARY {
            return Some(match side {
                PriceScaleSide::Left => &self.left_vertical_viewport,
                PriceScaleSide::Right => &self.vertical_viewport,
                PriceScaleSide::Overlay => unreachable!(),
            });
        }
        self.pane_vertical_viewports
            .get(&pane_id)
            .map(|pane| match side {
                PriceScaleSide::Left => &pane.left,
                PriceScaleSide::Right => &pane.right,
                PriceScaleSide::Overlay => unreachable!(),
            })
    }

    /// Returns mutable access to a pane's default left or right price viewport.
    pub fn pane_vertical_viewport_mut(
        &mut self,
        pane_id: PaneId,
        side: PriceScaleSide,
    ) -> Option<&mut VerticalViewport> {
        if !self.panes.contains(pane_id) || side == PriceScaleSide::Overlay {
            return None;
        }
        if pane_id == PaneId::PRIMARY {
            return Some(match side {
                PriceScaleSide::Left => &mut self.left_vertical_viewport,
                PriceScaleSide::Right => &mut self.vertical_viewport,
                PriceScaleSide::Overlay => unreachable!(),
            });
        }
        self.pane_vertical_viewports
            .get_mut(&pane_id)
            .map(|pane| match side {
                PriceScaleSide::Left => &mut pane.left,
                PriceScaleSide::Right => &mut pane.right,
                PriceScaleSide::Overlay => unreachable!(),
            })
    }

    /// Returns an explicit overlay viewport within the requested pane.
    pub fn pane_overlay_vertical_viewport(
        &self,
        pane_id: PaneId,
        scale_id: PriceScaleId,
    ) -> Option<&VerticalViewport> {
        if !self.panes.contains(pane_id) || self.price_scales.scale(scale_id).is_none() {
            return None;
        }
        if pane_id == PaneId::PRIMARY {
            return self.overlay_vertical_viewports.get(&scale_id);
        }
        self.pane_vertical_viewports
            .get(&pane_id)
            .and_then(|pane| pane.overlays.get(&scale_id))
    }

    /// Returns mutable access to an explicit overlay viewport within the requested pane.
    pub fn pane_overlay_vertical_viewport_mut(
        &mut self,
        pane_id: PaneId,
        scale_id: PriceScaleId,
    ) -> Option<&mut VerticalViewport> {
        if !self.panes.contains(pane_id) || self.price_scales.scale(scale_id).is_none() {
            return None;
        }
        if pane_id == PaneId::PRIMARY {
            return self.overlay_vertical_viewports.get_mut(&scale_id);
        }
        self.pane_vertical_viewports
            .get_mut(&pane_id)
            .and_then(|pane| pane.overlays.get_mut(&scale_id))
    }

    /// Returns the viewport owned by an explicit overlay scale, if it exists.
    pub fn overlay_vertical_viewport(&self, scale_id: PriceScaleId) -> Option<&VerticalViewport> {
        self.overlay_vertical_viewports.get(&scale_id)
    }

    /// Returns mutable access to an explicit overlay scale viewport, if it exists.
    pub fn overlay_vertical_viewport_mut(
        &mut self,
        scale_id: PriceScaleId,
    ) -> Option<&mut VerticalViewport> {
        self.overlay_vertical_viewports.get_mut(&scale_id)
    }

    /// Returns the default left-side vertical viewport.
    pub fn left_vertical_viewport(&self) -> &VerticalViewport {
        &self.left_vertical_viewport
    }

    /// Returns mutable access to the default left-side vertical viewport.
    pub fn left_vertical_viewport_mut(&mut self) -> &mut VerticalViewport {
        &mut self.left_vertical_viewport
    }

    /// Returns the default right-side vertical viewport.
    pub fn right_vertical_viewport(&self) -> &VerticalViewport {
        &self.vertical_viewport
    }

    /// Returns mutable access to the default right-side vertical viewport.
    pub fn right_vertical_viewport_mut(&mut self) -> &mut VerticalViewport {
        &mut self.vertical_viewport
    }

    /// Enables or disables automatic scaling on the viewport assigned to a series.
    pub fn set_series_price_scale_auto(&mut self, series_id: SeriesId, enabled: bool) {
        self.vertical_viewport_for_series_mut(series_id)
            .set_auto_scale(enabled);
    }

    /// Locks or unlocks vertical navigation on the viewport assigned to a series.
    pub fn set_series_price_scale_locked(&mut self, series_id: SeriesId, locked: bool) {
        self.vertical_viewport_for_series_mut(series_id)
            .set_locked(locked);
    }

    /// Sets inversion on the viewport assigned to a series.
    pub fn set_series_price_scale_inverted(&mut self, series_id: SeriesId, inverted: bool) {
        self.vertical_viewport_for_series_mut(series_id)
            .set_inverted(inverted);
    }

    /// Pans only the vertical viewport assigned to the specified series.
    pub fn pan_series_price_scale(
        &mut self,
        series_id: SeriesId,
        delta_y: f64,
        screen_height: f64,
    ) -> bool {
        self.vertical_viewport_for_series_mut(series_id)
            .pan_by_pixels(delta_y, screen_height)
    }

    /// Zooms only the vertical viewport assigned to a series around a normalized anchor.
    pub fn zoom_series_price_scale_to_at(
        &mut self,
        series_id: SeriesId,
        zoom: f64,
        anchor: f64,
    ) -> bool {
        self.vertical_viewport_for_series_mut(series_id)
            .zoom_to_at(zoom, anchor)
    }

    /// Removes an explicit scale assignment and returns the previous scale identifier.
    pub fn unassign_series_from_scale(&mut self, series_id: SeriesId) -> Option<PriceScaleId> {
        self.price_scales.unassign_series(series_id)
    }

    /// Sets the series drawing order used when resolving shared-scale price formatting.
    pub fn set_series_z_order(&mut self, series_id: SeriesId, z_order: usize) -> bool {
        self.series.set_series_order(series_id, z_order)
    }

    /// Returns the current drawing order of a series.
    pub fn series_z_order(&self, series_id: SeriesId) -> Option<usize> {
        self.series.series_order(series_id)
    }

    /// Returns the lowest-order series selected as the price format source for a shared scale.
    pub fn resolved_price_format_source(&self, series_id: SeriesId) -> Option<SeriesId> {
        let selected_scale = self.price_scales.scale_for_series(series_id);
        let selected_default_side = self.default_scale_side_for_series(series_id);
        self.series
            .iter()
            .filter(|series| match selected_scale {
                Some(scale_id) => self.price_scales.scale_for_series(series.id()) == Some(scale_id),
                None => {
                    self.price_scales.scale_for_series(series.id()).is_none()
                        && self.default_scale_side_for_series(series.id()) == selected_default_side
                }
            })
            .min_by_key(|series| self.series.series_order(series.id()).unwrap_or(usize::MAX))
            .map(|series| series.id())
    }

    /// Returns the price format inherited from the resolved source series.
    pub fn resolved_price_format(&self, series_id: SeriesId) -> Option<PriceFormat> {
        let source_id = self.resolved_price_format_source(series_id)?;
        self.series
            .series(source_id)
            .map(|series| series.price_format())
    }
    pub(crate) fn series(&self) -> &SeriesCollection {
        &self.series
    }

    /// Returns a read-only view of a series identified by its stable ID.
    pub fn series_by_id(&self, id: SeriesId) -> Option<crate::ChartSeriesRef<'_>> {
        self.series.series(id)
    }

    /// Iterates over all registered series in drawing order.
    pub fn iter_series(&self) -> impl Iterator<Item = crate::ChartSeriesRef<'_>> {
        self.series.iter()
    }

    /// Returns the ordered whitespace timestamps registered for one series.
    pub fn series_whitespace_points(&self, id: SeriesId) -> Option<&[i64]> {
        self.series.whitespace_points(id)
    }

    /// Replaces the whitespace timestamps for a registered series.
    ///
    /// Whitespace points occupy logical time positions without producing price or
    /// histogram geometry. They are included in the shared time scale used by axes
    /// and renderer-neutral scenes.
    pub fn set_series_whitespace_points<I>(
        &mut self,
        id: SeriesId,
        timestamps: I,
    ) -> Result<(), ChartModelError>
    where
        I: IntoIterator<Item = i64>,
    {
        self.series.set_whitespace_points(id, timestamps)?;
        Ok(())
    }
    /// Returns the shared logical time scale used by all registered series.
    pub fn time_scale(&self) -> &crate::time_scale::TimeScale {
        self.series.time_scale()
    }

    /// Returns the series targets for each visible left and right price-axis column.
    pub fn price_axis_series_targets(&self) -> (Vec<Option<SeriesId>>, Vec<Option<SeriesId>>) {
        let mut left = Vec::new();
        let mut right = vec![None];

        let left_default_source = self
            .series
            .iter()
            .filter(|series| {
                self.price_scales.scale_for_series(series.id()).is_none()
                    && self.default_scale_side_for_series(series.id()) == PriceScaleSide::Left
            })
            .min_by_key(|series| self.series.series_order(series.id()).unwrap_or(usize::MAX))
            .map(|series| series.id());
        if let Some(series_id) = left_default_source {
            left.push(Some(series_id));
        }

        for scale in self.price_scales.scales() {
            let Some(series_id) = self
                .price_scales
                .series_for_scale(scale.id())
                .min_by_key(|series_id| self.series.series_order(*series_id).unwrap_or(usize::MAX))
            else {
                continue;
            };
            match scale.side() {
                PriceScaleSide::Left => left.push(Some(series_id)),
                PriceScaleSide::Right => right.push(Some(series_id)),
                PriceScaleSide::Overlay => {}
            }
        }

        (left, right)
    }

    /// Returns the lowest-order default-scale series for one pane and visible side.
    pub(crate) fn default_price_axis_series_for_pane(
        &self,
        pane_id: PaneId,
        side: PriceScaleSide,
    ) -> Option<SeriesId> {
        if !self.panes.contains(pane_id) || side == PriceScaleSide::Overlay {
            return None;
        }
        self.series
            .iter()
            .filter(|series| {
                self.pane_for_series(series.id()) == pane_id
                    && self.price_scales.scale_for_series(series.id()).is_none()
                    && self.default_scale_side_for_series(series.id()) == side
            })
            .min_by_key(|series| self.series.series_order(series.id()).unwrap_or(usize::MAX))
            .map(|series| series.id())
    }

    /// Returns the series targets for each visible price-axis column in one pane.
    pub fn price_axis_series_targets_for_pane(
        &self,
        pane_id: PaneId,
    ) -> Option<PriceAxisSeriesTargets> {
        if !self.panes.contains(pane_id) {
            return None;
        }
        let mut left = Vec::new();
        let mut right = vec![None];
        if let Some(series_id) =
            self.default_price_axis_series_for_pane(pane_id, PriceScaleSide::Left)
        {
            left.push(Some(series_id));
        }
        for scale in self.price_scales.scales() {
            let Some(series_id) = self
                .price_scales
                .series_for_scale(scale.id())
                .filter(|series_id| self.pane_for_series(*series_id) == pane_id)
                .min_by_key(|series_id| self.series.series_order(*series_id).unwrap_or(usize::MAX))
            else {
                continue;
            };
            match scale.side() {
                PriceScaleSide::Left => left.push(Some(series_id)),
                PriceScaleSide::Right => right.push(Some(series_id)),
                PriceScaleSide::Overlay => {}
            }
        }
        Some((left, right))
    }

    /// Resolves a visible price-axis column hit to the series that owns its scale.
    ///
    /// The default axis source follows the same lowest-series-order rule used by scene
    /// composition. Explicit left/right scale columns resolve to a series assigned to that
    /// scale. Overlay scales have no visible axis column and are never returned.
    pub fn resolve_price_axis_target(&self, hit: PriceAxisHit) -> Option<PriceAxisTarget> {
        let pane_id = hit.pane_id();
        let side = hit.side();
        if !self.panes.contains(pane_id) || side == PriceScaleSide::Overlay {
            return None;
        }
        let (left_targets, right_targets) = self.price_axis_series_targets_for_pane(pane_id)?;
        let targets = match side {
            PriceScaleSide::Left => &left_targets,
            PriceScaleSide::Right => &right_targets,
            PriceScaleSide::Overlay => return None,
        };
        let target = *targets.get(hit.axis_index())?;
        let series_id = match target {
            Some(series_id) => series_id,
            None => self.default_price_axis_series_for_pane(pane_id, side)?,
        };
        self.series.series(series_id)?;
        Some(PriceAxisTarget {
            pane_id,
            side,
            axis_index: hit.axis_index(),
            series_id,
        })
    }

    /// Returns the maximum number of left and right axis columns required by any pane.
    pub fn price_axis_counts_for_panes(&self) -> (usize, usize) {
        self.panes.panes().iter().fold((0, 0), |counts, pane| {
            let (left, right) = self.price_axis_series_targets_for_pane(pane.id()).unwrap();
            (counts.0.max(left.len()), counts.1.max(right.len()))
        })
    }

    /// Returns the number of reserved left and right price-axis columns.
    pub fn price_axis_counts(&self) -> (usize, usize) {
        self.price_axis_counts_for_panes()
    }

    pub(crate) fn price_scales(&self) -> &PriceScaleCollection {
        &self.price_scales
    }

    /// Returns the chart-wide horizontal viewport.
    pub fn horizontal_viewport(&self) -> &HorizontalViewport {
        &self.horizontal_viewport
    }

    /// Returns mutable access to the chart-wide horizontal viewport.
    pub fn horizontal_viewport_mut(&mut self) -> &mut HorizontalViewport {
        &mut self.horizontal_viewport
    }

    /// Returns the legacy default right-side vertical viewport.
    pub fn vertical_viewport(&self) -> &VerticalViewport {
        &self.vertical_viewport
    }

    /// Returns mutable access to the legacy default right-side vertical viewport.
    pub fn vertical_viewport_mut(&mut self) -> &mut VerticalViewport {
        &mut self.vertical_viewport
    }

    /// Returns the candle value policy used by price autoscaling.
    pub fn candlestick_autoscale_mode(&self) -> CandlestickAutoscaleMode {
        self.candlestick_autoscale_mode
    }

    /// Sets whether candle autoscaling uses high/low values or closing prices.
    pub fn set_candlestick_autoscale_mode(&mut self, mode: CandlestickAutoscaleMode) {
        self.candlestick_autoscale_mode = mode;
    }

    /// Returns the configured multiplicative zoom step.
    pub fn zoom_step(&self) -> f64 {
        self.zoom_step
    }

    /// Sets the multiplicative zoom step and reports whether the value was accepted.
    pub fn set_zoom_step(&mut self, value: f64) -> bool {
        if !value.is_finite() || !(0.01..=0.50).contains(&value) {
            return false;
        }
        self.zoom_step = value;
        true
    }

    /// Returns the current horizontal zoom factor.
    pub fn zoom_x(&self) -> f64 {
        self.horizontal_viewport.bar_spacing() / crate::horizontal_viewport::DEFAULT_BAR_SPACING
    }
    /// Returns the current default vertical zoom factor.
    pub fn zoom_y(&self) -> f64 {
        self.vertical_viewport.zoom()
    }
    /// Returns the horizontal right offset in bar-spacing units.
    pub fn right_offset(&self) -> f64 {
        self.horizontal_viewport.right_offset()
    }
    /// Returns the default right-side vertical offset.
    pub fn offset_y(&self) -> f64 {
        self.vertical_viewport.offset()
    }
    /// Returns the current horizontal spacing between logical bars.
    pub fn candle_spacing(&self) -> f64 {
        self.horizontal_viewport.bar_spacing()
    }
    /// Returns whether automatic scaling is enabled on the default right-side viewport.
    pub fn price_scale_auto(&self) -> bool {
        self.vertical_viewport.is_auto_scaled()
    }
    /// Returns whether the default right-side viewport is locked.
    pub fn price_scale_locked(&self) -> bool {
        self.vertical_viewport.is_locked()
    }
    /// Returns whether the default right-side viewport is inverted.
    pub fn price_scale_inverted(&self) -> bool {
        self.vertical_viewport.is_inverted()
    }
    /// Enables or disables automatic scaling on the default right-side viewport.
    pub fn set_price_scale_auto(&mut self, enabled: bool) {
        self.vertical_viewport.set_auto_scale(enabled);
        if enabled {
            let (top, bottom) = self.vertical_viewport.margins();
            let _ = self.vertical_viewport.set_margins(top, bottom);
        }
    }
    /// Locks or unlocks vertical navigation on the default right-side viewport.
    pub fn set_price_scale_locked(&mut self, locked: bool) {
        self.vertical_viewport.set_locked(locked);
    }
    /// Sets inversion on the default right-side viewport.
    pub fn set_price_scale_inverted(&mut self, inverted: bool) {
        self.vertical_viewport.set_inverted(inverted);
    }
    /// Sets horizontal and default vertical zoom factors.
    pub fn set_zoom(&mut self, x: f64, y: f64) {
        self.set_zoom_x(x);
        self.set_zoom_y(y);
    }
    /// Sets the horizontal zoom factor and reports whether the value was accepted.
    pub fn set_zoom_x(&mut self, value: f64) -> bool {
        if !value.is_finite() || value <= 0.0 {
            return false;
        }
        self.horizontal_viewport
            .set_bar_spacing(crate::horizontal_viewport::DEFAULT_BAR_SPACING * value)
    }
    /// Sets the default vertical zoom factor and reports whether the value was accepted.
    pub fn set_zoom_y(&mut self, value: f64) -> bool {
        self.vertical_viewport.set_zoom_preserving_auto_scale(value)
    }
    /// Sets the horizontal right offset and reports whether the value was accepted.
    pub fn set_right_offset(&mut self, value: f64) -> bool {
        self.horizontal_viewport.set_right_offset(value)
    }
    /// Sets the default vertical offset and reports whether the value was accepted.
    pub fn set_offset_y(&mut self, value: f64) -> bool {
        self.vertical_viewport
            .set_offset_preserving_auto_scale(value)
    }
    /// Clamps horizontal and vertical panning to the available candle bounds.
    pub fn clamp_pan_to_candles(
        &mut self,
        last_logical_index: Option<usize>,
        screen_width: f64,
    ) -> bool {
        self.horizontal_viewport
            .clamp_pan_to_data(last_logical_index, screen_width, 0.05)
    }
    /// Clamps the horizontal zoom to the available candle count and plot width.
    pub fn clamp_zoom_to_candles(&mut self, candle_count: usize, screen_width: f64) -> bool {
        if candle_count == 0 || !screen_width.is_finite() || screen_width <= 0.0 {
            return false;
        }
        self.horizontal_viewport
            .set_bar_spacing(self.horizontal_viewport.bar_spacing())
    }
    #[expect(clippy::too_many_arguments)]
    /// Applies anchored zoom using normalized horizontal and vertical pointer coordinates.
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
    /// Pans the chart horizontally and vertically by pixel deltas.
    pub fn pan_by_chart_pixels(&mut self, dx: f64, dy: f64, screen_height: f64) -> (bool, bool) {
        (
            self.horizontal_viewport.pan_by_pixels(dx),
            self.vertical_viewport.pan_by_pixels(dy, screen_height),
        )
    }
    /// Applies anchored zoom at a chart-space point.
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

    /// Pans the chart by pixel deltas.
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

    /// Centers the horizontal viewport on a logical time index.
    pub fn center_on_logical(
        &mut self,
        logical_index: f64,
        last_logical_index: Option<usize>,
        screen_width: f64,
    ) -> bool {
        self.horizontal_viewport
            .center_on_logical(logical_index, last_logical_index, screen_width)
    }

    /// Fits a logical time range into the horizontal viewport.
    pub fn fit_logical_range(
        &mut self,
        range: crate::logical_range::LogicalRange,
        last_logical_index: Option<usize>,
        screen_width: f64,
    ) -> bool {
        self.horizontal_viewport
            .fit_logical_range(range, last_logical_index, screen_width)
    }

    /// Fits all logical data points into the horizontal viewport.
    pub fn fit_content(&mut self, logical_count: usize, screen_width: f64) -> bool {
        self.horizontal_viewport
            .fit_content(logical_count, screen_width)
    }

    /// Resets the horizontal and all default and overlay vertical viewports.
    pub fn reset_viewports(&mut self) {
        self.horizontal_viewport.reset();
        self.vertical_viewport.reset();
        self.left_vertical_viewport.reset();
        for viewport in self.overlay_vertical_viewports.values_mut() {
            viewport.reset();
        }
        for pane in self.pane_vertical_viewports.values_mut() {
            pane.left.reset();
            pane.right.reset();
            for viewport in pane.overlays.values_mut() {
                viewport.reset();
            }
        }
    }

    /// Resizes the horizontal viewport while applying the configured range-preservation policy.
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
    use crate::price_format::PriceFormatKind;
    use crate::price_scale::PriceScale;
    use crate::series::CandlestickSeries;

    #[test]
    fn pane_viewports_are_independent_for_default_and_overlay_scales() {
        let mut model = ChartModel::new();
        let pane_id = PaneId::new(9_301);
        let primary_series = SeriesId::new(9_302);
        let secondary_series = SeriesId::new(9_303);
        let overlay_id = PriceScaleId::new(9_304);
        model
            .add_series(CandlestickSeries::new(primary_series))
            .unwrap();
        model
            .add_series(CandlestickSeries::new(secondary_series))
            .unwrap();
        model.add_pane(pane_id, 1.0).unwrap();
        model
            .assign_series_to_pane(secondary_series, pane_id)
            .unwrap();

        assert!(
            model
                .pane_vertical_viewport_mut(pane_id, PriceScaleSide::Right)
                .unwrap()
                .set_reference(40.0, 80.0)
        );
        assert_eq!(
            model
                .vertical_viewport_for_series(secondary_series)
                .reference(),
            (40.0, 80.0)
        );
        assert_eq!(
            model
                .vertical_viewport_for_series(primary_series)
                .reference(),
            (1.0, 0.0)
        );

        model.add_price_scale(PriceScale::new(overlay_id)).unwrap();
        model
            .assign_series_to_scale(secondary_series, overlay_id)
            .unwrap();
        assert!(
            model
                .pane_overlay_vertical_viewport_mut(pane_id, overlay_id)
                .unwrap()
                .set_reference(20.0, 10.0)
        );
        assert_eq!(
            model
                .vertical_viewport_for_series(secondary_series)
                .reference(),
            (20.0, 10.0)
        );
        assert_eq!(
            model
                .overlay_vertical_viewport(overlay_id)
                .unwrap()
                .reference(),
            (1.0, 0.0)
        );
        assert_eq!(
            model
                .pane_overlay_vertical_viewport(PaneId::PRIMARY, overlay_id)
                .unwrap()
                .reference(),
            (1.0, 0.0)
        );
    }

    #[test]
    fn pane_viewports_follow_pane_and_price_scale_lifecycle() {
        let mut model = ChartModel::new();
        let pane_id = PaneId::new(9_311);
        let scale_id = PriceScaleId::new(9_312);
        model.add_pane(pane_id, 2.0).unwrap();
        model.add_price_scale(PriceScale::new(scale_id)).unwrap();
        assert!(
            model
                .pane_overlay_vertical_viewport(pane_id, scale_id)
                .is_some()
        );
        assert!(model.remove_price_scale(scale_id).unwrap().is_some());
        assert!(
            model
                .pane_overlay_vertical_viewport(pane_id, scale_id)
                .is_none()
        );
        assert!(model.remove_pane(pane_id).unwrap().is_some());
        assert!(
            model
                .pane_vertical_viewport(pane_id, PriceScaleSide::Right)
                .is_none()
        );
    }

    #[test]
    fn chart_model_owns_pane_assignments_for_all_series_kinds_and_cleans_them_on_removal() {
        let candle_id = SeriesId::new(9_101);
        let histogram_id = SeriesId::new(9_102);
        let pane_id = PaneId::new(9_103);
        let mut model = ChartModel::new();
        model.add_series(CandlestickSeries::new(candle_id)).unwrap();
        model
            .add_histogram_series(HistogramSeries::new(histogram_id))
            .unwrap();
        model.add_pane(pane_id, 2.0).unwrap();

        assert_eq!(model.pane_for_series(candle_id), PaneId::PRIMARY);
        assert_eq!(
            model.assign_series_to_pane(candle_id, pane_id),
            Ok(PaneId::PRIMARY)
        );
        assert_eq!(
            model.assign_series_to_pane(histogram_id, pane_id),
            Ok(PaneId::PRIMARY)
        );
        assert_eq!(model.pane_for_series(candle_id), pane_id);
        assert_eq!(model.pane_for_series(histogram_id), pane_id);
        assert_eq!(
            model.remove_pane(pane_id),
            Err(ChartModelError::Pane(
                PaneCollectionError::PaneHasAssignedSeries(pane_id)
            ))
        );

        assert!(model.remove_series(candle_id).is_some());
        assert!(model.remove_series(histogram_id).is_some());
        assert_eq!(model.remove_pane(pane_id).unwrap().unwrap().id(), pane_id);
        assert_eq!(model.panes().len(), 1);
    }

    #[test]
    fn price_axis_targets_are_scoped_to_their_assigned_pane() {
        let mut model = ChartModel::new();
        let primary_id = SeriesId::new(9_321);
        let secondary_id = SeriesId::new(9_322);
        let pane_id = PaneId::new(9_323);
        let overlay_id = PriceScaleId::new(9_324);
        model
            .add_series(CandlestickSeries::new(primary_id))
            .unwrap();
        model
            .add_series(CandlestickSeries::new(secondary_id))
            .unwrap();
        model.add_pane(pane_id, 1.0).unwrap();
        model.assign_series_to_pane(secondary_id, pane_id).unwrap();
        model
            .assign_series_to_default_scale(primary_id, PriceScaleSide::Left)
            .unwrap();
        let mut overlay = PriceScale::new(overlay_id);
        overlay.set_side(PriceScaleSide::Right);
        model.add_price_scale(overlay).unwrap();
        model
            .assign_series_to_scale(secondary_id, overlay_id)
            .unwrap();

        let (primary_left, primary_right) = model
            .price_axis_series_targets_for_pane(PaneId::PRIMARY)
            .unwrap();
        let (secondary_left, secondary_right) =
            model.price_axis_series_targets_for_pane(pane_id).unwrap();
        assert_eq!(primary_left, vec![Some(primary_id)]);
        assert_eq!(primary_right, vec![None]);
        assert!(secondary_left.is_empty());
        assert_eq!(secondary_right, vec![None, Some(secondary_id)]);
        assert_eq!(model.price_axis_counts_for_panes(), (1, 2));
        assert!(
            model
                .price_axis_series_targets_for_pane(PaneId::new(99_999))
                .is_none()
        );
    }

    #[test]
    fn chart_model_rejects_unknown_series_and_unknown_panes_for_assignment() {
        let mut model = ChartModel::new();
        let series_id = SeriesId::new(9_201);
        let pane_id = PaneId::new(9_202);
        model.add_series(CandlestickSeries::new(series_id)).unwrap();
        assert_eq!(
            model.assign_series_to_pane(series_id, pane_id),
            Err(ChartModelError::Pane(PaneCollectionError::UnknownPaneId(
                pane_id
            ))),
        );
        assert_eq!(
            model.assign_series_to_pane(SeriesId::new(99_999), PaneId::PRIMARY),
            Err(ChartModelError::UnknownSeriesId(SeriesId::new(99_999))),
        );
        assert_eq!(model.pane_for_series(series_id), PaneId::PRIMARY);
    }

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
    fn unassigned_series_share_the_default_scale_formatter_source() {
        let first_id = SeriesId::new(1);
        let second_id = SeriesId::new(2);
        let mut first = CandlestickSeries::new(first_id);
        first.set_price_format(
            PriceFormat::new(
                crate::price_format::PriceFormatKind::Price,
                Some(3),
                0.001,
                None,
            )
            .unwrap(),
        );
        let mut second = CandlestickSeries::new(second_id);
        second.set_price_format(
            PriceFormat::new(
                crate::price_format::PriceFormatKind::Price,
                Some(5),
                0.00001,
                None,
            )
            .unwrap(),
        );
        let mut model = ChartModel::new();
        model.add_series(first).unwrap();
        model.add_series(second).unwrap();

        assert_eq!(
            model.resolved_price_format_source(second_id),
            Some(first_id)
        );
        assert_eq!(
            model
                .resolved_price_format(second_id)
                .unwrap()
                .resolved_precision(),
            3
        );
    }

    #[test]
    fn histogram_series_participates_in_default_scale_formatter_selection() {
        let histogram_id = SeriesId::new(1);
        let candle_id = SeriesId::new(2);
        let mut histogram = HistogramSeries::new(histogram_id);
        histogram.set_price_format(
            PriceFormat::new(
                crate::price_format::PriceFormatKind::Volume,
                Some(0),
                1.0,
                None,
            )
            .unwrap(),
        );
        let mut candle = CandlestickSeries::new(candle_id);
        candle.set_price_format(
            PriceFormat::new(
                crate::price_format::PriceFormatKind::Price,
                Some(5),
                0.00001,
                None,
            )
            .unwrap(),
        );
        let mut model = ChartModel::new();
        model.add_histogram_series(histogram).unwrap();
        model.add_series(candle).unwrap();

        assert_eq!(
            model.resolved_price_format_source(candle_id),
            Some(histogram_id)
        );
        assert_eq!(
            model.resolved_price_format(candle_id).unwrap().kind(),
            crate::price_format::PriceFormatKind::Volume
        );
    }

    #[test]
    fn overlay_scales_resolve_formatters_independently() {
        let first_overlay = PriceScaleId::new(10);
        let second_overlay = PriceScaleId::new(20);
        let first_source = SeriesId::new(1);
        let first_companion = SeriesId::new(2);
        let second_source = SeriesId::new(3);
        let second_companion = SeriesId::new(4);
        let mut first_scale = PriceScale::new(first_overlay);
        first_scale.set_side(crate::price_scale::PriceScaleSide::Overlay);
        let mut second_scale = PriceScale::new(second_overlay);
        second_scale.set_side(crate::price_scale::PriceScaleSide::Overlay);
        let mut model = ChartModel::new();
        for id in [
            first_source,
            first_companion,
            second_source,
            second_companion,
        ] {
            model.add_series(CandlestickSeries::new(id)).unwrap();
        }
        model.add_price_scale(first_scale).unwrap();
        model.add_price_scale(second_scale).unwrap();
        model
            .assign_series_to_scale(first_source, first_overlay)
            .unwrap();
        model
            .assign_series_to_scale(first_companion, first_overlay)
            .unwrap();
        model
            .assign_series_to_scale(second_source, second_overlay)
            .unwrap();
        model
            .assign_series_to_scale(second_companion, second_overlay)
            .unwrap();

        assert_eq!(
            model.resolved_price_format_source(first_companion),
            Some(first_source)
        );
        assert_eq!(
            model.resolved_price_format_source(second_companion),
            Some(second_source)
        );
        assert_eq!(
            model.resolved_price_format_source(first_source),
            Some(first_source)
        );
    }

    #[test]
    fn moving_series_between_scales_recomputes_each_scale_formatter_source() {
        let first_id = SeriesId::new(1);
        let second_id = SeriesId::new(2);
        let first_scale = PriceScaleId::new(10);
        let second_scale = PriceScaleId::new(20);
        let mut model = ChartModel::new();
        model.add_series(CandlestickSeries::new(first_id)).unwrap();
        model.add_series(CandlestickSeries::new(second_id)).unwrap();
        model.add_price_scale(PriceScale::new(first_scale)).unwrap();
        model
            .add_price_scale(PriceScale::new(second_scale))
            .unwrap();
        model.assign_series_to_scale(first_id, first_scale).unwrap();
        model
            .assign_series_to_scale(second_id, second_scale)
            .unwrap();

        model
            .assign_series_to_scale(second_id, first_scale)
            .unwrap();
        assert_eq!(
            model.resolved_price_format_source(second_id),
            Some(first_id)
        );
        model
            .assign_series_to_scale(first_id, second_scale)
            .unwrap();
        assert_eq!(
            model.resolved_price_format_source(second_id),
            Some(second_id)
        );
        assert_eq!(model.resolved_price_format_source(first_id), Some(first_id));
    }

    #[test]
    fn changing_source_price_format_is_visible_without_rebuilding_the_model() {
        let source_id = SeriesId::new(1);
        let companion_id = SeriesId::new(2);
        let mut model = ChartModel::new();
        model.add_series(CandlestickSeries::new(source_id)).unwrap();
        model
            .add_series(CandlestickSeries::new(companion_id))
            .unwrap();

        model
            .set_series_price_format(
                source_id,
                PriceFormat::new(
                    crate::price_format::PriceFormatKind::Price,
                    Some(6),
                    0.000001,
                    Some(1_000_000.0),
                )
                .unwrap(),
            )
            .unwrap();

        let format = model.resolved_price_format(companion_id).unwrap();
        assert_eq!(format.resolved_precision(), 6);
        assert_eq!(format.resolved_base(), 1_000_000.0);
        assert_eq!(format.resolved_min_move(), 0.000001);
    }

    #[test]
    fn formatter_source_uses_lowest_z_order_instead_of_insertion_identity() {
        let first_id = SeriesId::new(1);
        let second_id = SeriesId::new(2);
        let mut model = ChartModel::new();
        model.add_series(CandlestickSeries::new(first_id)).unwrap();
        model.add_series(CandlestickSeries::new(second_id)).unwrap();

        assert_eq!(
            model.resolved_price_format_source(second_id),
            Some(first_id)
        );
        assert!(model.set_series_z_order(second_id, 0));
        assert_eq!(model.series_z_order(second_id), Some(0));
        assert_eq!(model.series_z_order(first_id), Some(1));
        assert_eq!(
            model.resolved_price_format_source(first_id),
            Some(second_id)
        );
    }

    #[test]
    fn formatter_source_order_is_recomputed_after_series_removal_and_reordering() {
        let first_id = SeriesId::new(1);
        let second_id = SeriesId::new(2);
        let third_id = SeriesId::new(3);
        let mut model = ChartModel::new();
        model.add_series(CandlestickSeries::new(first_id)).unwrap();
        model.add_series(CandlestickSeries::new(second_id)).unwrap();
        model.add_series(CandlestickSeries::new(third_id)).unwrap();

        assert!(model.set_series_z_order(third_id, 1));
        assert_eq!(
            model.resolved_price_format_source(second_id),
            Some(first_id)
        );
        assert!(model.set_series_z_order(second_id, 0));
        assert_eq!(
            model.resolved_price_format_source(third_id),
            Some(second_id)
        );
        assert!(model.remove_series(second_id).is_some());
        assert_eq!(model.resolved_price_format_source(third_id), Some(first_id));
        assert_eq!(model.series_z_order(third_id), Some(1));
    }

    #[test]
    fn setting_unknown_series_z_order_is_a_noop() {
        let mut model = ChartModel::new();
        assert!(!model.set_series_z_order(SeriesId::new(99), 0));
        assert_eq!(model.series_z_order(SeriesId::new(99)), None);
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

    #[test]
    fn default_left_and_right_scales_have_independent_viewports_and_formatter_sources() {
        let mut model = ChartModel::new();
        let mut left = CandlestickSeries::new(SeriesId::new(301));
        left.set_price_format(
            PriceFormat::new(PriceFormatKind::Volume, Some(0), 1.0, None).unwrap(),
        );
        let right = CandlestickSeries::new(SeriesId::new(302));
        let left_later = CandlestickSeries::new(SeriesId::new(303));
        model.add_series(left).unwrap();
        model.add_series(right).unwrap();
        model.add_series(left_later).unwrap();
        model
            .assign_series_to_default_scale(SeriesId::new(301), PriceScaleSide::Left)
            .unwrap();
        model
            .assign_series_to_default_scale(SeriesId::new(303), PriceScaleSide::Left)
            .unwrap();

        assert_eq!(
            model.default_scale_side_for_series(SeriesId::new(302)),
            PriceScaleSide::Right
        );
        assert_eq!(
            model.resolved_price_format_source(SeriesId::new(303)),
            Some(SeriesId::new(301))
        );
        assert_eq!(
            model.resolved_price_format_source(SeriesId::new(302)),
            Some(SeriesId::new(302))
        );
        assert!(model.left_vertical_viewport_mut().set_reference(20.0, 10.0));
        assert!(model.vertical_viewport_mut().set_reference(200.0, 100.0));
        assert_eq!(
            model
                .vertical_viewport_for_series(SeriesId::new(301))
                .reference(),
            (20.0, 10.0)
        );
        assert_eq!(
            model
                .vertical_viewport_for_series(SeriesId::new(302))
                .reference(),
            (200.0, 100.0)
        );
    }

    #[test]
    fn price_scale_navigation_targets_only_the_selected_series_scale() {
        let mut model = ChartModel::new();
        let left_id = SeriesId::new(601);
        let right_id = SeriesId::new(602);
        let overlay_id = SeriesId::new(603);
        let overlay_scale = PriceScaleId::new(9603);
        for id in [left_id, right_id, overlay_id] {
            model.add_series(CandlestickSeries::new(id)).unwrap();
        }
        model
            .assign_series_to_default_scale(left_id, PriceScaleSide::Left)
            .unwrap();
        model
            .add_price_scale(PriceScale::new(overlay_scale))
            .unwrap();
        model
            .assign_series_to_scale(overlay_id, overlay_scale)
            .unwrap();

        let right_before = *model.right_vertical_viewport();
        let overlay_before = *model.overlay_vertical_viewport(overlay_scale).unwrap();
        assert!(model.zoom_series_price_scale_to_at(left_id, 2.0, 0.5));
        assert_ne!(
            model.left_vertical_viewport().zoom(),
            VerticalViewport::default().zoom()
        );
        assert_eq!(model.right_vertical_viewport(), &right_before);
        assert_eq!(
            model.overlay_vertical_viewport(overlay_scale).unwrap(),
            &overlay_before
        );

        assert!(model.pan_series_price_scale(overlay_id, 12.0, 400.0));
        assert_eq!(model.right_vertical_viewport(), &right_before);
        assert_ne!(
            model.overlay_vertical_viewport(overlay_scale).unwrap(),
            &overlay_before
        );
    }

    #[test]
    fn price_axis_counts_include_active_default_and_explicit_scales_only() {
        let mut model = ChartModel::new();
        let candle_id = SeriesId::new(1);
        let histogram_id = SeriesId::new(2);
        let left_scale = PriceScaleId::new(10);
        let right_scale = PriceScaleId::new(11);
        let overlay_scale = PriceScaleId::new(12);
        model.add_series(CandlestickSeries::new(candle_id)).unwrap();
        model
            .add_histogram_series(HistogramSeries::new(histogram_id))
            .unwrap();
        model
            .assign_series_to_default_scale(candle_id, PriceScaleSide::Left)
            .unwrap();
        let mut left = PriceScale::new(left_scale);
        left.set_side(PriceScaleSide::Left);
        model.add_price_scale(left).unwrap();
        model.add_price_scale(PriceScale::new(right_scale)).unwrap();
        let mut overlay = PriceScale::new(overlay_scale);
        overlay.set_side(PriceScaleSide::Overlay);
        model.add_price_scale(overlay).unwrap();
        model
            .assign_series_to_scale(histogram_id, left_scale)
            .unwrap();

        assert_eq!(model.price_axis_counts(), (2, 1));
        assert_eq!(
            model.price_axis_series_targets(),
            (vec![Some(candle_id), Some(histogram_id)], vec![None])
        );

        model.unassign_series_from_scale(histogram_id);
        model
            .assign_series_to_scale(histogram_id, right_scale)
            .unwrap();
        assert_eq!(model.price_axis_counts(), (1, 2));
        assert_eq!(
            model.price_axis_series_targets(),
            (vec![Some(candle_id)], vec![None, Some(histogram_id)])
        );

        model.unassign_series_from_scale(histogram_id);
        model
            .assign_series_to_scale(histogram_id, overlay_scale)
            .unwrap();
        assert_eq!(model.price_axis_counts(), (1, 1));
        assert_eq!(
            model.price_axis_series_targets(),
            (vec![Some(candle_id)], vec![None])
        );
    }

    #[test]
    fn overlay_scales_own_independent_vertical_viewports_and_lifecycle() {
        let mut model = ChartModel::new();
        let first_series = SeriesId::new(501);
        let second_series = SeriesId::new(502);
        let first_scale = PriceScaleId::new(9501);
        let second_scale = PriceScaleId::new(9502);
        model
            .add_series(CandlestickSeries::new(first_series))
            .unwrap();
        model
            .add_series(CandlestickSeries::new(second_series))
            .unwrap();
        model.add_price_scale(PriceScale::new(first_scale)).unwrap();
        model
            .add_price_scale(PriceScale::new(second_scale))
            .unwrap();
        model
            .assign_series_to_scale(first_series, first_scale)
            .unwrap();
        model
            .assign_series_to_scale(second_series, second_scale)
            .unwrap();

        assert!(
            model
                .overlay_vertical_viewport_mut(first_scale)
                .unwrap()
                .set_reference(20.0, 10.0)
        );
        assert!(
            model
                .overlay_vertical_viewport_mut(second_scale)
                .unwrap()
                .set_reference(200.0, 100.0)
        );
        assert_eq!(
            model.vertical_viewport_for_series(first_series).reference(),
            (20.0, 10.0)
        );
        assert_eq!(
            model
                .vertical_viewport_for_series(second_series)
                .reference(),
            (200.0, 100.0)
        );

        assert!(model.remove_series(first_series).is_some());
        assert!(model.remove_price_scale(first_scale).unwrap().is_some());
        assert_eq!(model.overlay_vertical_viewport(first_scale), None);
        assert_eq!(
            model
                .overlay_vertical_viewport(second_scale)
                .unwrap()
                .reference(),
            (200.0, 100.0)
        );
    }

    #[test]
    fn assigning_overlay_scale_clears_default_side_and_overlay_cannot_be_default() {
        let mut model = ChartModel::new();
        let series_id = SeriesId::new(401);
        model.add_series(CandlestickSeries::new(series_id)).unwrap();
        model
            .assign_series_to_default_scale(series_id, PriceScaleSide::Left)
            .unwrap();
        assert_eq!(
            model.assign_series_to_default_scale(series_id, PriceScaleSide::Overlay),
            Err(ChartModelError::InvalidDefaultPriceScaleSide(
                PriceScaleSide::Overlay
            ))
        );
        let scale_id = PriceScaleId::new(9001);
        model.add_price_scale(PriceScale::new(scale_id)).unwrap();
        model.assign_series_to_scale(series_id, scale_id).unwrap();
        assert_eq!(
            model.default_scale_side_for_series(series_id),
            PriceScaleSide::Right
        );
        assert_eq!(
            model.price_scales().scale_for_series(series_id),
            Some(scale_id)
        );
    }
}

#[cfg(test)]
mod price_axis_target_tests {
    use super::*;
    use crate::layout::ChartLayout;
    use crate::price_scale::PriceScale;

    fn add_series(model: &mut ChartModel, id: u64) -> SeriesId {
        let series_id = SeriesId::new(id);
        model.add_series(CandlestickSeries::new(series_id)).unwrap();
        series_id
    }

    fn add_scale(model: &mut ChartModel, id: u64, side: PriceScaleSide) {
        let mut scale = PriceScale::new(PriceScaleId::new(id));
        scale.set_side(side);
        model.add_price_scale(scale).unwrap();
    }

    #[test]
    fn price_axis_hits_resolve_default_and_explicit_targets_per_pane() {
        let secondary_id = PaneId::new(41);
        let mut model = ChartModel::new();
        model.add_pane(secondary_id, 1.0).unwrap();

        let primary_right = add_series(&mut model, 1001);
        let primary_left = add_series(&mut model, 1002);
        let primary_explicit_right = add_series(&mut model, 1003);
        let primary_right_front = add_series(&mut model, 1004);
        let primary_explicit_left = add_series(&mut model, 1005);
        assert!(model.set_series_z_order(primary_right_front, 0));

        let secondary_right = add_series(&mut model, 2001);
        let secondary_left = add_series(&mut model, 2002);
        let secondary_explicit_right = add_series(&mut model, 2003);
        let secondary_overlay = add_series(&mut model, 2004);
        let secondary_explicit_left = add_series(&mut model, 2005);
        for series_id in [
            secondary_right,
            secondary_left,
            secondary_explicit_right,
            secondary_overlay,
            secondary_explicit_left,
        ] {
            model
                .assign_series_to_pane(series_id, secondary_id)
                .unwrap();
        }

        model
            .assign_series_to_default_scale(primary_left, PriceScaleSide::Left)
            .unwrap();
        model
            .assign_series_to_default_scale(secondary_left, PriceScaleSide::Left)
            .unwrap();

        add_scale(&mut model, 7001, PriceScaleSide::Right);
        model
            .assign_series_to_scale(primary_explicit_right, PriceScaleId::new(7001))
            .unwrap();
        add_scale(&mut model, 7002, PriceScaleSide::Left);
        model
            .assign_series_to_scale(primary_explicit_left, PriceScaleId::new(7002))
            .unwrap();
        add_scale(&mut model, 7003, PriceScaleSide::Right);
        model
            .assign_series_to_scale(secondary_explicit_right, PriceScaleId::new(7003))
            .unwrap();
        add_scale(&mut model, 7004, PriceScaleSide::Left);
        model
            .assign_series_to_scale(secondary_explicit_left, PriceScaleId::new(7004))
            .unwrap();
        add_scale(&mut model, 7005, PriceScaleSide::Overlay);
        model
            .assign_series_to_scale(secondary_overlay, PriceScaleId::new(7005))
            .unwrap();

        let (left_count, right_count) = model.price_axis_counts_for_panes();
        assert_eq!((left_count, right_count), (2, 2));
        let layout = ChartLayout::compute_with_panes_and_price_axis_counts(
            1_600.0,
            900.0,
            left_count,
            right_count,
            model.panes().panes(),
        );
        assert!(layout.is_valid());

        let primary_rect = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let secondary_rect = layout.pane_rect(secondary_id).unwrap();
        let left_default = layout.left_price_axis(0).unwrap();
        let left_explicit = layout.left_price_axis(1).unwrap();
        let right_default = layout.right_price_axis(0).unwrap();
        let right_explicit = layout.right_price_axis(1).unwrap();

        let hit_at = |rect: crate::layout::Rect, y: f64| {
            layout
                .price_axis_hit(rect.left + rect.width() / 2.0, y)
                .unwrap()
        };

        let primary_left_hit = hit_at(left_default, primary_rect.top + 10.0);
        let primary_left_target = model.resolve_price_axis_target(primary_left_hit).unwrap();
        assert_eq!(primary_left_target.pane_id(), PaneId::PRIMARY);
        assert_eq!(primary_left_target.side(), PriceScaleSide::Left);
        assert_eq!(primary_left_target.axis_index(), 0);
        assert_eq!(primary_left_target.series_id(), primary_left);

        let primary_explicit_left_hit = hit_at(left_explicit, primary_rect.top + 10.0);
        assert_eq!(
            model
                .resolve_price_axis_target(primary_explicit_left_hit)
                .unwrap()
                .series_id(),
            primary_explicit_left
        );

        let primary_right_hit = hit_at(right_default, primary_rect.top + 10.0);
        let primary_right_target = model.resolve_price_axis_target(primary_right_hit).unwrap();
        assert_eq!(primary_right_target.series_id(), primary_right_front);
        assert_ne!(primary_right_target.series_id(), primary_right);

        let primary_explicit_right_hit = hit_at(right_explicit, primary_rect.top + 10.0);
        assert_eq!(
            model
                .resolve_price_axis_target(primary_explicit_right_hit)
                .unwrap()
                .series_id(),
            primary_explicit_right
        );

        let secondary_left_hit = hit_at(left_default, secondary_rect.top + 10.0);
        assert_eq!(
            model
                .resolve_price_axis_target(secondary_left_hit)
                .unwrap()
                .series_id(),
            secondary_left
        );
        let secondary_explicit_left_hit = hit_at(left_explicit, secondary_rect.top + 10.0);
        assert_eq!(
            model
                .resolve_price_axis_target(secondary_explicit_left_hit)
                .unwrap()
                .series_id(),
            secondary_explicit_left
        );

        let secondary_right_hit = hit_at(right_default, secondary_rect.top + 10.0);
        assert_eq!(
            model
                .resolve_price_axis_target(secondary_right_hit)
                .unwrap()
                .series_id(),
            secondary_right
        );
        let secondary_explicit_right_hit = hit_at(right_explicit, secondary_rect.top + 10.0);
        assert_eq!(
            model
                .resolve_price_axis_target(secondary_explicit_right_hit)
                .unwrap()
                .series_id(),
            secondary_explicit_right
        );

        let (left_targets, right_targets) = model
            .price_axis_series_targets_for_pane(secondary_id)
            .unwrap();
        assert!(
            !left_targets
                .iter()
                .flatten()
                .any(|id| *id == secondary_overlay)
        );
        assert!(
            !right_targets
                .iter()
                .flatten()
                .any(|id| *id == secondary_overlay)
        );
    }

    #[test]
    fn price_axis_target_returns_none_for_empty_default_axis_and_unknown_pane() {
        let model = ChartModel::new();
        let layout = ChartLayout::compute(1_200.0, 800.0);
        let right = layout.right_price_axis(0).unwrap();
        let hit = layout
            .price_axis_hit(right.left + right.width() / 2.0, layout.plot.top + 10.0)
            .unwrap();
        assert!(model.resolve_price_axis_target(hit).is_none());

        let unknown_pane_id = PaneId::new(999);
        let mut panes = PaneCollection::new();
        panes.add_pane(unknown_pane_id, 1.0).unwrap();
        let unknown_layout = ChartLayout::compute_with_panes_and_price_axis_counts(
            1_200.0,
            800.0,
            0,
            1,
            panes.panes(),
        );
        let unknown_right = unknown_layout.right_price_axis(0).unwrap();
        let unknown_hit = unknown_layout
            .price_axis_hit(
                unknown_right.left + unknown_right.width() / 2.0,
                unknown_layout.plot.top + 10.0,
            )
            .unwrap();
        assert!(model.resolve_price_axis_target(unknown_hit).is_none());
    }
}
