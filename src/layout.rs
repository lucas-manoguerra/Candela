//! Chart plot, axis, volume, and time-axis layout geometry.

use crate::pane::{Pane, PaneId};
use crate::price_scale::PriceScaleSide;

#[derive(Debug, Clone, Copy, PartialEq)]
/// Axis-aligned rectangle with edges expressed in screen pixels.
#[allow(missing_docs)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Rect {
    /// Creates a rectangle from its left, top, right, and bottom edges.
    pub fn new(left: f64, top: f64, right: f64, bottom: f64) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Returns the rectangle width in screen pixels.
    pub fn width(self) -> f64 {
        self.right - self.left
    }

    /// Returns the rectangle height in screen pixels.
    pub fn height(self) -> f64 {
        self.bottom - self.top
    }

    /// Returns whether all edges are finite and the rectangle has non-negative dimensions.
    pub fn is_valid(self) -> bool {
        self.left.is_finite()
            && self.top.is_finite()
            && self.right.is_finite()
            && self.bottom.is_finite()
            && self.right > self.left
            && self.bottom > self.top
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Layout rectangle and stable index for an additional chart pane.
#[allow(missing_docs)]
pub struct PaneRect {
    /// Stable identity of the pane represented by this rectangle.
    pub pane_id: PaneId,
    /// Zero-based position in the ordered pane collection.
    pub index: usize,
    /// Screen-space rectangle allocated to the pane.
    pub rect: Rect,
}

/// Visible price-axis column identified by a pointer hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriceAxisHit {
    pane_id: PaneId,
    side: PriceScaleSide,
    axis_index: usize,
}

impl PriceAxisHit {
    /// Returns the pane containing the pointer's vertical coordinate.
    pub fn pane_id(self) -> PaneId {
        self.pane_id
    }

    /// Returns whether the hit is on a left or right visible price axis.
    pub fn side(self) -> PriceScaleSide {
        self.side
    }

    /// Returns the zero-based price-axis column index on the selected side.
    pub fn axis_index(self) -> usize {
        self.axis_index
    }
}

#[derive(Debug, Clone)]
/// Complete chart geometry, including plot, axes, volume panel, and additional panes.
#[allow(missing_docs)]
pub struct ChartLayout {
    pub full: Rect,
    pub plot: Rect,
    pub price_axis_left: Rect,
    pub price_axis_right: Rect,
    pub left_price_axes: Vec<Rect>,
    pub right_price_axes: Vec<Rect>,
    pub time_axis: Rect,
    pub volume_panel: Rect,
    pub additional_panes: Vec<PaneRect>,
}

impl ChartLayout {
    /// Computes chart geometry and allocates the plot vertically across registered panes.
    ///
    /// The primary pane remains represented by [`Self::plot`]. Additional panes are exposed
    /// through [`Self::additional_panes`] in the same order as `panes`. The plot rectangle
    /// remains the bounding rectangle of the complete pane stack so existing axis, volume,
    /// time-axis, and single-pane consumers retain their established geometry.
    ///
    /// Returns an empty layout when no panes are supplied, a pane has an invalid weight, or
    /// the available plot height cannot provide at least 16 pixels to every pane.
    pub fn compute_with_panes(full_width: f64, full_height: f64, panes: &[Pane]) -> Self {
        Self::compute_with_panes_and_price_axis_counts(full_width, full_height, 0, 1, panes)
    }

