//! Coordinate-space types and transformations between chart and screen geometry.

#[cfg(test)]
pub const CANDLE_BODY_WIDTH_RATIO: f64 = 0.6;

#[cfg(test)]
pub fn candle_spacing(zoom_level: f64) -> f64 {
    crate::horizontal_viewport::DEFAULT_BAR_SPACING * zoom_level
}

#[cfg(test)]
pub fn candle_body_width(zoom_level: f64) -> f64 {
    candle_spacing(zoom_level) * CANDLE_BODY_WIDTH_RATIO
}

#[cfg(test)]
pub fn price_to_screen(
    price: f64,
    screen_height: f64,
    price_range: f64,
    zoom_level: f64,
    offset_y: f64,
    center_price: f64,
) -> f64 {
    let center_y = screen_height / 2.0;
    let pixels_per_unit = screen_height / price_range * zoom_level;
    let relative_price = price - center_price - offset_y * price_range;
    center_y - relative_price * pixels_per_unit
}

#[cfg(test)]
pub fn screen_y_to_price(
    screen_y: f64,
    screen_height: f64,
    price_range: f64,
    zoom_level: f64,
    offset_y: f64,
    center_price: f64,
) -> f64 {
    let center_y = screen_height / 2.0;
    let pixels_per_unit = screen_height / price_range * zoom_level;
    let relative_price = (center_y - screen_y) / pixels_per_unit;
    center_price + offset_y * price_range + relative_price
}

#[cfg(test)]
pub fn validate_price_range(min: f64, max: f64) -> Option<f64> {
    if !min.is_finite() || !max.is_finite() {
        return None;
    }
    let range = max - min;
    if !range.is_finite() || range == 0.0 {
        return None;
    }
    Some(range)
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// A two-dimensional point measured in screen pixels.
#[allow(missing_docs)]
pub struct ScreenPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// A two-dimensional point in chart plot coordinates.
#[allow(missing_docs)]
pub struct ChartPoint {
    pub x: f64,
    pub y: f64,
}

pub fn screen_to_chart_point(screen: ScreenPoint, left: f64, top: f64) -> ChartPoint {
    ChartPoint {
        x: screen.x - left,
        y: screen.y - top,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// A logical data index and market price resolved from a chart coordinate.
#[allow(missing_docs)]
pub struct DataPoint {
    pub index: f64,
    pub price: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Inclusive integer data-index bounds intersecting the visible plot range.
#[allow(missing_docs)]
pub struct VisibleRange {
    pub first: usize,
    pub last: usize,
}

impl VisibleRange {
    /// Creates an empty visible range.
    pub fn empty() -> Self {
        Self { first: 1, last: 0 }
    }

    /// Creates an inclusive visible range from its first and last data indices.
    pub fn new(first: usize, last: usize) -> Self {
        Self { first, last }
    }

    /// Returns whether this range contains no data indices.
    pub fn is_empty(&self) -> bool {
        self.first > self.last
    }

    /// Returns the number of data indices in this inclusive range.
    pub fn len(&self) -> usize {
        if self.is_empty() {
            0
        } else {
            self.last - self.first + 1
        }
    }
}

impl Default for VisibleRange {
    fn default() -> Self {
        Self::empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_range_empty_is_empty() {
        let range = VisibleRange::empty();
        assert!(range.is_empty());
        assert_eq!(range.len(), 0);
        assert_eq!((range.first, range.last), (1, 0));
    }

    #[test]
    fn visible_range_default_is_empty() {
        let range = VisibleRange::default();
        assert!(range.is_empty());
        assert_eq!(range.len(), 0);
    }

    #[test]
    fn visible_range_new_reports_length() {
        let range = VisibleRange::new(10, 20);
        assert!(!range.is_empty());
        assert_eq!(range.len(), 11);
    }

    #[test]
    fn visible_range_single_candle() {
        let range = VisibleRange::new(5, 5);
        assert!(!range.is_empty());
        assert_eq!(range.len(), 1);
    }

    #[test]
    fn visible_range_zero_zero_is_not_empty() {
        let range = VisibleRange::new(0, 0);
        assert!(!range.is_empty());
        assert_eq!(range.len(), 1);
    }

    #[test]
    fn screen_to_chart_point_translates_screen_origin() {
        let point = screen_to_chart_point(ScreenPoint { x: 150.0, y: 90.0 }, 100.0, 40.0);
        assert_eq!(point, ChartPoint { x: 50.0, y: 50.0 });
    }

    #[test]
    fn candle_body_width_tracks_shared_bar_spacing() {
        assert_eq!(
            candle_body_width(1.0),
            crate::horizontal_viewport::DEFAULT_BAR_SPACING * 0.6
        );
    }

    #[test]
    fn price_transform_round_trip_preserves_price() {
        let price = 125.0;
        let y = price_to_screen(price, 800.0, 50.0, 1.5, 0.2, 100.0);
        let restored = screen_y_to_price(y, 800.0, 50.0, 1.5, 0.2, 100.0);
        assert!((restored - price).abs() < 1e-10);
    }

    #[test]
    fn validate_price_range_rejects_degenerate_and_non_finite_values() {
        assert_eq!(validate_price_range(10.0, 10.0), None);
        assert_eq!(validate_price_range(f64::NAN, 20.0), None);
        assert_eq!(validate_price_range(10.0, f64::INFINITY), None);
        assert_eq!(validate_price_range(10.0, 20.0), Some(10.0));
    }
}
