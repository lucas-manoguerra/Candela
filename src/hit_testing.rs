//! Renderer-neutral hit-test contexts, results, and chart object selection.

use crate::coordinates::{DataPoint, ScreenPoint};
use crate::layout::{ChartLayout, Rect};
use crate::pane::PaneId;
use crate::scene::ChartViewportSnapshot;

#[derive(Debug, Clone, Copy)]
/// Input coordinates and chart geometry required to resolve a pointer hit.
#[allow(missing_docs)]
pub struct HitTestContext<'a> {
    pub viewport: &'a ChartViewportSnapshot,
    pub layout: &'a ChartLayout,
    pub screen_x: f64,
    pub screen_y: f64,
    pub candle_count: usize,
}

impl<'a> HitTestContext<'a> {
    /// Creates a hit-test context for one pointer position.
    pub fn new(
        viewport: &'a ChartViewportSnapshot,
        layout: &'a ChartLayout,
        screen_x: f64,
        screen_y: f64,
        candle_count: usize,
    ) -> Self {
        Self {
            viewport,
            layout,
            screen_x,
            screen_y,
            candle_count,
        }
    }

    /// Creates a hit-test context scoped to a registered pane.
    ///
    /// The returned context uses the pane rectangle for vertical containment and coordinate
    /// mapping. Horizontal logical-time mapping remains shared across all panes. Returns `None`
    /// when the layout is invalid, the pane is not present, or its rectangle is invalid.
    pub fn new_for_pane(
        viewport: &'a ChartViewportSnapshot,
        layout: &'a ChartLayout,
        pane_id: PaneId,
        screen_x: f64,
        screen_y: f64,
        candle_count: usize,
    ) -> Option<PaneHitTestContext<'a>> {
        if !layout.is_valid() {
            return None;
        }
        let plot_rect = layout.pane_rect(pane_id)?;
        if !plot_rect.is_valid() {
            return None;
        }
        Some(PaneHitTestContext {
            context: Self::new(viewport, layout, screen_x, screen_y, candle_count),
            pane_id,
            plot_rect,
        })
    }

    /// Returns whether the pointer lies inside the chart's plot rectangle.
    pub fn is_inside_plot(&self) -> bool {
        self.is_inside_rect(self.layout.plot)
    }

    /// Returns whether the pointer lies inside the dedicated volume panel.
    pub fn is_inside_volume_panel(&self) -> bool {
        self.is_inside_rect(self.layout.volume_panel)
    }

    /// Converts the pointer position into a logical index and normalized volume value.
    ///
    /// The volume value is mapped linearly from zero at the panel bottom to `max_volume`
    /// at its top. Returns `None` for invalid scales, empty time scales, or pointers outside
    /// the volume panel.
    pub fn cursor_to_volume(&self, max_volume: f64) -> Option<DataPoint> {
        let panel = self.layout.volume_panel;
        if !max_volume.is_finite()
            || max_volume <= 0.0
            || self.candle_count == 0
            || !self.is_inside_volume_panel()
        {
            return None;
        }
        let index = self
            .viewport
            .screen_to_logical(
                self.screen_x - panel.left,
                self.candle_count.checked_sub(1),
                panel.width(),
            )
            .round()
            .clamp(0.0, self.candle_count as f64 - 1.0);
        let value = (panel.bottom - self.screen_y) / panel.height() * max_volume;
        Some(DataPoint {
            index,
            price: value,
        })
    }

    /// Converts the pointer position into a logical index and market price.
    pub fn cursor_to_data(&self) -> Option<DataPoint> {
        self.cursor_to_data_in_rect(self.layout.plot)
    }

    fn is_inside_rect(&self, plot: Rect) -> bool {
        self.layout.is_valid()
            && plot.is_valid()
            && self.screen_x >= plot.left
            && self.screen_x <= plot.right
            && self.screen_y >= plot.top
            && self.screen_y <= plot.bottom
    }

    fn cursor_to_data_in_rect(&self, plot: Rect) -> Option<DataPoint> {
        self.cursor_to_data_in_rect_for_pane(plot, PaneId::PRIMARY)
    }

    fn cursor_to_data_in_rect_for_pane(&self, plot: Rect, pane_id: PaneId) -> Option<DataPoint> {
        if self.candle_count == 0 || !self.is_inside_rect(plot) {
            return None;
        }
        let rel_x = self.screen_x - plot.left;
        let rel_y = self.screen_y - plot.top;
        let index = self
            .viewport
            .screen_to_logical(rel_x, self.candle_count.checked_sub(1), plot.width())
            .round();
        let pane_viewport = self.viewport.vertical_viewport_for_pane(pane_id);
        let price = pane_viewport.coordinate_to_value(rel_y, 0.0, plot.height())?;
        Some(DataPoint {
            index: index.clamp(0.0, self.candle_count as f64 - 1.0),
            price,
        })
    }
    fn cursor_to_data_in_rect_for_series(
        &self,
        plot: Rect,
        pane_id: PaneId,
        series_id: crate::series::SeriesId,
    ) -> Option<DataPoint> {
        if self.candle_count == 0 || !self.is_inside_rect(plot) {
            return None;
        }
        let rel_x = self.screen_x - plot.left;
        let rel_y = self.screen_y - plot.top;
        let index = self
            .viewport
            .screen_to_logical(rel_x, self.candle_count.checked_sub(1), plot.width())
            .round();
        let series_viewport = self
            .viewport
            .vertical_viewport_for_series(series_id, pane_id);
        let price = series_viewport.coordinate_to_value(rel_y, 0.0, plot.height())?;
        Some(DataPoint {
            index: index.clamp(0.0, self.candle_count as f64 - 1.0),
            price,
        })
    }

    /// Converts the pointer through the viewport assigned to a series in the pane under it.
    pub fn cursor_to_data_for_series(
        &self,
        series_id: crate::series::SeriesId,
    ) -> Option<DataPoint> {
        let pane_id = self.layout.pane_id_at_y(self.screen_y)?;
        let plot = self.layout.pane_rect(pane_id)?;
        self.cursor_to_data_in_rect_for_series(plot, pane_id, series_id)
    }
}