    /// Computes weighted pane rectangles while reserving the requested price-axis columns.
    pub fn compute_with_panes_and_price_axis_counts(
        full_width: f64,
        full_height: f64,
        left_axis_count: usize,
        right_axis_count: usize,
        panes: &[Pane],
    ) -> Self {
        if panes.is_empty()
            || panes
                .iter()
                .any(|pane| !pane.height_weight().is_finite() || pane.height_weight() <= 0.0)
        {
            return Self::empty();
        }

        let mut layout = Self::compute_with_price_axis_counts(
            full_width,
            full_height,
            left_axis_count,
            right_axis_count,
        );
        if !layout.is_valid() {
            return layout;
        }

        let minimum_pane_height = 16.0;
        let total_height = layout.plot.height();
        if total_height < minimum_pane_height * panes.len() as f64 {
            return Self::empty();
        }

        let total_weight: f64 = panes.iter().map(|pane| pane.height_weight()).sum();
        if !total_weight.is_finite() || total_weight <= 0.0 {
            return Self::empty();
        }

        let mut top = layout.plot.top;
        let mut additional_panes = Vec::with_capacity(panes.len().saturating_sub(1));
        for (index, pane) in panes.iter().enumerate() {
            let bottom = if index + 1 == panes.len() {
                layout.plot.bottom
            } else {
                top + total_height * pane.height_weight() / total_weight
            };
            let rect = Rect::new(layout.plot.left, top, layout.plot.right, bottom);
            if rect.height() < minimum_pane_height || !rect.is_valid() {
                return Self::empty();
            }
            if index > 0 {
                additional_panes.push(PaneRect {
                    pane_id: pane.id(),
                    index,
                    rect,
                });
            }
            top = bottom;
        }

        layout.additional_panes = additional_panes;
        layout
    }

    /// Computes the default chart layout with one right-side price axis.
    pub fn compute(full_width: f64, full_height: f64) -> Self {
        Self::compute_with_left_price_axis(full_width, full_height, false)
    }

    /// Computes chart layout with an optional left-side price axis.
    pub fn compute_with_left_price_axis(
        full_width: f64,
        full_height: f64,
        show_left_price_axis: bool,
    ) -> Self {
        Self::compute_with_price_axis_counts(
            full_width,
            full_height,
            usize::from(show_left_price_axis),
            1,
        )
    }

    /// Computes chart layout while reserving the requested number of left and right price axes.
    pub fn compute_with_price_axis_counts(
        full_width: f64,
        full_height: f64,
        left_axis_count: usize,
        right_axis_count: usize,
    ) -> Self {
        if !full_width.is_finite()
            || !full_height.is_finite()
            || full_width <= 0.0
            || full_height <= 0.0
        {
            return Self::empty();
        }

        let full = Rect::new(0.0, 0.0, full_width, full_height);

        let left_gutter = (full_width * 0.012).clamp(8.0, 16.0).min(full_width * 0.12);
        let price_axis_width = (full_width * 0.09).clamp(56.0, 96.0).min(full_width * 0.35);
        let title_height = (full_height * 0.02).clamp(4.0, 12.0);
        let minimum_plot_height = 16.0;
        let minimum_time_axis_height = 12.0;
        let minimum_volume_panel_height = 18.0;
        let mut time_axis_height = (full_height * 0.075).clamp(12.0, 40.0);
        let mut volume_panel_height = (full_height * 0.14).clamp(18.0, 72.0);

        let available_for_bottom = full_height - title_height - minimum_plot_height;
        let minimum_bottom = minimum_time_axis_height + minimum_volume_panel_height;
        if available_for_bottom < minimum_bottom {
            return Self::empty();
        }

        let distributable = available_for_bottom - minimum_bottom;
        let desired_extra = (time_axis_height - minimum_time_axis_height)
            + (volume_panel_height - minimum_volume_panel_height);
        if desired_extra > distributable {
            let factor = distributable / desired_extra;
            time_axis_height =
                minimum_time_axis_height + (time_axis_height - minimum_time_axis_height) * factor;
            volume_panel_height = minimum_volume_panel_height
                + (volume_panel_height - minimum_volume_panel_height) * factor;
        }

        let left_axis_width = price_axis_width * left_axis_count as f64;
        let right_axis_width = price_axis_width * right_axis_count.max(1) as f64;
        let plot_left = left_gutter + left_axis_width;
        let plot_right = full_width - right_axis_width;
        let plot_top = title_height;
        let plot_bottom = full_height - time_axis_height - volume_panel_height;

        let plot = Rect::new(plot_left, plot_top, plot_right, plot_bottom);
        if plot.width() < 24.0 || plot.height() < 16.0 {
            return Self::empty();
        }

        let price_axis_left = Rect::new(0.0, plot_top, plot_left, plot_bottom);
        let price_axis_right = Rect::new(plot_right, plot_top, full_width, plot_bottom);
        let left_price_axes = (0..left_axis_count)
            .map(|index| {
                let right = plot_left - index as f64 * price_axis_width;
                Rect::new(right - price_axis_width, plot_top, right, plot_bottom)
            })
            .collect();
        let right_price_axes = (0..right_axis_count.max(1))
            .map(|index| {
                let left = plot_right + index as f64 * price_axis_width;
                Rect::new(left, plot_top, left + price_axis_width, plot_bottom)
            })
            .collect();
        let volume_panel = Rect::new(
            plot_left,
            plot_bottom,
            plot_right,
            plot_bottom + volume_panel_height,
        );
        let time_axis = Rect::new(plot_left, volume_panel.bottom, plot_right, full_height);

        Self {
            full,
            plot,
            price_axis_left,
            price_axis_right,
            left_price_axes,
            right_price_axes,
            time_axis,
            volume_panel,
            additional_panes: Vec::new(),
        }
    }

