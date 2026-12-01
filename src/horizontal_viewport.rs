//! Horizontal navigation and logical-index to pixel coordinate transforms.

use crate::logical_range::LogicalRange;

/// Default horizontal distance between adjacent logical bars.
pub const DEFAULT_BAR_SPACING: f64 = 20.0;
/// Smallest horizontal bar spacing accepted by the viewport.
pub const MIN_BAR_SPACING: f64 = 0.5;
/// Largest horizontal bar spacing accepted by the viewport.
pub const MAX_BAR_SPACING: f64 = 50.0;
const FIT_MARGIN_RATIO: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq)]
/// Horizontal navigation state and logical-index to pixel coordinate transforms.
pub struct HorizontalViewport {
    bar_spacing: f64,
    right_offset: f64,
    min_bar_spacing: f64,
    max_bar_spacing: f64,
    lock_visible_time_range_on_resize: bool,
}

impl HorizontalViewport {
    /// Creates a viewport with default spacing, limits, and right offset.
    pub fn new() -> Self {
        Self {
            bar_spacing: DEFAULT_BAR_SPACING,
            right_offset: 0.0,
            min_bar_spacing: MIN_BAR_SPACING,
            max_bar_spacing: MAX_BAR_SPACING,
            lock_visible_time_range_on_resize: false,
        }
    }

    /// Returns the horizontal distance between adjacent logical bars.
    pub fn bar_spacing(&self) -> f64 {
        self.bar_spacing
    }

    /// Returns the empty-space offset after the latest logical bar.
    pub fn right_offset(&self) -> f64 {
        self.right_offset
    }

    /// Returns the minimum allowed bar spacing.
    pub fn min_bar_spacing(&self) -> f64 {
        self.min_bar_spacing
    }

    /// Returns the maximum allowed bar spacing.
    pub fn max_bar_spacing(&self) -> f64 {
        self.max_bar_spacing
    }

    /// Returns whether the visible logical range is preserved on resize.
    pub fn lock_visible_time_range_on_resize(&self) -> bool {
        self.lock_visible_time_range_on_resize
    }

    /// Configures whether container resizing preserves the visible logical range.
    pub fn set_lock_visible_time_range_on_resize(&mut self, enabled: bool) {
        self.lock_visible_time_range_on_resize = enabled;
    }

    /// Resizes the viewport and applies its configured visible-range policy.
    pub fn resize_on_container_change(
        &mut self,
        previous_width: f64,
        next_width: f64,
        last_logical_index: Option<usize>,
    ) -> bool {
        self.lock_visible_time_range_on_resize
            && self.resize_preserving_visible_range(previous_width, next_width, last_logical_index)
    }

    /// Sets valid bar-spacing bounds and clamps the current spacing if necessary.
    pub fn set_bar_spacing_limits(&mut self, min: f64, max: f64) -> bool {
        if !min.is_finite() || !max.is_finite() || min <= 0.0 || max < min {
            return false;
        }
        self.min_bar_spacing = min;
        self.max_bar_spacing = max;
        self.bar_spacing = self.bar_spacing.clamp(min, max);
        true
    }

    /// Sets horizontal bar spacing within the configured limits.
    pub fn set_bar_spacing(&mut self, spacing: f64) -> bool {
        if !spacing.is_finite() || spacing <= 0.0 {
            return false;
        }
        self.bar_spacing = spacing.clamp(self.min_bar_spacing, self.max_bar_spacing);
        true
    }

    /// Sets the horizontal offset after the latest logical bar.
    pub fn set_right_offset(&mut self, right_offset: f64) -> bool {
        if !right_offset.is_finite() {
            return false;
        }
        self.right_offset = right_offset;
        true
    }

    /// Restores the default horizontal viewport state.
    pub fn reset(&mut self) {
        self.bar_spacing = DEFAULT_BAR_SPACING.clamp(self.min_bar_spacing, self.max_bar_spacing);
        self.right_offset = 0.0;
    }

    /// Converts a logical data index into a horizontal pixel coordinate.
    pub fn logical_to_coordinate(
        &self,
        logical_index: f64,
        last_logical_index: Option<usize>,
        width: f64,
    ) -> Option<f64> {
        let last = Self::validated_last_index(last_logical_index)?;
        if !logical_index.is_finite() || !Self::valid_width(width) {
            return None;
        }
        let coordinate = (logical_index - (last + self.right_offset)) * self.bar_spacing + width
            - self.bar_spacing / 2.0;
        coordinate.is_finite().then_some(coordinate)
    }

