//! Vertical price navigation, scale transforms, autoscaling, and coordinate mapping.

use crate::price_scale::PriceScaleType;

#[derive(Debug, Clone, Copy, PartialEq)]
/// Vertical price navigation state, including automatic range, margins, inversion, and scale transforms.
pub struct VerticalViewport {
    zoom: f64,
    offset: f64,
    min_zoom: f64,
    max_zoom: f64,
    range: f64,
    center: f64,
    auto_scale: bool,
    top_margin: f64,
    bottom_margin: f64,
    marker_top_margin: f64,
    marker_bottom_margin: f64,
    inverted: bool,
    locked: bool,
    scale_type: PriceScaleType,
    percentage_base: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Errors returned when vertical viewport configuration is invalid.
/// Errors returned when vertical viewport configuration is invalid.
#[allow(missing_docs)]
pub enum VerticalViewportError {
    InvalidZoom,
    InvalidMargins,
    InvalidPercentageBase,
    MissingPercentageBase,
    InvalidGeometry,
    InvalidRange,
}

impl VerticalViewport {
    /// Default vertical zoom factor.
    pub const DEFAULT_ZOOM: f64 = 1.0;
    /// Default minimum vertical zoom factor.
    pub const DEFAULT_MIN_ZOOM: f64 = 0.1;
    /// Default maximum vertical zoom factor.
    pub const DEFAULT_MAX_ZOOM: f64 = 10.0;
    /// Default proportional margin around the autoscaled price range.
    pub const DEFAULT_MARGIN: f64 = 0.05;
    /// Maximum proportional margin accepted by the viewport.
    pub const MAX_MARGIN: f64 = 0.45;

    /// Creates a viewport with default zoom, range, margins, and scale mode.
    pub fn new() -> Self {
        Self {
            zoom: Self::DEFAULT_ZOOM,
            offset: 0.0,
            min_zoom: Self::DEFAULT_MIN_ZOOM,
            max_zoom: Self::DEFAULT_MAX_ZOOM,
            range: 1.0,
            center: 0.0,
            auto_scale: true,
            top_margin: Self::DEFAULT_MARGIN,
            bottom_margin: Self::DEFAULT_MARGIN,
            marker_top_margin: 0.0,
            marker_bottom_margin: 0.0,
            inverted: false,
            locked: false,
            scale_type: PriceScaleType::Linear,
            percentage_base: None,
        }
    }

    /// Returns the current vertical zoom factor.
    pub const fn zoom(&self) -> f64 {
        self.zoom
    }
    /// Returns the current vertical offset in scale-space units.
    pub const fn offset(&self) -> f64 {
        self.offset
    }
    /// Returns the minimum and maximum allowed zoom factors.
    pub const fn zoom_limits(&self) -> (f64, f64) {
        (self.min_zoom, self.max_zoom)
    }
    /// Returns the minimum allowed zoom factor.
    pub const fn min_zoom(&self) -> f64 {
        self.min_zoom
    }
    /// Returns the maximum allowed zoom factor.
    pub const fn max_zoom(&self) -> f64 {
        self.max_zoom
    }
    /// Returns the reference price range and center used by the viewport.
    pub const fn reference(&self) -> (f64, f64) {
        (self.range, self.center)
    }
    /// Returns the reference price range span.
    pub const fn range(&self) -> f64 {
        self.range
    }
    /// Returns the center of the reference price range.
    pub const fn center(&self) -> f64 {
        self.center
    }

