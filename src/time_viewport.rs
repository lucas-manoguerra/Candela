use crate::logical_range::LogicalRange;
use crate::time_scale::TimeScale;

const DEFAULT_MIN_ZOOM: f64 = 0.1;
const DEFAULT_MAX_ZOOM: f64 = 10.0;
const MAX_CANDLE_ZOOM: f64 = 5.0;
pub const CANDLE_SPACING_BASE: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeViewport {
    zoom: f64,
    offset: f64,
    min_zoom: f64,
    max_zoom: f64,
}

impl TimeViewport {
    pub fn new() -> Self {
        Self {
            zoom: 1.0,
            offset: 0.0,
            min_zoom: DEFAULT_MIN_ZOOM,
            max_zoom: DEFAULT_MAX_ZOOM,
        }
    }

    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    pub fn offset(&self) -> f64 {
        self.offset
    }

    pub fn min_zoom(&self) -> f64 {
        self.min_zoom
    }

    pub fn max_zoom(&self) -> f64 {
        self.max_zoom
    }

    pub fn spacing(&self) -> f64 {
        CANDLE_SPACING_BASE * self.zoom
    }

    pub fn set_zoom_limits(&mut self, min_zoom: f64, max_zoom: f64) {
        if !min_zoom.is_finite() || !max_zoom.is_finite() || min_zoom <= 0.0 || max_zoom < min_zoom
        {
            return;
        }
        self.min_zoom = min_zoom;
        self.max_zoom = max_zoom;
        self.zoom = self.zoom.clamp(min_zoom, max_zoom);
    }

    pub fn reset(&mut self) {
        self.zoom = 1.0;
        self.offset = 0.0;
    }

    pub fn set_zoom(&mut self, zoom: f64) {
        if zoom.is_finite() && zoom > 0.0 {
            self.zoom = zoom.clamp(self.min_zoom, self.max_zoom);
        }
    }

    pub fn set_offset(&mut self, offset: f64) {
        if offset.is_finite() {
            self.offset = offset;
        }
    }

    pub fn pan(&mut self, delta_pixels: f64) {
        if delta_pixels.is_finite() {
            self.offset += delta_pixels / self.spacing();
        }
    }

    pub fn zoom_to_at(&mut self, zoom: f64, anchor_fraction: f64, screen_width: f64) -> bool {
        if !zoom.is_finite()
            || zoom <= 0.0
            || !anchor_fraction.is_finite()
            || !screen_width.is_finite()
            || screen_width <= 0.0
        {
            return false;
        }
        let next_zoom = zoom.clamp(self.min_zoom, self.max_zoom);
        if next_zoom == self.zoom {
            return false;
        }
        let anchor_px = anchor_fraction.clamp(0.0, 1.0) * screen_width;
        let from_center = anchor_px - screen_width / 2.0;
        self.offset += (from_center / CANDLE_SPACING_BASE) * (1.0 / next_zoom - 1.0 / self.zoom);
        self.zoom = next_zoom;
        true
    }

    pub fn logical_to_screen(&self, logical_index: f64, screen_width: f64) -> f64 {
        if !logical_index.is_finite() || !screen_width.is_finite() || screen_width <= 0.0 {
            return screen_width / 2.0;
        }
        screen_width / 2.0 + (logical_index + self.offset) * self.spacing()
    }

    pub fn screen_to_logical(&self, screen_x: f64, screen_width: f64) -> f64 {
        if !screen_x.is_finite() || !screen_width.is_finite() || screen_width <= 0.0 {
            return 0.0;
        }
        (screen_x - screen_width / 2.0) / self.spacing() - self.offset
    }

    pub fn visible_range(&self, screen_width: f64) -> Option<LogicalRange> {
        if !screen_width.is_finite() || screen_width <= 0.0 {
            return None;
        }
        LogicalRange::new(
            self.screen_to_logical(0.0, screen_width),
            self.screen_to_logical(screen_width, screen_width),
        )
    }

    pub fn time_to_screen(
        &self,
        timestamp_ms: i64,
        time_scale: &TimeScale,
        screen_width: f64,
    ) -> Option<f64> {
        if !screen_width.is_finite() || screen_width <= 0.0 {
            return None;
        }
        let logical_index = time_scale.time_to_logical(timestamp_ms)?;
        let coordinate = self.logical_to_screen(logical_index, screen_width);
        coordinate.is_finite().then_some(coordinate)
    }

    pub fn screen_to_time(
        &self,
        screen_x: f64,
        screen_width: f64,
        time_scale: &TimeScale,
    ) -> Option<i64> {
        if !screen_x.is_finite() || !screen_width.is_finite() || screen_width <= 0.0 {
            return None;
        }
        let logical_index = self.screen_to_logical(screen_x, screen_width);
        let stable_index = (logical_index * 1_000_000.0).round() / 1_000_000.0;
        time_scale.logical_to_time_point(stable_index.ceil())
    }