    /// Creates a zero-area layout with no reserved chart regions.
    pub fn empty() -> Self {
        let zero = Rect::new(0.0, 0.0, 0.0, 0.0);
        Self {
            full: zero,
            plot: zero,
            price_axis_left: zero,
            price_axis_right: zero,
            left_price_axes: Vec::new(),
            right_price_axes: Vec::new(),
            time_axis: zero,
            volume_panel: zero,
            additional_panes: Vec::new(),
        }
    }

    /// Returns whether all edges are finite and the rectangle has non-negative dimensions.
    pub fn is_valid(&self) -> bool {
        if !self.full.is_valid()
            || !self.plot.is_valid()
            || !self.price_axis_left.is_valid()
            || !self.price_axis_right.is_valid()
            || !self.volume_panel.is_valid()
            || !self.time_axis.is_valid()
            || self.plot.width() < 24.0
            || self.plot.height() < 16.0
            || self.volume_panel.height() < 18.0
            || self.time_axis.height() < 12.0
        {
            return false;
        }

        let within_full = |rect: Rect| {
            rect.left >= self.full.left
                && rect.top >= self.full.top
                && rect.right <= self.full.right
                && rect.bottom <= self.full.bottom
        };

        [
            self.plot,
            self.price_axis_left,
            self.price_axis_right,
            self.volume_panel,
            self.time_axis,
        ]
        .into_iter()
        .all(&within_full)
            && self.price_axis_left.left == self.full.left
            && self.price_axis_left.right == self.plot.left
            && self.price_axis_left.top == self.plot.top
            && self.price_axis_left.bottom == self.plot.bottom
            && self.price_axis_right.left == self.plot.right
            && self.price_axis_right.right == self.full.right
            && self.price_axis_right.top == self.plot.top
            && self.price_axis_right.bottom == self.plot.bottom
            && self.volume_panel.left == self.plot.left
            && self.volume_panel.right == self.plot.right
            && self.volume_panel.top == self.plot.bottom
            && self.time_axis.left == self.plot.left
            && self.time_axis.right == self.plot.right
            && self.time_axis.top == self.volume_panel.bottom
            && self.time_axis.bottom == self.full.bottom
            && self
                .left_price_axes
                .iter()
                .all(|rect| rect.is_valid() && within_full(*rect))
            && self
                .right_price_axes
                .iter()
                .all(|rect| rect.is_valid() && within_full(*rect))
            && self
                .left_price_axes
                .last()
                .is_none_or(|axis| axis.left >= self.full.left)
            && self
                .right_price_axes
                .last()
                .is_none_or(|axis| axis.right <= self.full.right)
            && self
                .additional_panes
                .iter()
                .enumerate()
                .all(|(offset, pane)| {
                    pane.index == offset + 1
                        && pane.rect.is_valid()
                        && within_full(pane.rect)
                        && pane.rect.left == self.plot.left
                        && pane.rect.right == self.plot.right
                        && pane.rect.top >= self.plot.top
                        && pane.rect.bottom <= self.plot.bottom
                        && if offset == 0 {
                            pane.rect.top > self.plot.top
                        } else {
                            pane.rect.top == self.additional_panes[offset - 1].rect.bottom
                        }
                })
            && self
                .additional_panes
                .last()
                .is_none_or(|pane| pane.rect.bottom == self.plot.bottom)
    }