    /// Sets a finite reference range and center for vertical mapping.
    pub fn set_reference(&mut self, range: f64, center: f64) -> bool {
        if !range.is_finite() || range <= 0.0 || !center.is_finite() {
            return false;
        }
        self.range = range;
        self.center = center;
        true
    }
    /// Returns whether the viewport is currently in automatic scale mode.
    pub const fn is_auto_scaled(&self) -> bool {
        self.auto_scale
    }
    /// Returns whether manual vertical navigation is locked.
    pub const fn is_locked(&self) -> bool {
        self.locked
    }
    /// Returns whether the vertical price direction is inverted.
    pub const fn is_inverted(&self) -> bool {
        self.inverted
    }
    /// Returns proportional top and bottom margins.
    pub const fn margins(&self) -> (f64, f64) {
        (self.top_margin, self.bottom_margin)
    }
    /// Returns the active price scale transform.
    pub const fn scale_type(&self) -> PriceScaleType {
        self.scale_type
    }
    /// Returns the percentage reference price, if configured.
    pub const fn percentage_base(&self) -> Option<f64> {
        self.percentage_base
    }

    /// Sets the minimum and maximum allowed zoom factors.
    pub fn set_zoom_limits(&mut self, min: f64, max: f64) -> Result<(), VerticalViewportError> {
        if !min.is_finite() || !max.is_finite() || min <= 0.0 || max < min {
            return Err(VerticalViewportError::InvalidZoom);
        }
        self.min_zoom = min;
        self.max_zoom = max;
        self.zoom = self.zoom.clamp(min, max);
        Ok(())
    }

    /// Sets the vertical zoom factor within the configured limits.
    pub fn set_zoom(&mut self, zoom: f64) -> bool {
        if !zoom.is_finite() || zoom <= 0.0 {
            return false;
        }
        self.zoom = zoom.clamp(self.min_zoom, self.max_zoom);
        self.auto_scale = false;
        true
    }

    /// Sets the vertical offset in scale-space units.
    pub fn set_offset(&mut self, offset: f64) -> bool {
        if !offset.is_finite() {
            return false;
        }
        self.offset = offset;
        self.auto_scale = false;
        true
    }

    /// Changes zoom while preserving the current automatic-scale reference.
    pub fn set_zoom_preserving_auto_scale(&mut self, zoom: f64) -> bool {
        if !zoom.is_finite() || zoom <= 0.0 {
            return false;
        }
        self.zoom = zoom.clamp(self.min_zoom, self.max_zoom);
        true
    }

    /// Changes offset while preserving the current automatic-scale reference.
    pub fn set_offset_preserving_auto_scale(&mut self, offset: f64) -> bool {
        if !offset.is_finite() {
            return false;
        }
        self.offset = offset;
        true
    }

    /// Enables or disables automatic range fitting.
    pub fn set_auto_scale(&mut self, enabled: bool) {
        self.auto_scale = enabled;
        if enabled {
            self.offset = 0.0;
        }
    }

    /// Enables or disables manual vertical navigation.
    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }
    /// Enables or disables vertical price-axis inversion.
    pub fn set_inverted(&mut self, inverted: bool) {
        if self.inverted == inverted {
            return;
        }
        let midpoint = self.center
            - if self.inverted {
                (self.bottom_margin + self.marker_bottom_margin
                    - self.top_margin
                    - self.marker_top_margin)
                    * self.range
                    / (2.0 * self.zoom)
            } else {
                (self.top_margin + self.marker_top_margin
                    - self.bottom_margin
                    - self.marker_bottom_margin)
                    * self.range
                    / (2.0 * self.zoom)
            };
        self.inverted = inverted;
        if self.auto_scale {
            self.center = self.auto_center(midpoint, self.range, self.zoom);
        }
    }

    /// Sets proportional top and bottom margins.
    pub fn set_margins(&mut self, top: f64, bottom: f64) -> Result<(), VerticalViewportError> {
        if !top.is_finite()
            || !bottom.is_finite()
            || !(0.0..=Self::MAX_MARGIN).contains(&top)
            || !(0.0..=Self::MAX_MARGIN).contains(&bottom)
            || top + bottom >= 1.0
        {
            return Err(VerticalViewportError::InvalidMargins);
        }
        self.top_margin = top;
        self.bottom_margin = bottom;
        if self.auto_scale {
            self.zoom = self.auto_zoom();
            self.offset = 0.0;
        }
        Ok(())
    }