    /// Converts a horizontal pixel coordinate into a fractional logical index.
    pub fn coordinate_to_logical(
        &self,
        coordinate: f64,
        last_logical_index: Option<usize>,
        width: f64,
    ) -> Option<f64> {
        let last = Self::validated_last_index(last_logical_index)?;
        if !coordinate.is_finite() || !Self::valid_width(width) {
            return None;
        }
        let logical = last
            + self.right_offset
            + (coordinate - width + self.bar_spacing / 2.0) / self.bar_spacing;
        logical.is_finite().then_some(logical)
    }

    /// Returns the logical range currently visible inside the plot width.
    pub fn visible_range(
        &self,
        last_logical_index: Option<usize>,
        width: f64,
    ) -> Option<LogicalRange> {
        let from = self.coordinate_to_logical(0.0, last_logical_index, width)?;
        let to = self.coordinate_to_logical(width, last_logical_index, width)?;
        LogicalRange::new(from, to)
    }

    /// Changes plot width while retaining the previous visible logical endpoints.
    pub fn resize_preserving_visible_range(
        &mut self,
        previous_width: f64,
        next_width: f64,
        last_logical_index: Option<usize>,
    ) -> bool {
        if last_logical_index.is_none()
            || !Self::valid_width(previous_width)
            || !Self::valid_width(next_width)
        {
            return false;
        }
        let requested_spacing = self.bar_spacing * next_width / previous_width;
        if !requested_spacing.is_finite() {
            return false;
        }
        let next_spacing = requested_spacing.clamp(self.min_bar_spacing, self.max_bar_spacing);
        let last = last_logical_index.unwrap_or_default() as f64;
        let visible_center =
            last + self.right_offset - previous_width / (2.0 * self.bar_spacing) + 0.5;
        let next_right_offset = visible_center - last + next_width / (2.0 * next_spacing) - 0.5;
        if !next_right_offset.is_finite()
            || (next_spacing == self.bar_spacing && next_right_offset == self.right_offset)
        {
            return false;
        }
        self.bar_spacing = next_spacing;
        self.right_offset = next_right_offset;
        true
    }

    /// Clamps horizontal navigation so the viewport remains within data bounds.
    pub fn clamp_pan_to_data(
        &mut self,
        last_logical_index: Option<usize>,
        width: f64,
        margin_ratio: f64,
    ) -> bool {
        let Some(last) = last_logical_index else {
            return false;
        };
        if !Self::valid_width(width)
            || !margin_ratio.is_finite()
            || !(0.0..0.5).contains(&margin_ratio)
        {
            return false;
        }

        let last = last as f64;
        let min_offset = margin_ratio * width / self.bar_spacing - 0.5 - last;
        let max_offset = (1.0 - margin_ratio) * width / self.bar_spacing - 0.5;
        let next = if min_offset <= max_offset {
            self.right_offset.clamp(min_offset, max_offset)
        } else {
            (min_offset + max_offset) / 2.0
        };
        if next == self.right_offset {
            return false;
        }
        self.right_offset = next;
        true
    }

    /// Pans the horizontal viewport by a pixel delta.
    pub fn pan_by_pixels(&mut self, delta_pixels: f64) -> bool {
        if !delta_pixels.is_finite() {
            return false;
        }
        let next = self.right_offset - delta_pixels / self.bar_spacing;
        if !next.is_finite() || next == self.right_offset {
            return false;
        }
        self.right_offset = next;
        true
    }

    /// Changes bar spacing while keeping the logical point under the anchor fixed.
    pub fn zoom_to_at(
        &mut self,
        next_spacing: f64,
        anchor_coordinate: f64,
        last_logical_index: Option<usize>,
        width: f64,
    ) -> bool {
        let Some(anchor_logical) =
            self.coordinate_to_logical(anchor_coordinate, last_logical_index, width)
        else {
            return false;
        };
        if !next_spacing.is_finite() || next_spacing <= 0.0 {
            return false;
        }
        let spacing = next_spacing.clamp(self.min_bar_spacing, self.max_bar_spacing);
        let last = last_logical_index.unwrap_or_default() as f64;
        let right_offset =
            anchor_logical - last - (anchor_coordinate - width + spacing / 2.0) / spacing;
        if !right_offset.is_finite()
            || (spacing == self.bar_spacing && right_offset == self.right_offset)
        {
            return false;
        }
        self.bar_spacing = spacing;
        self.right_offset = right_offset;
        true
    }