    pub fn visible_time_range(
        &self,
        screen_width: f64,
        time_scale: &TimeScale,
    ) -> Option<(i64, i64)> {
        self.visible_range(screen_width)?
            .to_strict_time_range(time_scale)
    }

    pub fn fit_logical_range(&mut self, first: f64, last: f64, screen_width: f64) -> bool {
        if !first.is_finite()
            || !last.is_finite()
            || first < 0.0
            || last < first
            || !screen_width.is_finite()
            || screen_width <= 0.0
        {
            return false;
        }
        let span = last - first;
        let desired_spacing = if span <= f64::EPSILON {
            CANDLE_SPACING_BASE
        } else {
            screen_width * 0.90 / span
        };
        let previous = (self.zoom, self.offset);
        self.set_zoom(desired_spacing / CANDLE_SPACING_BASE);
        self.offset = -(first + span / 2.0);
        previous != (self.zoom, self.offset)
    }

    pub fn fit_content(&mut self, logical_count: usize, screen_width: f64) -> bool {
        logical_count > 0 && self.fit_logical_range(0.0, (logical_count - 1) as f64, screen_width)
    }

    pub fn center_on_logical(&mut self, logical_index: f64) -> bool {
        if !logical_index.is_finite() {
            return false;
        }
        let next_offset = -logical_index;
        if self.offset == next_offset {
            return false;
        }
        self.offset = next_offset;
        true
    }

    pub fn clamp_pan_to_data(&mut self, data_len: usize, screen_width: f64, margin_ratio: f64) {
        if data_len == 0 || !screen_width.is_finite() || screen_width <= 0.0 {
            return;
        }
        let spacing = self.spacing();
        if !spacing.is_finite() || spacing <= 0.0 {
            return;
        }
        let margin = screen_width * margin_ratio;
        let min_offset = (margin - screen_width / 2.0) / spacing;
        let max_offset =
            (screen_width - margin - screen_width / 2.0 - (data_len as f64 - 1.0) * spacing)
                / spacing;
        if min_offset <= max_offset {
            self.offset = self.offset.clamp(min_offset, max_offset);
        }
    }

    pub fn clamp_zoom_to_data(&mut self, data_len: usize) {
        if data_len > 0 {
            let max_zoom = self.max_zoom.min(MAX_CANDLE_ZOOM);
            if self.min_zoom <= max_zoom {
                self.zoom = self.zoom.clamp(self.min_zoom, max_zoom);
            }
        }
    }
}

impl Default for TimeViewport {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logical_and_screen_coordinates_are_inverse() {
        let mut viewport = TimeViewport::new();
        viewport.set_zoom(2.4);
        viewport.set_offset(-3.25);
        for logical in [-4.0, 0.0, 0.5, 19.75, 100.0] {
            let screen = viewport.logical_to_screen(logical, 1280.0);
            assert!((viewport.screen_to_logical(screen, 1280.0) - logical).abs() < 1e-10);
        }
    }

    #[test]
    fn cursor_anchored_zoom_preserves_the_logical_position() {
        let mut viewport = TimeViewport::new();
        viewport.set_zoom(1.5);
        viewport.set_offset(8.0);
        let anchor = 0.37;
        let before = viewport.screen_to_logical(1200.0 * anchor, 1200.0);
        assert!(viewport.zoom_to_at(2.2, anchor, 1200.0));
        let after = viewport.screen_to_logical(1200.0 * anchor, 1200.0);
        assert!((before - after).abs() < 1e-10);
    }

    #[test]
    fn resize_does_not_change_logical_center_or_bar_spacing() {
        let mut viewport = TimeViewport::new();
        viewport.set_offset(-12.5);
        viewport.set_zoom(1.75);
        let center = viewport.screen_to_logical(500.0, 1000.0);
        let spacing = viewport.spacing();
        assert_eq!(viewport.screen_to_logical(400.0, 800.0), center);
        assert_eq!(viewport.spacing(), spacing);
    }

    #[test]
    fn time_and_screen_coordinates_round_trip_through_shared_time_scale() {
        let mut time_scale = TimeScale::new();
        time_scale.rebuild([0, 60_000, 3_600_000, 3_660_000]);
        let mut viewport = TimeViewport::new();
        viewport.set_zoom(2.0);
        viewport.center_on_logical(2.0);

        let screen = viewport
            .time_to_screen(3_600_000, &time_scale, 800.0)
            .unwrap();
        assert!((screen - 400.0).abs() < 1e-10);
        assert_eq!(
            viewport.screen_to_time(screen, 800.0, &time_scale),
            Some(3_600_000)
        );
    }

    #[test]
    fn screen_to_time_selects_the_next_time_scale_point_at_fractional_positions() {
        let mut time_scale = TimeScale::new();
        time_scale.rebuild([0, 60_000, 3_600_000]);
        let mut viewport = TimeViewport::new();
        viewport.set_zoom(2.0);
        viewport.center_on_logical(1.0);

        let screen = viewport.logical_to_screen(1.25, 800.0);
        assert_eq!(
            viewport.screen_to_time(screen, 800.0, &time_scale),
            Some(3_600_000)
        );
    }