    /// Sets additional marker margins in pixels for a pane of the supplied height.
    ///
    /// These margins are separate from user-configured proportional margins, so
    /// recalculation can safely remove or replace marker collections without drift.
    pub fn set_marker_margins_px(&mut self, above: f64, below: f64, pane_height: f64) -> bool {
        if !above.is_finite()
            || !below.is_finite()
            || !pane_height.is_finite()
            || above < 0.0
            || below < 0.0
            || pane_height <= 0.0
        {
            return false;
        }
        let (old_top, old_bottom) = if self.inverted {
            (
                self.bottom_margin + self.marker_bottom_margin,
                self.top_margin + self.marker_top_margin,
            )
        } else {
            (
                self.top_margin + self.marker_top_margin,
                self.bottom_margin + self.marker_bottom_margin,
            )
        };
        let midpoint = self.center - (old_top - old_bottom) * self.range / (2.0 * self.zoom);
        self.marker_top_margin = (above / pane_height).min(Self::MAX_MARGIN - self.top_margin);
        self.marker_bottom_margin =
            (below / pane_height).min(Self::MAX_MARGIN - self.bottom_margin);
        if self.auto_scale {
            self.zoom = self.auto_zoom();
            self.center = self.auto_center(midpoint, self.range, self.zoom);
            self.offset = 0.0;
        }
        true
    }
    /// Sets the positive finite reference price for percentage mode.
    pub fn set_percentage_base(&mut self, base: f64) -> Result<(), VerticalViewportError> {
        if !base.is_finite() || base <= 0.0 {
            return Err(VerticalViewportError::InvalidPercentageBase);
        }
        if self.percentage_base == Some(base) {
            return Ok(());
        }
        self.percentage_base = Some(base);
        if self.scale_type == PriceScaleType::Percentage {
            self.auto_scale = true;
            self.zoom = self.auto_zoom();
            self.offset = 0.0;
        }
        Ok(())
    }

    /// Changes the price transform and validates any required reference base.
    pub fn set_scale_type(
        &mut self,
        scale_type: PriceScaleType,
    ) -> Result<(), VerticalViewportError> {
        if scale_type == self.scale_type {
            return Ok(());
        }
        if scale_type == PriceScaleType::Percentage && self.percentage_base.is_none() {
            return Err(VerticalViewportError::MissingPercentageBase);
        }
        self.scale_type = scale_type;
        self.auto_scale = true;
        self.zoom = self.auto_zoom();
        self.offset = 0.0;
        Ok(())
    }

    /// Converts a market price into the active scale domain.
    pub fn to_scale_value(&self, value: f64) -> Option<f64> {
        self.scale_type.to_scale_value(value, self.percentage_base)
    }

    /// Converts an active scale-domain value back into a market price.
    pub fn from_scale_value(&self, value: f64) -> Option<f64> {
        self.scale_type
            .from_scale_value(value, self.percentage_base)
    }

    /// Updates the automatic visible price range from finite market bounds.
    pub fn update_auto_range(&mut self, min: f64, max: f64) -> bool {
        if !self.auto_scale || !min.is_finite() || !max.is_finite() || max < min {
            return false;
        }
        let (Some(min), Some(max)) = (self.to_scale_value(min), self.to_scale_value(max)) else {
            return false;
        };
        let span = max - min;
        let midpoint = min + span / 2.0;
        if !span.is_finite() || !midpoint.is_finite() {
            return false;
        }
        let range = if span > f64::EPSILON {
            span
        } else {
            (midpoint.abs() * 0.002).max(1e-6)
        };
        let zoom = self.auto_zoom();
        let center = self.auto_center(midpoint, range, zoom);
        let changed =
            self.range != range || self.center != center || self.zoom != zoom || self.offset != 0.0;
        if changed {
            self.range = range;
            self.center = center;
            self.zoom = zoom;
            self.offset = 0.0;
        }
        changed
    }

