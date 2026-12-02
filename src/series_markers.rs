//! Series marker data, validation, and marker-plugin configuration.

use std::collections::BTreeSet;

use crate::RenderColor;

/// Built-in marker shapes supported by Lightweight Charts v5.3.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SeriesMarkerShape {
    /// A circular marker.
    Circle,
    /// A square marker.
    Square,
    /// An upward-pointing arrow.
    ArrowUp,
    /// A downward-pointing arrow.
    ArrowDown,
}

/// Position of a marker relative to its series data point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SeriesMarkerPosition {
    /// Place the marker above the bar.
    AboveBar,
    /// Place the marker below the bar.
    BelowBar,
    /// Place the marker inside the bar.
    InBar,
    /// Place the marker at the top of an explicit price.
    AtPriceTop,
    /// Place the marker at the bottom of an explicit price.
    AtPriceBottom,
    /// Place the marker at the middle of an explicit price.
    AtPriceMiddle,
}

impl SeriesMarkerPosition {
    /// Returns whether this position requires an explicit price.
    pub const fn requires_price(self) -> bool {
        matches!(
            self,
            Self::AtPriceTop | Self::AtPriceBottom | Self::AtPriceMiddle
        )
    }
}

/// Visual stacking order for a series marker collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SeriesMarkerZOrder {
    /// Draw markers together with their owning series.
    #[default]
    Normal,
    /// Draw markers above all series but below top-layer primitives.
    AboveSeries,
    /// Draw markers in the topmost primitive layer.
    Top,
}

/// Validation failures when constructing a series marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesMarkerError {
    /// Marker size must be finite and non-negative.
    InvalidSize,
    /// An explicit marker price must be finite.
    NonFinitePrice,
    /// Price-relative marker positions require an explicit price.
    MissingPrice,
    /// Bar-relative marker positions cannot carry a separate explicit price.
    UnexpectedPrice,
}

impl std::fmt::Display for SeriesMarkerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSize => formatter.write_str("marker size must be finite and non-negative"),
            Self::NonFinitePrice => formatter.write_str("marker price must be finite"),
            Self::MissingPrice => {
                formatter.write_str("price-relative marker positions require a price")
            }
            Self::UnexpectedPrice => {
                formatter.write_str("bar-relative marker positions cannot include a price")
            }
        }
    }
}

impl std::error::Error for SeriesMarkerError {}
/// One marker anchored to a timestamp in a chart series.
///
/// The timestamp uses UTC milliseconds, matching the chart model's time scale.
/// Marker timestamps are resolved against the owning series when scene geometry
/// is composed.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesMarker {
    timestamp_ms: i64,
    position: SeriesMarkerPosition,
    shape: SeriesMarkerShape,
    color: RenderColor,
    id: Option<String>,
    text: Option<String>,
    size: f64,
    price: Option<f64>,
}

impl SeriesMarker {
    /// Creates a marker with default size 1.0.
    ///
    /// Price-relative positions require a finite price. Bar-relative positions
    /// must not include a separate explicit price.
    pub fn new(
        timestamp_ms: i64,
        position: SeriesMarkerPosition,
        shape: SeriesMarkerShape,
        color: RenderColor,
        price: Option<f64>,
    ) -> Result<Self, SeriesMarkerError> {
        if position.requires_price() && price.is_none() {
            return Err(SeriesMarkerError::MissingPrice);
        }
        if !position.requires_price() && price.is_some() {
            return Err(SeriesMarkerError::UnexpectedPrice);
        }
        if price.is_some_and(|value| !value.is_finite()) {
            return Err(SeriesMarkerError::NonFinitePrice);
        }
        Ok(Self {
            timestamp_ms,
            position,
            shape,
            color,
            id: None,
            text: None,
            size: 1.0,
            price,
        })
    }

    /// Returns the UTC timestamp in milliseconds.
    pub const fn timestamp_ms(&self) -> i64 {
        self.timestamp_ms
    }