    /// Resolves a pointer position on a visible left or right price-axis column.
    ///
    /// The pane is selected from the pointer's Y coordinate. Pane rectangles use half-open
    /// vertical intervals, so a pointer exactly on a separator belongs to the pane below it;
    /// the final pane also includes the plot's bottom edge. Axis columns use half-open X
    /// intervals. Non-finite coordinates, invalid layouts, and points outside a visible axis
    /// return `None`.
    pub fn price_axis_hit(&self, x: f64, y: f64) -> Option<PriceAxisHit> {
        if !self.is_valid() || !x.is_finite() || !y.is_finite() {
            return None;
        }
        let pane_id = self.pane_id_at_y(y)?;
        for (index, rect) in self.left_price_axes.iter().enumerate() {
            if x >= rect.left && x < rect.right {
                return Some(PriceAxisHit {
                    pane_id,
                    side: PriceScaleSide::Left,
                    axis_index: index,
                });
            }
        }
        for (index, rect) in self.right_price_axes.iter().enumerate() {
            if x >= rect.left && x < rect.right {
                return Some(PriceAxisHit {
                    pane_id,
                    side: PriceScaleSide::Right,
                    axis_index: index,
                });
            }
        }
        None
    }

    pub(crate) fn pane_id_at_y(&self, y: f64) -> Option<PaneId> {
        let pane_count = self.additional_panes.len() + 1;
        for index in 0..pane_count {
            let (pane_id, rect) = if index == 0 {
                (PaneId::PRIMARY, self.pane_rect(PaneId::PRIMARY)?)
            } else {
                let pane = self.additional_panes.get(index - 1)?;
                (pane.pane_id, pane.rect)
            };
            let is_last = index + 1 == pane_count;
            if y >= rect.top && (y < rect.bottom || is_last && y <= rect.bottom) {
                return Some(pane_id);
            }
        }
        None
    }

    /// Returns the left-side price-axis rectangle at the requested column index.
    pub fn left_price_axis(&self, index: usize) -> Option<Rect> {
        self.left_price_axes.get(index).copied()
    }

    /// Returns the right-side price-axis rectangle at the requested column index.
    pub fn right_price_axis(&self, index: usize) -> Option<Rect> {
        self.right_price_axes.get(index).copied()
    }

    /// Returns the screen-space rectangle allocated to a registered pane identity.
    pub fn pane_rect(&self, pane_id: PaneId) -> Option<Rect> {
        if pane_id == PaneId::PRIMARY {
            let bottom = self
                .additional_panes
                .first()
                .map_or(self.plot.bottom, |pane| pane.rect.top);
            return Some(Rect::new(
                self.plot.left,
                self.plot.top,
                self.plot.right,
                bottom,
            ));
        }
        self.additional_panes
            .iter()
            .find(|pane| pane.pane_id == pane_id)
            .map(|pane| pane.rect)
    }

    /// Returns the plot area width in screen pixels.
    pub fn plot_width(&self) -> f64 {
        self.plot.width()
    }