    /// Maps a market price to a vertical pixel coordinate.
    pub fn value_to_coordinate(&self, value: f64, top: f64, bottom: f64) -> Option<f64> {
        let value = self.to_scale_value(value)?;
        let (min, max) = self.coordinate_range()?;
        let (usable_top, usable_bottom) = self.usable_bounds(top, bottom)?;
        let visible_center = self.center + self.offset * self.range;
        if value == visible_center {
            return Some(usable_top + (usable_bottom - usable_top) / 2.0);
        }
        let fraction = if self.inverted {
            (value - min) / (max - min)
        } else {
            (max - value) / (max - min)
        };
        let y = usable_top + fraction * (usable_bottom - usable_top);
        y.is_finite().then_some(y)
    }

    /// Maps a vertical pixel coordinate back to a market price.
    pub fn coordinate_to_value(&self, y: f64, top: f64, bottom: f64) -> Option<f64> {
        if !y.is_finite() {
            return None;
        }
        let (min, max) = self.coordinate_range()?;
        let (usable_top, usable_bottom) = self.usable_bounds(top, bottom)?;
        let fraction = (y - usable_top) / (usable_bottom - usable_top);
        let scaled = if self.inverted {
            min + fraction * (max - min)
        } else {
            max - fraction * (max - min)
        };
        self.from_scale_value(scaled)
    }

    /// Zooms around a normalized vertical anchor while preserving its price.
    pub fn zoom_to_at(&mut self, zoom: f64, anchor: f64) -> bool {
        if self.locked
            || !zoom.is_finite()
            || zoom <= 0.0
            || !anchor.is_finite()
            || !(0.0..=1.0).contains(&anchor)
        {
            return false;
        }
        let next = zoom.clamp(self.min_zoom, self.max_zoom);
        if next == self.zoom {
            return false;
        }
        let direction = if self.inverted { -1.0 } else { 1.0 };
        self.offset += direction * (anchor - 0.5) * (1.0 / next - 1.0 / self.zoom);
        self.zoom = next;
        self.auto_scale = false;
        true
    }

    /// Pans the visible price range by a vertical pixel delta.
    pub fn pan_by_pixels(&mut self, delta_y: f64, height: f64) -> bool {
        if self.locked || !delta_y.is_finite() || !height.is_finite() || height <= 0.0 {
            return false;
        }
        let direction = if self.inverted { 1.0 } else { -1.0 };
        let next = self.offset + direction * delta_y / (height * self.zoom);
        if !next.is_finite() || next == self.offset {
            return false;
        }
        self.offset = next;
        self.auto_scale = false;
        true
    }

    /// Restores the default vertical viewport state.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    fn auto_zoom(&self) -> f64 {
        (1.0 - self.top_margin
            - self.marker_top_margin
            - self.bottom_margin
            - self.marker_bottom_margin)
            .clamp(self.min_zoom, self.max_zoom)
    }

    fn auto_center(&self, midpoint: f64, range: f64, zoom: f64) -> f64 {
        let (top, bottom) = if self.inverted {
            (
                self.bottom_margin + self.marker_bottom_margin,
                self.top_margin + self.marker_top_margin,
            )
        } else {
            (
                self.top_margin + self.marker_top_margin,
                self.bottom_margin + self.marker_bottom_margin,
            )
        };
        midpoint + (top - bottom) * range / (2.0 * zoom)
    }

    fn coordinate_range(&self) -> Option<(f64, f64)> {
        if !self.range.is_finite() || self.range <= 0.0 || !self.center.is_finite() {
            return None;
        }
        let half = self.range / (2.0 * self.zoom);
        let min = self.center + self.offset * self.range - half;
        let max = self.center + self.offset * self.range + half;
        (min.is_finite() && max.is_finite() && max > min).then_some((min, max))
    }

    fn usable_bounds(&self, top: f64, bottom: f64) -> Option<(f64, f64)> {
        let height = bottom - top;
        if !top.is_finite() || !bottom.is_finite() || !height.is_finite() || height <= 0.0 {
            return None;
        }
        (top.is_finite() && bottom.is_finite() && bottom > top).then_some((top, bottom))
    }
}