    /// Returns the marker position.
    pub const fn position(&self) -> SeriesMarkerPosition {
        self.position
    }

    /// Returns the marker shape.
    pub const fn shape(&self) -> SeriesMarkerShape {
        self.shape
    }

    /// Returns the marker color.
    pub const fn color(&self) -> RenderColor {
        self.color
    }

    /// Returns the optional caller-defined marker identity.
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// Returns the optional marker text.
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// Returns the marker size. The default is 1.0.
    pub const fn size(&self) -> f64 {
        self.size
    }

    /// Returns the optional explicit marker price.
    pub const fn price(&self) -> Option<f64> {
        self.price
    }

    /// Sets the optional caller-defined marker identity.
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Sets optional text displayed alongside the marker.
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Sets a finite non-negative marker size. A size of zero suppresses the glyph.
    pub fn with_size(mut self, size: f64) -> Result<Self, SeriesMarkerError> {
        if !size.is_finite() || size < 0.0 {
            return Err(SeriesMarkerError::InvalidSize);
        }
        self.size = size;
        Ok(self)
    }
}

/// Configuration shared by all markers attached to one series.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeriesMarkersOptions {
    auto_scale: bool,
    z_order: SeriesMarkerZOrder,
}

impl Default for SeriesMarkersOptions {
    fn default() -> Self {
        Self {
            auto_scale: true,
            z_order: SeriesMarkerZOrder::Normal,
        }
    }
}

impl SeriesMarkersOptions {
    /// Creates marker options with the upstream defaults.
    pub const fn new() -> Self {
        Self {
            auto_scale: true,
            z_order: SeriesMarkerZOrder::Normal,
        }
    }

    /// Returns whether autoscaling should reserve space for marker geometry.
    pub const fn auto_scale(self) -> bool {
        self.auto_scale
    }

    /// Returns the visual stacking order.
    pub const fn z_order(self) -> SeriesMarkerZOrder {
        self.z_order
    }

    /// Sets whether autoscaling should reserve space for marker geometry.
    pub const fn with_auto_scale(mut self, auto_scale: bool) -> Self {
        self.auto_scale = auto_scale;
        self
    }

    /// Sets the visual stacking order.
    pub const fn with_z_order(mut self, z_order: SeriesMarkerZOrder) -> Self {
        self.z_order = z_order;
        self
    }
}

/// Marker collection and shared options owned by one series.
///
/// Replacing markers is atomic: the previous list remains unchanged until the
/// replacement iterator has been fully collected.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SeriesMarkers {
    markers: Vec<SeriesMarker>,
    options: SeriesMarkersOptions,
}

impl SeriesMarkers {
    /// Creates an empty marker collection with default options.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the marker list while preserving the collection options.
    pub fn set_markers<I>(&mut self, markers: I)
    where
        I: IntoIterator<Item = SeriesMarker>,
    {
        let replacement = markers.into_iter().collect();
        self.markers = replacement;
    }

    /// Returns the current marker list in caller-provided order.
    pub fn markers(&self) -> &[SeriesMarker] {
        &self.markers
    }

    /// Returns the shared options for this marker collection.
    pub const fn options(&self) -> SeriesMarkersOptions {
        self.options
    }