    /// Returns the plot area height in screen pixels.
    pub fn plot_height(&self) -> f64 {
        self.plot.height()
    }
}

impl Default for ChartLayout {
    fn default() -> Self {
        Self::empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_computes_valid_rects() {
        let layout = ChartLayout::compute(1920.0, 1080.0);
        assert!(layout.is_valid());
        assert_eq!(layout.full.width(), 1920.0);
        assert_eq!(layout.full.height(), 1080.0);
        assert!(layout.plot.width() > 0.0);
        assert!(layout.plot.height() > 0.0);
        assert!(layout.plot.left >= layout.full.left);
        assert!(layout.plot.right <= layout.full.right);
        assert!(layout.plot.top >= layout.full.top);
        assert!(layout.plot.bottom <= layout.full.bottom);
    }

    #[test]
    fn layout_empty_for_invalid_dimensions() {
        let layout = ChartLayout::compute(0.0, 1080.0);
        assert!(!layout.is_valid());
        assert_eq!(layout.plot.width(), 0.0);
        assert_eq!(layout.plot.height(), 0.0);
    }

    #[test]
    fn layout_negative_dimensions_are_empty() {
        let layout = ChartLayout::compute(-100.0, 1080.0);
        assert!(!layout.is_valid());
    }

    #[test]
    fn layout_non_finite_dimensions_are_empty() {
        let layout = ChartLayout::compute(f64::NAN, 1080.0);
        assert!(!layout.is_valid());
        let layout = ChartLayout::compute(1920.0, f64::INFINITY);
        assert!(!layout.is_valid());
    }

    #[test]
    fn optional_left_price_axis_reserves_independent_layout_space() {
        let without_left = ChartLayout::compute(1200.0, 700.0);
        let with_left = ChartLayout::compute_with_left_price_axis(1200.0, 700.0, true);

        assert!(without_left.is_valid());
        assert!(with_left.is_valid());
        assert!(with_left.price_axis_left.width() >= 56.0);
        assert!(with_left.plot.left > without_left.plot.left);
        assert_eq!(with_left.price_axis_right, without_left.price_axis_right);
        assert!(with_left.plot.width() < without_left.plot.width());
    }

    #[test]
    fn multiple_price_axes_reserve_independent_non_overlapping_columns() {
        let layout = ChartLayout::compute_with_price_axis_counts(1600.0, 900.0, 2, 3);

        assert!(layout.is_valid());
        assert_eq!(layout.left_price_axes.len(), 2);
        assert_eq!(layout.right_price_axes.len(), 3);
        assert!(layout.left_price_axes[0].right <= layout.plot.left);
        assert!(layout.left_price_axes[1].right <= layout.left_price_axes[0].left);
        assert_eq!(layout.left_price_axes[0].right, layout.plot.left);
        assert_eq!(layout.right_price_axes[0].left, layout.plot.right);
        assert!(layout.right_price_axes[0].right <= layout.right_price_axes[1].left);
        assert!(layout.right_price_axes[1].right <= layout.right_price_axes[2].left);
        assert_eq!(layout.right_price_axes[2].right, layout.full.right);
    }

    #[test]
    fn layout_keeps_one_default_right_axis_when_count_is_zero() {
        let layout = ChartLayout::compute_with_price_axis_counts(1000.0, 600.0, 0, 0);

        assert!(layout.is_valid());
        assert!(layout.left_price_axes.is_empty());
        assert_eq!(layout.right_price_axes.len(), 1);
        assert_eq!(layout.price_axis_right, layout.right_price_axes[0]);
    }

    #[test]
    fn price_scale_is_on_the_right_and_has_readable_width() {
        let layout = ChartLayout::compute(1024.0, 480.0);
        assert!(layout.is_valid());
        assert!(
            layout.plot.left < 20.0,
            "el margen izquierdo debe ser pequeño"
        );
        assert!(
            layout.price_axis_right.width() >= 64.0,
            "la escala derecha debe tener espacio para etiquetas"
        );
        assert!((layout.price_axis_right.right - layout.full.right).abs() < 1.0);
        assert!((layout.price_axis_right.left - layout.plot.right).abs() < 1.0);
    }

    #[test]
    fn compact_windows_reserve_less_width_for_the_price_axis() {
        let compact = ChartLayout::compute(360.0, 600.0);
        let desktop = ChartLayout::compute(800.0, 600.0);

        assert!(compact.is_valid());
        assert!(desktop.is_valid());
        assert_eq!(compact.price_axis_right.width(), 56.0);
        assert_eq!(desktop.price_axis_right.width(), 72.0);
        assert!(compact.plot.width() > 360.0 - 64.0 - 8.0);
    }

    #[test]
    fn volume_and_time_axis_have_separate_non_overlapping_regions() {
        let layout = ChartLayout::compute(1024.0, 480.0);
        assert!(layout.volume_panel.height() > 40.0);
        assert!(layout.time_axis.height() >= 24.0);
        assert!((layout.volume_panel.bottom - layout.time_axis.top).abs() < 1.0);
        assert!((layout.time_axis.bottom - layout.full.bottom).abs() < 1.0);
    }

    #[test]
    fn layout_remains_valid_in_a_small_window() {
        let layout = ChartLayout::compute(360.0, 180.0);
        assert!(layout.is_valid());
        assert!(layout.plot.width() >= 24.0);
        assert!(layout.plot.height() >= 16.0);
    }

    #[test]
    fn layout_regions_remain_aligned_across_responsive_dimensions() {
        let dimensions = [
            (360.0, 180.0),
            (480.0, 900.0),
            (800.0, 600.0),
            (1024.0, 300.0),
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2560.0, 1080.0),
        ];

        for (width, height) in dimensions {
            let layout = ChartLayout::compute(width, height);
            assert!(layout.is_valid(), "layout inválido para {width}x{height}");
            assert!(layout.plot.width() >= 24.0);
            assert!(layout.plot.height() >= 16.0);

            assert!((layout.plot.bottom - layout.volume_panel.top).abs() < 1.0);
            assert!((layout.volume_panel.bottom - layout.time_axis.top).abs() < 1.0);
            assert!((layout.plot.left - layout.volume_panel.left).abs() < 1.0);
            assert!((layout.plot.right - layout.volume_panel.right).abs() < 1.0);
            assert!((layout.time_axis.bottom - height).abs() < 1.0);

            for rect in [
                layout.plot,
                layout.price_axis_left,
                layout.price_axis_right,
                layout.volume_panel,
                layout.time_axis,
            ] {
                assert!(rect.left >= 0.0 && rect.top >= 0.0);
                assert!(rect.right <= width && rect.bottom <= height);
            }
        }
    }