impl Default for VerticalViewport {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_pixel_margins_preserve_asymmetric_alignment_when_inverted() {
        let mut viewport = VerticalViewport::new();
        viewport.set_reference(100.0, 50.0);
        assert!(viewport.set_marker_margins_px(40.0, 0.0, 200.0));
        assert!((viewport.zoom() - 0.7).abs() < 1e-12);
        let (range, center) = viewport.reference();
        let midpoint_before = center - (0.25 - 0.05) * range / (2.0 * viewport.zoom());
        viewport.set_inverted(true);
        let (_, inverted_center) = viewport.reference();
        let midpoint_after = inverted_center - (0.05 - 0.25) * range / (2.0 * viewport.zoom());
        assert!((midpoint_before - midpoint_after).abs() < 1e-12);
        assert_eq!(viewport.margins(), (0.05, 0.05));
        assert!(viewport.set_marker_margins_px(0.0, 0.0, 200.0));
        assert!((viewport.zoom() - 0.9).abs() < 1e-12);
    }
    #[test]
    fn marker_pixel_margins_are_included_when_centering_non_inverted_scale() {
        let mut viewport = VerticalViewport::new();
        viewport.set_reference(100.0, 50.0);
        assert!(viewport.set_marker_margins_px(40.0, 0.0, 200.0));

        let expected_center = 50.0 + (0.25 - 0.05) * 100.0 / (2.0 * 0.7);
        assert!((viewport.center() - expected_center).abs() < 1e-12);
    }

    #[test]
    fn changing_inversion_preserves_auto_scale_margin_alignment() {
        let mut viewport = VerticalViewport::new();
        viewport.set_margins(0.10, 0.05).unwrap();
        viewport.update_auto_range(90.0, 110.0);
        let (range, center) = viewport.reference();
        let midpoint_before = center
            - (viewport.margins().0 - viewport.margins().1) * range / (2.0 * viewport.zoom());
        viewport.set_inverted(true);
        let (_, inverted_center) = viewport.reference();
        let midpoint_after = inverted_center
            - (viewport.margins().1 - viewport.margins().0) * range / (2.0 * viewport.zoom());
        assert!((midpoint_before - midpoint_after).abs() < 1e-12);
        assert!(viewport.is_auto_scaled());
    }

    #[test]
    fn changing_margins_updates_automatic_zoom_and_clears_offset() {
        let mut viewport = VerticalViewport::new();
        viewport.set_zoom(2.0);
        viewport.set_offset(0.75);
        viewport.set_auto_scale(true);
        viewport.set_margins(0.10, 0.05).unwrap();
        assert!((viewport.zoom() - 0.85).abs() < 1e-12);
        assert_eq!(viewport.offset(), 0.0);
    }

    #[test]
    fn changing_percentage_base_restores_automatic_vertical_navigation() {
        let mut viewport = VerticalViewport::new();
        viewport.set_percentage_base(100.0).unwrap();
        viewport.set_scale_type(PriceScaleType::Percentage).unwrap();
        viewport.set_auto_scale(false);
        viewport.set_zoom(2.5);
        viewport.set_offset(0.75);
        viewport.set_percentage_base(120.0).unwrap();
        assert!(viewport.is_auto_scaled());
        assert_eq!(viewport.offset(), 0.0);
        assert!((viewport.zoom() - 0.9).abs() < 1e-12);
    }

    #[test]
    fn state_accessors_expose_core_owned_vertical_reference() {
        let mut viewport = VerticalViewport::new();
        assert_eq!(viewport.min_zoom(), 0.1);
        assert_eq!(viewport.max_zoom(), 10.0);
        assert_eq!(viewport.range(), 1.0);
        assert_eq!(viewport.center(), 0.0);
        assert!(viewport.set_zoom_limits(0.25, 8.0).is_ok());
        assert!(viewport.set_reference(42.0, 125.0));
        assert_eq!(viewport.zoom_limits(), (0.25, 8.0));
        assert_eq!(viewport.reference(), (42.0, 125.0));
    }