    /// Calculates pixel margins for markers whose timestamps exist in the owner series.
    ///
    /// The returned tuple is above/below. Stacked glyphs at the same timestamp are
    /// measured by their cumulative rendered extent. Timestamps need not be sorted.
    pub fn auto_scale_margins_for_timestamps(
        &self,
        bar_spacing: f64,
        series_timestamps: &[i64],
    ) -> Option<(f64, f64)> {
        if !self.options.auto_scale
            || self.markers.is_empty()
            || !bar_spacing.is_finite()
            || bar_spacing <= 0.0
        {
            return None;
        }

        let clamped_spacing = bar_spacing.clamp(12.0, 30.0);
        let odd = |value: f64| {
            let rounded = value.ceil();
            if rounded.rem_euclid(2.0) == 0.0 {
                rounded + 1.0
            } else {
                rounded
            }
        };
        let even = |value: f64| {
            let rounded = value.ceil();
            if rounded.rem_euclid(2.0) == 0.0 {
                rounded
            } else {
                rounded + 1.0
            }
        };
        let shape_margin = odd(clamped_spacing * 0.1).max(3.0);
        let marker_height = even(odd(clamped_spacing));
        let single_marker_margin = marker_height * 1.5 + shape_margin * 2.0;
        let available_timestamps = series_timestamps.iter().copied().collect::<BTreeSet<_>>();
        let mut ordered = self.markers.iter().collect::<Vec<_>>();
        ordered.sort_by_key(|marker| marker.timestamp_ms());

        let mut above = 0.0_f64;
        let mut below = 0.0_f64;
        let mut above_stack = shape_margin;
        let mut below_stack = shape_margin;
        let mut current_timestamp = None;
        let mut has_in_bar = false;
        let mut has_renderable_marker = false;

        for marker in ordered {
            if current_timestamp != Some(marker.timestamp_ms()) {
                current_timestamp = Some(marker.timestamp_ms());
                above_stack = shape_margin;
                below_stack = shape_margin;
            }
            if !available_timestamps.contains(&marker.timestamp_ms())
                || (marker.size() == 0.0 && marker.text().is_none_or(str::is_empty))
            {
                continue;
            }
            has_renderable_marker = true;
            let base_size = marker_height * marker.size();
            let coefficient = match marker.shape() {
                SeriesMarkerShape::Circle => 0.8,
                SeriesMarkerShape::Square => 0.7,
                SeriesMarkerShape::ArrowUp | SeriesMarkerShape::ArrowDown => 1.0,
            };
            let glyph_size = if base_size == 0.0 {
                0.0
            } else {
                odd(base_size.max(12.0) * coefficient)
            };
            let glyph_extent = (base_size + glyph_size) / 2.0;
            match marker.position() {
                SeriesMarkerPosition::AboveBar => {
                    above = above.max(above_stack + glyph_extent);
                    above_stack += base_size + shape_margin;
                }
                SeriesMarkerPosition::BelowBar => {
                    below = below.max(below_stack + glyph_extent);
                    below_stack += base_size + shape_margin;
                }
                SeriesMarkerPosition::InBar => has_in_bar = true,
                SeriesMarkerPosition::AtPriceTop
                | SeriesMarkerPosition::AtPriceBottom
                | SeriesMarkerPosition::AtPriceMiddle => {}
            }
        }

        if !has_renderable_marker {
            return None;
        }
        if has_in_bar {
            if above == 0.0 {
                above = (single_marker_margin / 2.0).ceil();
            }
            if below == 0.0 {
                below = (single_marker_margin / 2.0).ceil();
            }
        }
        Some((above, below))
    }