    /// Centers the viewport on a logical data index.
    pub fn center_on_logical(
        &mut self,
        logical_index: f64,
        last_logical_index: Option<usize>,
        width: f64,
    ) -> bool {
        let Some(last) = Self::validated_last_index(last_logical_index) else {
            return false;
        };
        if !logical_index.is_finite() || !Self::valid_width(width) {
            return false;
        }
        let right_offset = logical_index - last + width / (2.0 * self.bar_spacing) - 0.5;
        if !right_offset.is_finite() || right_offset == self.right_offset {
            return false;
        }
        self.right_offset = right_offset;
        true
    }

    /// Fits a logical range into the available horizontal plot width.
    pub fn fit_logical_range(
        &mut self,
        range: LogicalRange,
        last_logical_index: Option<usize>,
        width: f64,
    ) -> bool {
        let Some(last) = Self::validated_last_index(last_logical_index) else {
            return false;
        };
        if !Self::valid_width(width) || range.from() < 0.0 || range.to() > last {
            return false;
        }
        let span = range.length();
        let spacing = if span <= f64::EPSILON {
            self.bar_spacing
        } else {
            (width * (1.0 - FIT_MARGIN_RATIO * 2.0) / span)
                .clamp(self.min_bar_spacing, self.max_bar_spacing)
        };
        let midpoint = range.from() + span / 2.0;
        let right_offset = midpoint - last + width / (2.0 * spacing) - 0.5;
        if !right_offset.is_finite() {
            return false;
        }
        let changed = spacing != self.bar_spacing || right_offset != self.right_offset;
        self.bar_spacing = spacing;
        self.right_offset = right_offset;
        changed
    }

    /// Fits all logical data points into the available plot width.
    pub fn fit_content(&mut self, logical_count: usize, width: f64) -> bool {
        if logical_count == 0 {
            return false;
        }
        let range = LogicalRange::new(0.0, logical_count.saturating_sub(1) as f64)
            .expect("rango lógico válido");
        self.fit_logical_range(range, Some(logical_count - 1), width)
    }

    fn validated_last_index(last: Option<usize>) -> Option<f64> {
        last.map(|index| index as f64)
    }

    fn valid_width(width: f64) -> bool {
        width.is_finite() && width > 0.0
    }
}

impl Default for HorizontalViewport {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn defaults_preserve_product_spacing_and_use_zero_right_offset() {
        let viewport = HorizontalViewport::new();
        assert_eq!(viewport.bar_spacing(), 20.0);
        assert_eq!(viewport.right_offset(), 0.0);
        assert_eq!(viewport.min_bar_spacing(), 0.5);
        assert_eq!(viewport.max_bar_spacing(), 50.0);
    }

    #[test]
    fn coordinate_conversion_matches_right_offset_bar_center_formula() {
        let mut viewport = HorizontalViewport::new();
        viewport.set_bar_spacing(10.0);
        viewport.set_right_offset(2.0);
        assert_eq!(
            viewport.logical_to_coordinate(7.0, Some(10), 800.0),
            Some(745.0)
        );
        assert_eq!(
            viewport.coordinate_to_logical(745.0, Some(10), 800.0),
            Some(7.0)
        );
    }

    #[test]
    fn cursor_anchored_zoom_preserves_logical_position() {
        let mut viewport = HorizontalViewport::new();
        viewport.set_bar_spacing(8.0);
        viewport.set_right_offset(3.5);
        let anchor = 275.0;
        let before = viewport.coordinate_to_logical(anchor, Some(100), 900.0);
        assert!(viewport.zoom_to_at(16.0, anchor, Some(100), 900.0));
        let after = viewport.coordinate_to_logical(anchor, Some(100), 900.0);
        assert!((before.unwrap() - after.unwrap()).abs() < 1e-10);
    }

    #[test]
    fn pan_clamping_keeps_data_edges_inside_horizontal_margins() {
        let mut viewport = HorizontalViewport::new();
        viewport.set_right_offset(-1_000.0);
        assert!(viewport.clamp_pan_to_data(Some(49), 1_920.0, 0.05));
        let first = viewport
            .logical_to_coordinate(0.0, Some(49), 1_920.0)
            .unwrap();
        assert!((first - 1_824.0).abs() < 1e-8);

        viewport.set_right_offset(1_000.0);
        assert!(viewport.clamp_pan_to_data(Some(49), 1_920.0, 0.05));
        let last = viewport
            .logical_to_coordinate(49.0, Some(49), 1_920.0)
            .unwrap();
        assert!((last - 96.0).abs() < 1e-8);
    }

    #[test]
    fn pan_clamping_rejects_empty_or_invalid_geometry() {
        let mut viewport = HorizontalViewport::new();
        let before = viewport;
        assert!(!viewport.clamp_pan_to_data(None, 1_920.0, 0.05));
        assert!(!viewport.clamp_pan_to_data(Some(9), 0.0, 0.05));
        assert!(!viewport.clamp_pan_to_data(Some(9), 1_920.0, 0.5));
        assert_eq!(viewport, before);
    }