/// Hit-test context whose bounds and vertical mapping are scoped to one pane.
///
/// This separate type keeps the public field layout of [`HitTestContext`] unchanged for callers
/// that construct the legacy context directly.
#[derive(Debug, Clone, Copy)]
pub struct PaneHitTestContext<'a> {
    context: HitTestContext<'a>,
    pane_id: PaneId,
    plot_rect: Rect,
}

impl PaneHitTestContext<'_> {
    /// Returns the pane whose geometry scopes this context.
    pub fn pane_id(&self) -> PaneId {
        self.pane_id
    }

    /// Returns the underlying legacy context for screen-space hit-test implementations.
    ///
    /// Pane-aware hit-test implementations should prefer this context's local geometry and
    /// coordinate conversion methods when resolving data-space positions.
    pub fn hit_test_context(&self) -> &HitTestContext<'_> {
        &self.context
    }

    /// Returns the plot rectangle used to clip pane-scoped hit geometry.
    pub fn plot_rect(&self) -> Rect {
        self.plot_rect
    }

    /// Returns whether the pointer lies inside the selected pane's plot rectangle.
    pub fn is_inside_plot(&self) -> bool {
        self.context.is_inside_rect(self.plot_rect)
    }

    /// Converts the pointer position using the selected pane's local geometry.
    pub fn cursor_to_data(&self) -> Option<DataPoint> {
        self.context
            .cursor_to_data_in_rect_for_pane(self.plot_rect, self.pane_id)
    }
    /// Converts the pointer using the viewport assigned to a series in this pane.
    pub fn cursor_to_data_for_series(
        &self,
        series_id: crate::series::SeriesId,
    ) -> Option<DataPoint> {
        self.context
            .cursor_to_data_in_rect_for_series(self.plot_rect, self.pane_id, series_id)
    }
}