    /// Calculates pixel margins using the timestamps referenced by this collection.
    /// Prefer [`Self::auto_scale_margins_for_timestamps`] when the owner series is
    /// available so orphaned markers do not reserve viewport space.
    pub fn auto_scale_margins(&self, bar_spacing: f64) -> Option<(f64, f64)> {
        let timestamps = self
            .markers
            .iter()
            .map(SeriesMarker::timestamp_ms)
            .collect::<Vec<_>>();
        self.auto_scale_margins_for_timestamps(bar_spacing, &timestamps)
    }
    /// Replaces the shared options for this marker collection.
    pub fn set_options(&mut self, options: SeriesMarkersOptions) {
        self.options = options;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChartModel;
    use crate::series::{CandlestickSeries, SeriesId};

    fn marker(
        timestamp_ms: i64,
        position: SeriesMarkerPosition,
    ) -> Result<SeriesMarker, SeriesMarkerError> {
        SeriesMarker::new(
            timestamp_ms,
            position,
            SeriesMarkerShape::Circle,
            RenderColor::GREEN,
            position.requires_price().then_some(42.0),
        )
    }

    #[test]
    fn marker_enums_cover_upstream_v5_3_values() {
        assert_eq!(
            [
                SeriesMarkerShape::Circle,
                SeriesMarkerShape::Square,
                SeriesMarkerShape::ArrowUp,
                SeriesMarkerShape::ArrowDown,
            ]
            .len(),
            4
        );
        assert_eq!(
            [
                SeriesMarkerPosition::AboveBar,
                SeriesMarkerPosition::BelowBar,
                SeriesMarkerPosition::InBar,
                SeriesMarkerPosition::AtPriceTop,
                SeriesMarkerPosition::AtPriceBottom,
                SeriesMarkerPosition::AtPriceMiddle,
            ]
            .iter()
            .filter(|position| position.requires_price())
            .count(),
            3
        );
        assert_eq!(
            [
                SeriesMarkerZOrder::Normal,
                SeriesMarkerZOrder::AboveSeries,
                SeriesMarkerZOrder::Top,
            ]
            .len(),
            3
        );
    }

    #[test]
    fn marker_defaults_and_optional_fields_match_upstream_contract() {
        let configured = marker(1_700_000_000_000, SeriesMarkerPosition::AboveBar)
            .unwrap()
            .with_id("buy-1")
            .with_text("Buy")
            .with_size(1.5)
            .unwrap();
        assert_eq!(configured.timestamp_ms(), 1_700_000_000_000);
        assert_eq!(configured.position(), SeriesMarkerPosition::AboveBar);
        assert_eq!(configured.shape(), SeriesMarkerShape::Circle);
        assert_eq!(configured.color(), RenderColor::GREEN);
        assert_eq!(configured.id(), Some("buy-1"));
        assert_eq!(configured.text(), Some("Buy"));
        assert_eq!(configured.size(), 1.5);
        assert_eq!(configured.price(), None);

        let defaults = marker(1, SeriesMarkerPosition::BelowBar).unwrap();
        assert_eq!(defaults.size(), 1.0);
        assert_eq!(defaults.id(), None);
        assert_eq!(defaults.text(), None);
    }

    #[test]
    fn price_relative_markers_require_finite_prices() {
        for position in [
            SeriesMarkerPosition::AtPriceTop,
            SeriesMarkerPosition::AtPriceBottom,
            SeriesMarkerPosition::AtPriceMiddle,
        ] {
            assert_eq!(
                SeriesMarker::new(
                    1,
                    position,
                    SeriesMarkerShape::Square,
                    RenderColor::RED,
                    None
                )
                .unwrap_err(),
                SeriesMarkerError::MissingPrice,
            );
            for price in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                assert_eq!(
                    SeriesMarker::new(
                        1,
                        position,
                        SeriesMarkerShape::Square,
                        RenderColor::RED,
                        Some(price)
                    )
                    .unwrap_err(),
                    SeriesMarkerError::NonFinitePrice,
                );
            }
        }
    }