    #[test]
    fn pan_moves_chart_content_by_the_requested_pixel_delta() {
        let mut viewport = HorizontalViewport::new();
        let before = viewport
            .logical_to_coordinate(12.0, Some(20), 800.0)
            .unwrap();
        assert!(viewport.pan_by_pixels(35.0));
        let after = viewport
            .logical_to_coordinate(12.0, Some(20), 800.0)
            .unwrap();
        assert!((after - before - 35.0).abs() < 1e-10);
    }

    #[test]
    fn centering_places_the_requested_logical_index_at_panel_center() {
        let mut viewport = HorizontalViewport::new();
        assert!(viewport.center_on_logical(15.25, Some(30), 1000.0));
        let coordinate = viewport.logical_to_coordinate(15.25, Some(30), 1000.0);
        assert!((coordinate.unwrap() - 500.0).abs() < 1e-10);
    }

    #[test]
    fn fitting_places_range_endpoints_inside_five_percent_margins() {
        let mut viewport = HorizontalViewport::new();
        let range = LogicalRange::new(10.0, 30.0).unwrap();
        assert!(viewport.fit_logical_range(range, Some(40), 1000.0));
        let first = viewport
            .logical_to_coordinate(10.0, Some(40), 1000.0)
            .unwrap();
        let last = viewport
            .logical_to_coordinate(30.0, Some(40), 1000.0)
            .unwrap();
        assert!((first - 50.0).abs() < 1e-8);
        assert!((last - 950.0).abs() < 1e-8);
    }

    #[test]
    fn resizing_keeps_spacing_and_anchors_last_bar_to_right_edge() {
        let mut viewport = HorizontalViewport::new();
        viewport.set_right_offset(2.0);
        let spacing = viewport.bar_spacing();
        let before = viewport
            .logical_to_coordinate(20.0, Some(20), 800.0)
            .unwrap();
        let after = viewport
            .logical_to_coordinate(20.0, Some(20), 1200.0)
            .unwrap();
        assert_eq!(viewport.bar_spacing(), spacing);
        assert!((after - before - 400.0).abs() < 1e-10);
    }

    #[test]
    fn resize_policy_is_disabled_by_default_and_does_not_change_viewport() {
        let mut viewport = HorizontalViewport::new();
        viewport.set_bar_spacing(10.0);
        viewport.set_right_offset(2.5);
        let before = viewport;

        assert!(!viewport.lock_visible_time_range_on_resize());
        assert!(!viewport.resize_on_container_change(800.0, 1_200.0, Some(99)));
        assert_eq!(viewport, before);
    }

    #[test]
    fn enabled_resize_policy_preserves_visible_range_and_survives_reset() {
        let mut viewport = HorizontalViewport::new();
        viewport.set_bar_spacing(10.0);
        viewport.set_right_offset(2.5);
        viewport.set_lock_visible_time_range_on_resize(true);
        let before = viewport.visible_range(Some(99), 800.0).unwrap();

        assert!(viewport.resize_on_container_change(800.0, 1_200.0, Some(99)));

        let after = viewport.visible_range(Some(99), 1_200.0).unwrap();
        assert!((before.from() - after.from()).abs() < 1e-10);
        assert!((before.to() - after.to()).abs() < 1e-10);
        assert!(viewport.lock_visible_time_range_on_resize());

        viewport.reset();

        assert!(viewport.lock_visible_time_range_on_resize());
    }

    #[test]
    fn resize_preserving_visible_range_scales_spacing_without_moving_logical_edges() {
        let mut viewport = HorizontalViewport::new();
        viewport.set_bar_spacing(10.0);
        viewport.set_right_offset(2.5);
        let before = viewport.visible_range(Some(99), 800.0).unwrap();

        assert!(viewport.resize_preserving_visible_range(800.0, 1_200.0, Some(99)));

        let after = viewport.visible_range(Some(99), 1_200.0).unwrap();
        assert!((before.from() - after.from()).abs() < 1e-10);
        assert!((before.to() - after.to()).abs() < 1e-10);
        assert_eq!(viewport.bar_spacing(), 15.0);
        assert_eq!(viewport.right_offset(), 2.5);
    }