    #[test]
    fn layout_rejects_windows_that_cannot_fit_minimum_regions() {
        let layout = ChartLayout::compute(360.0, 49.0);

        assert!(!layout.is_valid());
        assert_eq!(layout.plot.width(), 0.0);
    }

    #[test]
    fn layout_preserves_minimum_panel_heights_at_small_dimensions() {
        let layout = ChartLayout::compute(360.0, 54.0);

        assert!(layout.is_valid());
        assert!(layout.plot.height() >= 16.0);
        assert!(layout.volume_panel.height() >= 18.0);
        assert!(layout.time_axis.height() >= 12.0);
    }

    #[test]
    fn layout_validity_checks_every_required_region() {
        let mut layout = ChartLayout::compute(800.0, 600.0);
        layout.time_axis = Rect::new(8.0, 590.0, 792.0, 590.0);

        assert!(!layout.is_valid());
    }

    #[test]
    fn layout_validity_rejects_regions_outside_full_bounds() {
        let mut layout = ChartLayout::compute(800.0, 600.0);
        layout.price_axis_right.right += 1.0;

        assert!(!layout.is_valid());
    }

    #[test]
    fn pane_layout_allocates_weighted_rectangles_in_collection_order() {
        let mut panes = crate::pane::PaneCollection::new();
        panes.add_pane(PaneId::new(1), 1.0).unwrap();
        panes.add_pane(PaneId::new(2), 2.0).unwrap();
        panes.set_height_weight(PaneId::PRIMARY, 3.0).unwrap();

        let layout = ChartLayout::compute_with_panes(1200.0, 800.0, panes.panes());

        assert!(layout.is_valid());
        assert_eq!(layout.additional_panes.len(), 2);
        assert_eq!(layout.additional_panes[0].pane_id, PaneId::new(1));
        assert_eq!(layout.additional_panes[0].index, 1);
        assert_eq!(layout.additional_panes[1].pane_id, PaneId::new(2));
        assert_eq!(layout.additional_panes[1].index, 2);
        let first_height = layout.additional_panes[0].rect.top - layout.plot.top;
        let second_height = layout.additional_panes[0].rect.height();
        let third_height = layout.additional_panes[1].rect.height();
        assert!((first_height / second_height - 3.0).abs() < 1e-9);
        assert!((third_height / second_height - 2.0).abs() < 1e-9);
        assert!(layout.plot.top < layout.additional_panes[0].rect.top);
        assert_eq!(
            layout.additional_panes[0].rect.bottom,
            layout.additional_panes[1].rect.top
        );
        assert_eq!(
            layout.additional_panes[1].rect.bottom,
            layout.volume_panel.top
        );
    }

