//! Renderer-neutral hit-test contexts, results, and chart object selection.

use crate::coordinates::{DataPoint, ScreenPoint};
use crate::layout::ChartLayout;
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

    /// Returns whether the pointer lies inside the plot rectangle.
    pub fn is_inside_plot(&self) -> bool {
        if !self.layout.is_valid() || !self.layout.plot.is_valid() {
            return false;
        }
        let plot = self.layout.plot;
        self.screen_x >= plot.left
            && self.screen_x <= plot.right
            && self.screen_y >= plot.top
            && self.screen_y <= plot.bottom
    }

    /// Converts the pointer position into a logical index and market price.
    pub fn cursor_to_data(&self) -> Option<DataPoint> {
        if self.candle_count == 0 || !self.is_inside_plot() {
            return None;
        }
        let plot = self.layout.plot;
        let rel_x = self.screen_x - plot.left;
        let rel_y = self.screen_y - plot.top;
        let index = self
            .viewport
            .screen_to_logical(rel_x, self.candle_count.checked_sub(1), plot.width())
            .round();
        let scale_value = self
            .viewport
            .price_at_coordinate(rel_y, 0.0, plot.height())?;
        let price = self.viewport.scale_value_to_price(scale_value)?;
        Some(DataPoint {
            index: index.clamp(0.0, self.candle_count as f64 - 1.0),
            price,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
/// Semantic category of the chart object selected by hit testing.
#[allow(missing_docs)]
pub enum HitKind {
    Candle { index: usize },
    Series { series_id: HitSeriesId },
    Drawing { drawing_id: HitDrawingId },
    Marker { marker_id: HitMarkerId },
    PriceLine { price: f64 },
    AxisLabel { axis: HitAxis, label: String },
    Overlay { overlay_id: HitOverlayId },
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
}

pub mod hit_tester;
pub mod r#trait;
pub use hit_tester::{CandleHitTest, HitTesterResult, hit_test_all, hit_test_objects};
pub use r#trait::HitTestable;