    #[test]
    fn defaults_match_legacy_viewport_contract() {
        let viewport = VerticalViewport::new();
        assert_eq!(viewport.zoom(), 1.0);
        assert_eq!(viewport.offset(), 0.0);
        assert_eq!(viewport.zoom_limits(), (0.1, 10.0));
        assert!(viewport.is_auto_scaled());
        assert!(!viewport.is_locked());
        assert_eq!(viewport.margins(), (0.05, 0.05));
    }

    #[test]
    fn automatic_range_includes_margins_and_round_trips() {
        let mut viewport = VerticalViewport::new();
        assert!(viewport.update_auto_range(90.0, 110.0));
        assert!((viewport.value_to_coordinate(110.0, 0.0, 100.0).unwrap() - 5.0).abs() < 1e-10);
        assert!((viewport.value_to_coordinate(90.0, 0.0, 100.0).unwrap() - 95.0).abs() < 1e-10);
        let y = viewport.value_to_coordinate(103.25, 0.0, 100.0).unwrap();
        assert!((viewport.coordinate_to_value(y, 0.0, 100.0).unwrap() - 103.25).abs() < 1e-10);
    }

    #[test]
    fn coordinate_transform_matches_legacy_price_transform() {
        let mut viewport = VerticalViewport::new();
        assert!(viewport.set_reference(42.0, 125.0));
        assert!(viewport.set_zoom(1.7));
        assert!(viewport.set_offset(0.2));
        let price = 132.5;
        let expected = crate::coordinates::price_to_screen(price, 640.0, 42.0, 1.7, 0.2, 125.0);
        let actual = viewport.value_to_coordinate(price, 0.0, 640.0).unwrap();
        assert!((actual - expected).abs() < 1e-10);
        let restored = viewport.coordinate_to_value(expected, 0.0, 640.0).unwrap();
        assert!((restored - price).abs() < 1e-10);
    }

    #[test]
    fn inverted_axis_reverses_coordinate_direction() {
        let mut viewport = VerticalViewport::new();
        viewport.update_auto_range(90.0, 110.0);
        viewport.set_inverted(true);
        assert!(
            viewport.value_to_coordinate(90.0, 0.0, 100.0).unwrap()
                < viewport.value_to_coordinate(110.0, 0.0, 100.0).unwrap()
        );
    }

    #[test]
    fn cursor_anchored_zoom_and_pan_are_rejected_when_locked() {
        let mut viewport = VerticalViewport::new();
        viewport.set_locked(true);
        assert!(!viewport.zoom_to_at(2.0, 0.25));
        assert!(!viewport.pan_by_pixels(20.0, 100.0));
        assert_eq!(viewport.zoom(), 1.0);
        assert_eq!(viewport.offset(), 0.0);
    }

    #[test]
    fn percentage_scale_requires_a_valid_base() {
        let mut viewport = VerticalViewport::new();
        assert_eq!(
            viewport.set_scale_type(PriceScaleType::Percentage),
            Err(VerticalViewportError::MissingPercentageBase)
        );
        viewport.set_percentage_base(100.0).unwrap();
        viewport.set_scale_type(PriceScaleType::Percentage).unwrap();
        assert!((viewport.to_scale_value(110.0).unwrap() - 10.0).abs() < 1e-10);
        assert!((viewport.from_scale_value(10.0).unwrap() - 110.0).abs() < 1e-10);
    }

    #[test]
    fn invalid_inputs_do_not_mutate_state() {
        let mut viewport = VerticalViewport::new();
        let before = viewport;
        assert!(!viewport.update_auto_range(f64::NAN, 10.0));
        assert_eq!(
            viewport.set_margins(0.8, 0.1),
            Err(VerticalViewportError::InvalidMargins)
        );
        assert!(!viewport.set_zoom(f64::INFINITY));
        assert_eq!(viewport, before);
    }