    #[test]
    fn resize_preserving_visible_range_rejects_invalid_or_unrepresentable_changes() {
        let mut viewport = HorizontalViewport::new();
        let before = viewport;
        assert!(!viewport.resize_preserving_visible_range(0.0, 1_200.0, Some(99)));
        assert!(!viewport.resize_preserving_visible_range(800.0, 1_200.0, None));
        assert_eq!(viewport, before);

        viewport.set_bar_spacing(40.0);
        let before = viewport.visible_range(Some(99), 800.0).unwrap();
        let before_center = (before.from() + before.to()) / 2.0;
        assert!(viewport.resize_preserving_visible_range(800.0, 1_200.0, Some(99)));
        let after = viewport.visible_range(Some(99), 1_200.0).unwrap();
        let after_center = (after.from() + after.to()) / 2.0;
        assert_eq!(viewport.bar_spacing(), MAX_BAR_SPACING);
        assert!((before_center - after_center).abs() < 1e-10);
    }

    #[test]
    fn empty_scale_and_invalid_dimensions_have_no_coordinates_or_ranges() {
        let viewport = HorizontalViewport::new();
        assert_eq!(viewport.logical_to_coordinate(0.0, None, 800.0), None);
        assert_eq!(viewport.coordinate_to_logical(400.0, None, 800.0), None);
        assert_eq!(viewport.visible_range(None, 800.0), None);
        assert_eq!(viewport.logical_to_coordinate(0.0, Some(0), 0.0), None);
        assert_eq!(
            viewport.coordinate_to_logical(f64::NAN, Some(0), 800.0),
            None
        );
    }

    #[test]
    fn single_point_scale_has_a_valid_center_coordinate() {
        let mut viewport = HorizontalViewport::new();
        assert!(viewport.center_on_logical(0.0, Some(0), 800.0));
        assert_eq!(
            viewport.logical_to_coordinate(0.0, Some(0), 800.0),
            Some(400.0)
        );
        assert!(
            viewport
                .visible_range(Some(0), 800.0)
                .unwrap()
                .contains(0.0)
        );
    }

    #[test]
    fn spacing_limits_reject_invalid_values_and_clamp_current_spacing() {
        let mut viewport = HorizontalViewport::new();
        assert!(!viewport.set_bar_spacing_limits(0.0, 10.0));
        assert!(!viewport.set_bar_spacing(f64::NAN));
        assert!(viewport.set_bar_spacing_limits(1.0, 12.0));
        assert_eq!(viewport.bar_spacing(), 12.0);
        assert!(viewport.set_bar_spacing(100.0));
        assert_eq!(viewport.bar_spacing(), 12.0);
    }

    #[test]
    fn invalid_mutations_leave_state_unchanged() {
        let mut viewport = HorizontalViewport::new();
        let before = viewport;
        assert!(!viewport.set_right_offset(f64::INFINITY));
        assert!(!viewport.pan_by_pixels(f64::NAN));
        assert!(!viewport.zoom_to_at(10.0, 20.0, None, 800.0));
        assert!(!viewport.center_on_logical(0.0, None, 800.0));
        assert!(!viewport.fit_content(0, 800.0));
        assert_eq!(viewport, before);
    }

    proptest! {
        #[test]
        fn logical_coordinate_conversions_are_inverse(
            spacing in 0.5f64..50.0,
            right_offset in -1000.0f64..1000.0,
            logical in -1000.0f64..1000.0,
            width in 1.0f64..5000.0,
            last in 0usize..100_000,
        ) {
            let mut viewport = HorizontalViewport::new();
            viewport.set_bar_spacing(spacing);
            viewport.set_right_offset(right_offset);
            let coordinate = viewport.logical_to_coordinate(logical, Some(last), width).unwrap();
            let restored = viewport.coordinate_to_logical(coordinate, Some(last), width).unwrap();
            prop_assert!((restored - logical).abs() <= 1e-8 * logical.abs().max(1.0));
        }

        #[test]
        fn zoom_preserves_anchor_for_valid_inputs(
            spacing in 0.5f64..50.0,
            next_spacing in 0.5f64..50.0,
            right_offset in -1000.0f64..1000.0,
            anchor in 0.0f64..5000.0,
            width in 1.0f64..5000.0,
            last in 0usize..100_000,
        ) {
            let mut viewport = HorizontalViewport::new();
            viewport.set_bar_spacing(spacing);
            viewport.set_right_offset(right_offset);
            let before = viewport.coordinate_to_logical(anchor.min(width), Some(last), width).unwrap();
            viewport.zoom_to_at(next_spacing, anchor.min(width), Some(last), width);
            let after = viewport.coordinate_to_logical(anchor.min(width), Some(last), width).unwrap();
            prop_assert!((before - after).abs() <= 1e-8 * before.abs().max(1.0));
        }
    }
}