#[derive(Debug, Clone, PartialEq)]
/// Semantic category of the chart object selected by hit testing.
#[allow(missing_docs)]
pub enum HitKind {
    Candle {
        index: usize,
    },
    Series {
        series_id: HitSeriesId,
    },
    Drawing {
        drawing_id: HitDrawingId,
    },
    Marker {
        marker_id: HitMarkerId,
    },
    SeriesMarker {
        series_id: crate::series::SeriesId,
        marker_id: Option<String>,
        collection_index: usize,
        timestamp_ms: i64,
        logical_index: usize,
    },
    PriceLine {
        price: f64,
    },
    Crosshair {
        axis: HitAxis,
    },
    AxisLabel {
        axis: HitAxis,
        label: String,
    },
    Overlay {
        overlay_id: HitOverlayId,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Stable identity assigned to a hit-testable series object.
pub struct HitSeriesId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Stable identity assigned to a drawing object.
pub struct HitDrawingId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Stable identity assigned to a marker object.
pub struct HitMarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Stable identity assigned to an overlay object.
pub struct HitOverlayId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Axis category that can receive a pointer hit.
/// Axis category that can receive a pointer hit.
#[allow(missing_docs)]
pub enum HitAxis {
    Price,
    Time,
}

#[derive(Debug, Clone)]
/// Resolved chart object together with its screen and data coordinates.
#[allow(missing_docs)]
pub struct HitResult {
    pub kind: HitKind,
    pub screen_point: ScreenPoint,
    pub data_point: DataPoint,
    pub distance: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_result_preserves_chart_coordinates_and_data() {
        let result = HitResult {
            kind: HitKind::Candle { index: 5 },
            screen_point: ScreenPoint { x: 100.0, y: 200.0 },
            data_point: DataPoint {
                index: 5.0,
                price: 50250.0,
            },
            distance: 0.0,
        };

        assert_eq!(result.distance, 0.0);
        assert_eq!(result.screen_point, ScreenPoint { x: 100.0, y: 200.0 });
        assert_eq!(
            result.data_point,
            DataPoint {
                index: 5.0,
                price: 50250.0
            }
        );
    }
}

#[cfg(test)]
mod context_tests {
    use super::*;
    use crate::horizontal_viewport::HorizontalViewport;
    use crate::vertical_viewport::VerticalViewport;

    fn make_viewport() -> ChartViewportSnapshot {
        let horizontal = HorizontalViewport::new();
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(49_950.0, 50_050.0);
        ChartViewportSnapshot::new(horizontal, vertical)
    }

    fn make_layout() -> ChartLayout {
        ChartLayout::compute(1_920.0, 1_080.0)
    }

    #[test]
    fn hit_context_keeps_its_legacy_public_field_layout() {
        let viewport = make_viewport();
        let layout = make_layout();
        let context = HitTestContext {
            viewport: &viewport,
            layout: &layout,
            screen_x: layout.plot.left + layout.plot.width() / 2.0,
            screen_y: layout.plot.top + layout.plot.height() / 2.0,
            candle_count: 10,
        };

        assert!(context.is_inside_plot());
        assert!(context.cursor_to_data().is_some());
    }

    #[test]
    fn hit_context_identifies_plot_bounds() {
        let viewport = make_viewport();
        let layout = make_layout();
        let context = HitTestContext::new(
            &viewport,
            &layout,
            layout.plot.left + layout.plot.width() / 2.0,
            layout.plot.top + layout.plot.height() / 2.0,
            100,
        );
        assert!(context.is_inside_plot());
    }

    #[test]
    fn hit_context_rejects_points_outside_plot() {
        let viewport = make_viewport();
        let layout = make_layout();
        let context = HitTestContext::new(&viewport, &layout, -10.0, 500.0, 100);
        assert!(!context.is_inside_plot());
        assert!(context.cursor_to_data().is_none());
    }

    #[test]
    fn hit_context_maps_plot_center_to_data() {
        let viewport = make_viewport();
        let layout = make_layout();
        let context = HitTestContext::new(
            &viewport,
            &layout,
            layout.plot.left + layout.plot.width() / 2.0,
            layout.plot.top + layout.plot.height() / 2.0,
            100,
        );
        let point = context.cursor_to_data().expect("valid cursor maps to data");
        assert!(point.index.is_finite());
        assert!((point.price - 50_000.0).abs() < 1.0);
    }

    #[test]
    fn hit_context_without_candles_has_no_data_point() {
        let viewport = make_viewport();
        let layout = make_layout();
        let context = HitTestContext::new(
            &viewport,
            &layout,
            layout.plot.left + layout.plot.width() / 2.0,
            layout.plot.top + layout.plot.height() / 2.0,
            0,
        );
        assert!(context.cursor_to_data().is_none());
    }

    fn make_pane_layout() -> ChartLayout {
        use crate::pane::PaneCollection;

        let mut panes = PaneCollection::new();
        panes.add_pane(PaneId::new(7), 1.0).unwrap();
        ChartLayout::compute_with_panes(1_920.0, 1_080.0, panes.panes())
    }

    fn make_centered_viewport(center: f64) -> ChartViewportSnapshot {
        let horizontal = HorizontalViewport::new();
        let mut vertical = VerticalViewport::new();
        assert!(vertical.set_reference(100.0, center));
        ChartViewportSnapshot::new(horizontal, vertical)
    }

    #[test]
    fn pane_context_restricts_hits_to_the_selected_pane() {
        let layout = make_pane_layout();
        let primary = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let secondary_id = PaneId::new(7);
        let secondary = layout.pane_rect(secondary_id).unwrap();
        let viewport = make_viewport();

        let context = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            secondary_id,
            secondary.left + secondary.width() / 2.0,
            secondary.top + secondary.height() / 2.0,
            100,
        )
        .unwrap();

        assert!(context.is_inside_plot());
        assert!(
            !HitTestContext::new_for_pane(
                &viewport,
                &layout,
                secondary_id,
                secondary.left + secondary.width() / 2.0,
                primary.top + primary.height() / 2.0,
                100,
            )
            .unwrap()
            .is_inside_plot()
        );
    }

    #[test]
    fn pane_context_maps_vertical_midpoint_with_pane_local_geometry() {
        let layout = make_pane_layout();
        let pane_id = PaneId::new(7);
        let pane = layout.pane_rect(pane_id).unwrap();
        let viewport = make_centered_viewport(75_000.0);
        let context = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            pane_id,
            pane.left + pane.width() / 2.0,
            pane.top + pane.height() / 2.0,
            100,
        )
        .unwrap();

        let point = context
            .cursor_to_data()
            .expect("pane midpoint maps to data");
        assert!((point.price - 75_000.0).abs() < 1.0);
    }