    #[test]
    fn changing_scale_type_restores_auto_zoom_and_clears_offset() {
        let mut viewport = VerticalViewport::new();
        viewport.set_zoom(2.5);
        viewport.set_offset(0.75);
        assert_eq!(viewport.zoom(), 2.5);
        viewport
            .set_scale_type(PriceScaleType::Logarithmic)
            .unwrap();
        assert!((viewport.zoom() - 0.9).abs() < 1e-12);
        assert_eq!(viewport.offset(), 0.0);
        assert!(viewport.is_auto_scaled());
    }

    #[test]
    fn logarithmic_scale_round_trips_signed_values() {
        let mut viewport = VerticalViewport::new();
        viewport
            .set_scale_type(PriceScaleType::Logarithmic)
            .unwrap();
        assert!(viewport.update_auto_range(-1_000.0, 1_000.0));
        for value in [-1_000.0, -125.0, -2.5, 0.0, 1.0, 2.5, 10.0, 125.0, 1_000.0] {
            let y = viewport.value_to_coordinate(value, 0.0, 600.0).unwrap();
            let restored = viewport.coordinate_to_value(y, 0.0, 600.0).unwrap();
            assert!((restored - value).abs() <= value.abs().max(1.0) * 1e-10);
        }
        assert!(viewport.value_to_coordinate(-10.0, 0.0, 600.0).is_some());
    }

    #[test]
    fn percentage_scale_round_trips_prices_around_its_base() {
        let mut viewport = VerticalViewport::new();
        viewport.set_percentage_base(200.0).unwrap();
        viewport.set_scale_type(PriceScaleType::Percentage).unwrap();
        assert!(viewport.update_auto_range(150.0, 250.0));
        for value in [150.0, 175.0, 200.0, 225.0, 250.0] {
            let y = viewport.value_to_coordinate(value, 0.0, 400.0).unwrap();
            let restored = viewport.coordinate_to_value(y, 0.0, 400.0).unwrap();
            assert!((restored - value).abs() < 1e-9);
        }
    }

    #[test]
    fn cursor_anchored_zoom_preserves_the_value_at_the_anchor() {
        let mut viewport = VerticalViewport::new();
        assert!(viewport.update_auto_range(80.0, 120.0));
        let anchor = 0.27;
        let before_y = anchor * 500.0;
        let before = viewport.coordinate_to_value(before_y, 0.0, 500.0).unwrap();
        assert!(viewport.zoom_to_at(2.4, anchor));
        let after = viewport.coordinate_to_value(before_y, 0.0, 500.0).unwrap();
        assert!((before - after).abs() < 1e-9);
        assert!(!viewport.is_auto_scaled());
    }

    #[test]
    fn pixel_pan_moves_the_visible_range_in_the_expected_direction() {
        let mut viewport = VerticalViewport::new();
        assert!(viewport.update_auto_range(80.0, 120.0));
        let before = viewport.coordinate_to_value(250.0, 0.0, 500.0).unwrap();
        assert!(viewport.pan_by_pixels(40.0, 500.0));
        let after = viewport.coordinate_to_value(250.0, 0.0, 500.0).unwrap();
        assert!(after < before);
        assert!(!viewport.is_auto_scaled());
    }

    #[test]
    fn invalid_reference_and_zoom_limits_are_rejected_atomically() {
        let mut viewport = VerticalViewport::new();
        let before = viewport;
        assert!(!viewport.set_reference(0.0, 10.0));
        assert!(viewport.set_zoom_limits(0.0, 2.0).is_err());
        assert!(viewport.set_zoom_limits(1.0, 0.5).is_err());
        assert_eq!(viewport, before);
    }

    #[test]
    fn reset_restores_all_vertical_state() {
        let mut viewport = VerticalViewport::new();
        viewport.set_zoom(2.0);
        viewport.set_offset(3.0);
        viewport.set_locked(true);
        viewport.set_inverted(true);
        viewport.reset();
        assert_eq!(viewport, VerticalViewport::new());
    }
}