    #[test]
    fn pane_layout_reserves_axis_columns_before_weighted_allocation() {
        let mut panes = crate::pane::PaneCollection::new();
        panes.add_pane(PaneId::new(41), 1.0).unwrap();
        let layout = ChartLayout::compute_with_panes_and_price_axis_counts(
            1200.0,
            800.0,
            2,
            3,
            panes.panes(),
        );
        assert!(layout.is_valid());
        assert_eq!(layout.left_price_axes.len(), 2);
        assert_eq!(layout.right_price_axes.len(), 3);
        assert_eq!(
            layout.pane_rect(PaneId::PRIMARY).unwrap().left,
            layout.plot.left
        );
        assert_eq!(
            layout.pane_rect(PaneId::new(41)).unwrap().right,
            layout.plot.right
        );
    }

    #[test]
    fn pane_rect_resolves_primary_additional_and_unknown_identities() {
        let mut panes = crate::pane::PaneCollection::new();
        panes.add_pane(PaneId::new(31), 1.0).unwrap();
        let layout = ChartLayout::compute_with_panes(1200.0, 800.0, panes.panes());
        let primary = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let secondary = layout.pane_rect(PaneId::new(31)).unwrap();
        assert!(primary.height() > 0.0);
        assert!(secondary.height() > 0.0);
        assert_eq!(primary.bottom, secondary.top);
        assert_eq!(layout.pane_rect(PaneId::new(99)), None);
    }

    #[test]
    fn pane_layout_preserves_single_pane_geometry() {
        let panes = crate::pane::PaneCollection::new();
        let regular = ChartLayout::compute(1200.0, 800.0);
        let pane_layout = ChartLayout::compute_with_panes(1200.0, 800.0, panes.panes());

        assert!(pane_layout.is_valid());
        assert_eq!(pane_layout.plot, regular.plot);
        assert_eq!(pane_layout.volume_panel, regular.volume_panel);
        assert_eq!(pane_layout.time_axis, regular.time_axis);
        assert!(pane_layout.additional_panes.is_empty());
    }

    #[test]
    fn pane_layout_rejects_empty_or_insufficient_height_collections() {
        assert!(!ChartLayout::compute_with_panes(1200.0, 800.0, &[]).is_valid());

        let mut panes = crate::pane::PaneCollection::new();
        for id in 1..=20 {
            panes.add_pane(PaneId::new(id), 1.0).unwrap();
        }
        assert!(!ChartLayout::compute_with_panes(1200.0, 180.0, panes.panes()).is_valid());
    }