    #[test]
    fn marker_size_and_optional_price_reject_non_finite_values() {
        let base = marker(1, SeriesMarkerPosition::InBar).unwrap();
        assert_eq!(base.clone().with_size(0.0).unwrap().size(), 0.0);
        for size in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                base.clone().with_size(size).unwrap_err(),
                SeriesMarkerError::InvalidSize
            );
        }
        for price in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                SeriesMarker::new(
                    1,
                    SeriesMarkerPosition::AtPriceTop,
                    SeriesMarkerShape::Circle,
                    RenderColor::GREEN,
                    Some(price),
                )
                .unwrap_err(),
                SeriesMarkerError::NonFinitePrice,
            );
        }
        assert_eq!(
            SeriesMarker::new(
                1,
                SeriesMarkerPosition::AboveBar,
                SeriesMarkerShape::Circle,
                RenderColor::GREEN,
                Some(10.0),
            )
            .unwrap_err(),
            SeriesMarkerError::UnexpectedPrice,
        );
    }

    #[test]
    fn marker_options_default_to_autoscale_and_normal_z_order() {
        let options = SeriesMarkersOptions::default();
        assert!(options.auto_scale());
        assert_eq!(options.z_order(), SeriesMarkerZOrder::Normal);
        assert_eq!(
            options
                .with_auto_scale(false)
                .with_z_order(SeriesMarkerZOrder::Top),
            SeriesMarkersOptions {
                auto_scale: false,
                z_order: SeriesMarkerZOrder::Top
            }
        );
    }

    #[test]
    fn marker_collection_replaces_atomically_and_preserves_options() {
        let mut markers = SeriesMarkers::new();
        markers.set_options(
            SeriesMarkersOptions::new()
                .with_auto_scale(false)
                .with_z_order(SeriesMarkerZOrder::AboveSeries),
        );
        markers.set_markers([
            marker(2, SeriesMarkerPosition::AboveBar).unwrap(),
            marker(1, SeriesMarkerPosition::BelowBar).unwrap(),
        ]);
        assert_eq!(markers.markers().len(), 2);
        assert_eq!(markers.markers()[0].timestamp_ms(), 2);

        markers.set_markers([marker(3, SeriesMarkerPosition::InBar).unwrap()]);
        assert_eq!(markers.markers().len(), 1);
        assert_eq!(markers.markers()[0].timestamp_ms(), 3);
        assert!(!markers.options().auto_scale());
        assert_eq!(markers.options().z_order(), SeriesMarkerZOrder::AboveSeries);

        markers.set_markers([]);
        assert!(markers.markers().is_empty());
    }

    #[test]
    fn chart_model_keeps_marker_state_isolated_and_cleans_it_up_on_removal() {
        let first = SeriesId::new(11);
        let second = SeriesId::new(12);
        let mut model = ChartModel::new();
        model.add_series(CandlestickSeries::new(first)).unwrap();
        model.add_series(CandlestickSeries::new(second)).unwrap();

        model
            .set_series_markers(first, [marker(1, SeriesMarkerPosition::AboveBar).unwrap()])
            .unwrap();
        model
            .set_series_markers(second, [marker(2, SeriesMarkerPosition::BelowBar).unwrap()])
            .unwrap();
        assert_eq!(
            model.series_markers(first).unwrap().markers()[0].timestamp_ms(),
            1
        );
        assert_eq!(
            model.series_markers(second).unwrap().markers()[0].timestamp_ms(),
            2
        );

        model.clear_series_markers(first).unwrap();
        assert!(model.series_markers(first).is_none());
        assert!(model.series_markers(second).is_some());

        model
            .set_series_markers(first, [marker(3, SeriesMarkerPosition::InBar).unwrap()])
            .unwrap();
        model.remove_series(first).unwrap();
        assert!(model.series_markers(first).is_none());
        assert!(model.series_markers(second).is_some());
    }

    #[test]
    fn chart_model_stores_marker_options_independently_from_marker_data() {
        let id = SeriesId::new(19);
        let mut model = ChartModel::new();
        model.add_series(CandlestickSeries::new(id)).unwrap();

        let options = SeriesMarkersOptions::new()
            .with_auto_scale(false)
            .with_z_order(SeriesMarkerZOrder::Top);
        model.set_series_markers_options(id, options).unwrap();

        let markers = model.series_markers(id).unwrap();
        assert!(markers.markers().is_empty());
        assert_eq!(markers.options(), options);
    }
    #[test]
    fn autoscale_margins_match_upstream_positions_and_spacing_rounding() {
        let collection = |positions: &[SeriesMarkerPosition]| {
            let mut markers = SeriesMarkers::new();
            markers.set_markers(
                positions
                    .iter()
                    .map(|position| marker(1, *position).unwrap()),
            );
            markers
        };

        assert_eq!(collection(&[]).auto_scale_margins(20.0), None);
        assert_eq!(
            collection(&[SeriesMarkerPosition::AtPriceTop]).auto_scale_margins(20.0),
            Some((0.0, 0.0))
        );
        assert_eq!(
            collection(&[SeriesMarkerPosition::AboveBar]).auto_scale_margins(20.0),
            Some((23.5, 0.0))
        );
        assert_eq!(
            collection(&[SeriesMarkerPosition::BelowBar]).auto_scale_margins(20.0),
            Some((0.0, 23.5))
        );
        assert_eq!(
            collection(&[SeriesMarkerPosition::InBar]).auto_scale_margins(20.0),
            Some((20.0, 20.0))
        );
        assert_eq!(
            collection(&[
                SeriesMarkerPosition::AboveBar,
                SeriesMarkerPosition::BelowBar,
                SeriesMarkerPosition::AtPriceMiddle
            ])
            .auto_scale_margins(20.0),
            Some((23.5, 23.5))
        );
        assert_eq!(
            collection(&[SeriesMarkerPosition::AboveBar]).auto_scale_margins(0.0),
            None
        );
        assert_eq!(
            collection(&[SeriesMarkerPosition::AboveBar]).auto_scale_margins(100.0),
            Some((32.5, 0.0))
        );
        assert_eq!(
            collection(&[SeriesMarkerPosition::InBar]).auto_scale_margins(12.0),
            Some((14.0, 14.0))
        );
    }

    #[test]
    fn autoscale_margins_reserve_cumulative_stacked_marker_extent() {
        let mut markers = SeriesMarkers::new();
        markers.set_markers((0..4).map(|_| marker(1, SeriesMarkerPosition::AboveBar).unwrap()));
        assert_eq!(markers.auto_scale_margins(20.0), Some((98.5, 0.0)));
    }

    #[test]
    fn autoscale_margins_ignore_markers_without_rendered_glyph_or_owner_data() {
        let zero_size = marker(1, SeriesMarkerPosition::AboveBar)
            .unwrap()
            .with_size(0.0)
            .unwrap();
        let mut markers = SeriesMarkers::new();
        markers.set_markers([zero_size.clone()]);
        assert_eq!(markers.auto_scale_margins_for_timestamps(20.0, &[1]), None);

        let visible = marker(1, SeriesMarkerPosition::AboveBar).unwrap();
        markers.set_markers([visible]);
        assert_eq!(markers.auto_scale_margins_for_timestamps(20.0, &[2]), None);
        assert_eq!(
            markers.auto_scale_margins_for_timestamps(20.0, &[1]),
            Some((23.5, 0.0))
        );

        markers.set_markers([zero_size.with_text("entry")]);
        assert!(
            markers
                .auto_scale_margins_for_timestamps(20.0, &[1])
                .is_some()
        );
    }

    #[test]
    fn autoscale_margins_respect_disabled_option() {
        let mut collection = SeriesMarkers::new();
        collection.set_markers([marker(1, SeriesMarkerPosition::AboveBar).unwrap()]);
        collection.set_options(SeriesMarkersOptions::new().with_auto_scale(false));
        assert_eq!(collection.auto_scale_margins(20.0), None);
    }
    #[test]
    fn chart_model_rejects_unknown_series_without_mutating_marker_state() {
        let id = SeriesId::new(77);
        let mut model = ChartModel::new();
        let result =
            model.set_series_markers(id, [marker(1, SeriesMarkerPosition::AboveBar).unwrap()]);
        assert!(
            matches!(result, Err(crate::ChartModelError::UnknownSeriesId(unknown)) if unknown == id)
        );
        assert!(model.series_markers(id).is_none());
    }
}