    #[test]
    fn visible_time_range_uses_strict_bar_bounds_not_interpolated_timestamps() {
        let mut time_scale = TimeScale::new();
        time_scale.rebuild([0, 60_000, 3_600_000]);
        let mut viewport = TimeViewport::new();
        viewport.set_zoom(10.0);
        viewport.set_offset(-0.25);

        assert_eq!(
            viewport.visible_time_range(500.0, &time_scale),
            Some((0, 3_600_000))
        );
    }

    #[test]
    fn temporal_coordinate_conversion_does_not_extrapolate_outside_data() {
        let mut time_scale = TimeScale::new();
        time_scale.rebuild([10, 20, 30]);
        let viewport = TimeViewport::new();

        assert_eq!(viewport.time_to_screen(9, &time_scale, 800.0), None);
        assert_eq!(viewport.time_to_screen(15, &time_scale, 800.0), None);
        assert_eq!(viewport.time_to_screen(31, &time_scale, 800.0), None);
        assert_eq!(viewport.screen_to_time(0.0, 800.0, &time_scale), None);
    }

    #[test]
    fn empty_time_scale_has_no_time_coordinates_or_visible_time_range() {
        let time_scale = TimeScale::new();
        let viewport = TimeViewport::new();

        assert_eq!(viewport.time_to_screen(10, &time_scale, 800.0), None);
        assert_eq!(viewport.screen_to_time(400.0, 800.0, &time_scale), None);
        assert_eq!(viewport.visible_time_range(800.0, &time_scale), None);
    }

    #[test]
    fn one_point_time_scale_returns_only_its_existing_timestamp() {
        let mut time_scale = TimeScale::new();
        time_scale.rebuild([42]);
        let mut viewport = TimeViewport::new();
        viewport.center_on_logical(0.0);

        assert_eq!(
            viewport.visible_time_range(800.0, &time_scale),
            Some((42, 42))
        );
        assert_eq!(viewport.screen_to_time(400.0, 800.0, &time_scale), Some(42));
    }

    #[test]
    fn visible_time_range_clips_logical_view_to_available_timestamps() {
        let mut time_scale = TimeScale::new();
        time_scale.rebuild([0, 60_000, 3_600_000, 3_660_000]);
        let mut viewport = TimeViewport::new();
        viewport.set_zoom(10.0);

        assert_eq!(
            viewport.visible_time_range(800.0, &time_scale),
            Some((0, 3_600_000))
        );
    }

    #[test]
    fn fitting_and_centering_preserve_fractional_logical_positions() {
        let mut viewport = TimeViewport::new();
        assert!(viewport.fit_content(100, 1000.0));
        assert!((viewport.logical_to_screen(0.0, 1000.0) - 50.0).abs() < 1e-8);
        assert!(viewport.center_on_logical(42.5));
        assert!((viewport.logical_to_screen(42.5, 800.0) - 400.0).abs() < 1e-8);
    }

    #[test]
    fn horizontal_pan_moves_the_logical_view_by_pixel_delta() {
        let mut viewport = TimeViewport::new();
        viewport.pan(40.0);
        assert_eq!(viewport.offset(), 2.0);
        assert_eq!(viewport.logical_to_screen(0.0, 800.0), 440.0);
    }

    #[test]
    fn data_zoom_limit_does_not_change_configured_zoom_limits() {
        let mut viewport = TimeViewport::new();
        viewport.set_zoom(8.0);
        viewport.clamp_zoom_to_data(20);
        assert_eq!(viewport.zoom(), 5.0);
        assert_eq!(viewport.max_zoom(), 10.0);
    }

    #[test]
    fn reset_restores_default_horizontal_state_without_changing_limits() {
        let mut viewport = TimeViewport::new();
        viewport.set_zoom_limits(0.5, 8.0);
        viewport.set_zoom(3.0);
        viewport.set_offset(-12.0);
        viewport.reset();
        assert_eq!(viewport.zoom(), 1.0);
        assert_eq!(viewport.offset(), 0.0);
        assert_eq!(viewport.min_zoom(), 0.5);
        assert_eq!(viewport.max_zoom(), 8.0);
    }

    #[test]
    fn visible_range_keeps_fractional_and_out_of_data_logical_bounds() {
        let mut viewport = TimeViewport::new();
        viewport.set_zoom(2.0);
        viewport.set_offset(24.25);
        let range = viewport.visible_range(800.0).unwrap();
        assert!(range.from() < 0.0);
        assert!(range.to() < 0.0);
    }

    #[test]
    fn invalid_operations_do_not_mutate_state() {
        let mut viewport = TimeViewport::new();
        let before = viewport;
        assert!(!viewport.zoom_to_at(f64::NAN, 0.5, 1000.0));
        assert!(!viewport.fit_logical_range(-1.0, 1.0, 1000.0));
        assert_eq!(viewport, before);
    }
}