    #[test]
    fn pane_layout_validity_rejects_gaps_and_reordered_indices() {
        let mut panes = crate::pane::PaneCollection::new();
        panes.add_pane(PaneId::new(1), 1.0).unwrap();
        panes.add_pane(PaneId::new(2), 1.0).unwrap();
        let mut layout = ChartLayout::compute_with_panes(1200.0, 800.0, panes.panes());
        assert!(layout.is_valid());

        layout.additional_panes[1].index = 7;
        assert!(!layout.is_valid());
    }

    #[test]
    fn layout_empty_default() {
        let layout = ChartLayout::default();
        assert!(!layout.is_valid());
        assert_eq!(layout.plot.width(), 0.0);
    }
}

#[cfg(test)]
mod price_axis_hit_tests {
    use super::*;
    use crate::pane::PaneCollection;

    fn make_layout() -> ChartLayout {
        let mut panes = PaneCollection::new();
        panes.add_pane(PaneId::new(41), 1.0).unwrap();
        ChartLayout::compute_with_panes_and_price_axis_counts(1_600.0, 900.0, 2, 3, panes.panes())
    }

    #[test]
    fn price_axis_hit_resolves_left_and_right_columns_for_each_pane() {
        let layout = make_layout();
        let primary = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let secondary_id = PaneId::new(41);
        let secondary = layout.pane_rect(secondary_id).unwrap();
        let left_outer = layout.left_price_axis(1).unwrap();
        let right_outer = layout.right_price_axis(2).unwrap();

        let left_hit = layout
            .price_axis_hit(
                left_outer.left + left_outer.width() / 2.0,
                primary.top + primary.height() / 2.0,
            )
            .unwrap();
        assert_eq!(left_hit.pane_id(), PaneId::PRIMARY);
        assert_eq!(left_hit.side(), PriceScaleSide::Left);
        assert_eq!(left_hit.axis_index(), 1);

        let right_hit = layout
            .price_axis_hit(
                right_outer.left + right_outer.width() / 2.0,
                secondary.top + secondary.height() / 2.0,
            )
            .unwrap();
        assert_eq!(right_hit.pane_id(), secondary_id);
        assert_eq!(right_hit.side(), PriceScaleSide::Right);
        assert_eq!(right_hit.axis_index(), 2);
    }

    #[test]
    fn price_axis_hit_assigns_separator_coordinates_to_the_pane_below() {
        let layout = make_layout();
        let secondary_id = PaneId::new(41);
        let primary = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let right = layout.right_price_axis(0).unwrap();

        let hit = layout
            .price_axis_hit(right.left + right.width() / 2.0, primary.bottom)
            .unwrap();
        assert_eq!(hit.pane_id(), secondary_id);
    }

    #[test]
    fn price_axis_hit_rejects_invalid_and_non_axis_coordinates() {
        let layout = make_layout();
        let primary = layout.pane_rect(PaneId::PRIMARY).unwrap();

        assert!(layout.price_axis_hit(f64::NAN, primary.top).is_none());
        assert!(layout.price_axis_hit(10.0, f64::INFINITY).is_none());
        assert!(
            layout
                .price_axis_hit(layout.plot.left + 1.0, primary.top + 1.0)
                .is_none()
        );
        assert!(layout.price_axis_hit(-1.0, primary.top + 1.0).is_none());
        assert!(
            layout
                .price_axis_hit(layout.full.right, primary.top + 1.0)
                .is_none()
        );
        assert!(
            layout
                .price_axis_hit(10.0, layout.plot.bottom + 1.0)
                .is_none()
        );
        let mut invalid = layout.clone();
        invalid.plot.bottom += 1.0;
        assert!(invalid.price_axis_hit(10.0, primary.top + 1.0).is_none());
    }
}