    #[test]
    fn pane_context_keeps_horizontal_logical_mapping_shared() {
        let layout = make_pane_layout();
        let primary = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let secondary = layout.pane_rect(PaneId::new(7)).unwrap();
        let primary_viewport = make_centered_viewport(50_000.0);
        let secondary_viewport = make_centered_viewport(75_000.0);
        let x = layout.plot.left + layout.plot.width() * 0.4;

        let primary_point = HitTestContext::new_for_pane(
            &primary_viewport,
            &layout,
            PaneId::PRIMARY,
            x,
            primary.top + primary.height() / 2.0,
            100,
        )
        .unwrap()
        .cursor_to_data()
        .unwrap();
        let secondary_point = HitTestContext::new_for_pane(
            &secondary_viewport,
            &layout,
            PaneId::new(7),
            x,
            secondary.top + secondary.height() / 2.0,
            100,
        )
        .unwrap()
        .cursor_to_data()
        .unwrap();

        assert_eq!(primary_point.index, secondary_point.index);
        assert_ne!(primary_point.price, secondary_point.price);
    }

    #[test]
    fn pane_context_rejects_unknown_panes_and_invalid_layouts() {
        let layout = make_pane_layout();
        let viewport = make_viewport();
        assert!(
            HitTestContext::new_for_pane(&viewport, &layout, PaneId::new(999), 100.0, 100.0, 100,)
                .is_none()
        );

        let invalid_layout = ChartLayout::empty();
        assert!(
            HitTestContext::new_for_pane(
                &viewport,
                &invalid_layout,
                PaneId::PRIMARY,
                100.0,
                100.0,
                100,
            )
            .is_none()
        );
    }
}

pub mod hit_tester;
pub mod r#trait;
pub use hit_tester::{
    CandleHitTest, CandleRenderHitTest, CrosshairLabelRenderHitTest, HistogramRenderHitTest,
    HitTesterResult, PriceAxisMarkerRenderHitTest, PriceLineRenderHitTest,
    SceneCrosshairLabelHitTestCandidates, SceneCrosshairLineHitTestCandidates,
    SceneHitTestCandidates, ScenePriceAxisMarkerHitTestCandidates, ScenePriceLineHitTestCandidates,
    SceneSeriesMarkerHitTestCandidates, SceneVolumeHitTestCandidates, SeriesMarkerRenderHitTest,
    VolumeRenderHitTest, hit_test_all, hit_test_all_in_pane, hit_test_all_volume_objects,
    hit_test_objects, hit_test_objects_in_pane, hit_test_volume_objects,
};
pub use r#trait::HitTestable;

/// Associates a hit-testable object with the pane that owns its screen-space geometry.
///
/// Pane-aware hit testing only considers objects assigned to the selected pane. This prevents
/// hit tolerances from selecting objects belonging to an adjacent pane.
#[derive(Debug, Clone)]
pub struct PaneHitTestObject<T> {
    pane_id: PaneId,
    object: T,
}

impl<T> PaneHitTestObject<T> {
    /// Creates a pane-owned hit-test object.
    pub fn new(pane_id: PaneId, object: T) -> Self {
        Self { pane_id, object }
    }

    /// Returns the pane that owns this object.
    pub fn pane_id(&self) -> PaneId {
        self.pane_id
    }

    /// Returns the wrapped hit-test object.
    pub fn object(&self) -> &T {
        &self.object
    }

    /// Returns the wrapped hit-test object mutably.
    pub fn object_mut(&mut self) -> &mut T {
        &mut self.object
    }

    /// Consumes the wrapper and returns the hit-test object.
    pub fn into_object(self) -> T {
        self.object
    }
}
