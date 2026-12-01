//! Price scale identity, modes, transforms, and logarithmic conversion.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Stable caller-defined identity for an explicit price scale.
pub struct PriceScaleId(u64);

impl PriceScaleId {
    /// Creates a price scale identifier from a caller-provided integer.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the integer value used to identify this scale.
    pub const fn value(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Signed logarithmic conversion parameters shared by price and coordinate transforms.
pub struct LogFormula {
    logical_offset: f64,
    coord_offset: f64,
}

impl LogFormula {
    /// Default logical offset used by the signed logarithmic transform.
    pub const DEFAULT_LOGICAL_OFFSET: f64 = 4.0;
    /// Default coordinate offset used by the signed logarithmic transform.
    pub const DEFAULT_COORD_OFFSET: f64 = 0.0001;
    /// Returns the default logarithmic conversion formula.
    pub const fn default_formula() -> Self {
        Self {
            logical_offset: Self::DEFAULT_LOGICAL_OFFSET,
            coord_offset: Self::DEFAULT_COORD_OFFSET,
        }
    }
    /// Derives a logarithmic formula suited to a finite visible price range.
    pub fn for_price_range(min: f64, max: f64) -> Option<Self> {
        if !min.is_finite() || !max.is_finite() || max < min {
            return None;
        }
        let diff = (max - min).abs();
        if !diff.is_finite() {
            return None;
        }
        if diff >= 1.0 || diff < 1e-15 {
            return Some(Self::default_formula());
        }
        let logical_offset = Self::DEFAULT_LOGICAL_OFFSET + diff.log10().abs().ceil();
        let coord_offset = 10.0_f64.powf(-logical_offset);
        (logical_offset.is_finite() && coord_offset.is_finite() && coord_offset > 0.0).then_some(
            Self {
                logical_offset,
                coord_offset,
            },
        )
    }
    /// Returns the additive offset in the logarithmic domain.
    pub const fn logical_offset(self) -> f64 {
        self.logical_offset
    }
    /// Returns the additive offset in the price domain.
    pub const fn coord_offset(self) -> f64 {
        self.coord_offset
    }
    /// Converts a signed market price into the logarithmic domain.
    pub fn to_log(self, price: f64) -> Option<f64> {
        if !price.is_finite() {
            return None;
        }
        let magnitude = price.abs();
        if magnitude < 1e-15 {
            return Some(0.0);
        }
        let transformed = (magnitude + self.coord_offset).log10() + self.logical_offset;
        let value = if price < 0.0 {
            -transformed
        } else {
            transformed
        };
        value.is_finite().then_some(value)
    }
    /// Converts a signed logarithmic coordinate back into a market price.
    pub fn from_log(self, logical: f64) -> Option<f64> {
        if !logical.is_finite() {
            return None;
        }
        let magnitude = logical.abs();
        if magnitude < 1e-15 {
            return Some(0.0);
        }
        let transformed = 10.0_f64.powf(magnitude - self.logical_offset) - self.coord_offset;
        let value = if logical < 0.0 {
            -transformed
        } else {
            transformed
        };
        value.is_finite().then_some(value)
    }
}

impl Default for LogFormula {
    fn default() -> Self {
        Self::default_formula()
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
/// Mathematical transform used to map market prices into scale coordinates.
pub enum PriceScaleType {
    #[default]
    /// Uses untransformed market prices.
    /// Uses linear price coordinates.
    Linear,
    /// Uses the signed logarithmic transform.
    Logarithmic,
    /// Expresses prices as percentage change from a positive base.
    /// Uses percentage coordinates relative to the configured base.
    Percentage,
}

impl PriceScaleType {
    /// Converts a market price into this scale type's coordinate domain.
    pub fn to_scale_value(self, price: f64, percentage_base: Option<f64>) -> Option<f64> {
        if !price.is_finite() {
            return None;
        }
        let value = match self {
            Self::Linear => price,
            Self::Logarithmic => return LogFormula::default_formula().to_log(price),
            Self::Percentage => {
                let base = percentage_base.filter(|base| base.is_finite() && *base > 0.0)?;
                (price / base - 1.0) * 100.0
            }
        };
        value.is_finite().then_some(value)
    }

    /// Converts a scale-domain value back into a market price.
    pub fn from_scale_value(self, value: f64, percentage_base: Option<f64>) -> Option<f64> {
        if !value.is_finite() {
            return None;
        }
        let price = match self {
            Self::Linear => value,
            Self::Logarithmic => return LogFormula::default_formula().from_log(value),
            Self::Percentage => {
                let base = percentage_base.filter(|base| base.is_finite() && *base > 0.0)?;
                base * (1.0 + value / 100.0)
            }
        };
        price.is_finite().then_some(price)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
/// Display mode applied to a price scale.
pub enum PriceScaleMode {
    #[default]
    /// Uses untransformed market prices.
    /// Uses linear price coordinates.
    Linear,
    /// Expresses prices as percentage change from a positive base.
    /// Uses percentage coordinates relative to the configured base.
    Percentage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
/// Placement policy for a price scale relative to the plot.
pub enum PriceScaleSide {
    /// Places the price axis on the left side of the plot.
    Left,
    #[default]
    /// Places the price axis on the right side of the plot.
    Right,
    /// Uses an independent scale without reserving a visible axis column.
    Overlay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Validation failures for a price range.
/// Validation failures for a price range.
#[allow(missing_docs)]
pub enum PriceScaleRangeError {
    NonFiniteValue,
    InvalidBounds,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Finite ordered market price bounds.
pub struct PriceScaleRange {
    min: f64,
    max: f64,
}

impl PriceScaleRange {
    /// Creates a finite ordered price range.
    pub fn new(min: f64, max: f64) -> Result<Self, PriceScaleRangeError> {
        if !min.is_finite() || !max.is_finite() {
            return Err(PriceScaleRangeError::NonFiniteValue);
        }
        if min > max {
            return Err(PriceScaleRangeError::InvalidBounds);
        }
        Ok(Self { min, max })
    }

    /// Returns the minimum market price.
    pub const fn min(self) -> f64 {
        self.min
    }

    /// Returns the maximum market price.
    pub const fn max(self) -> f64 {
        self.max
    }

    /// Returns the difference between the maximum and minimum prices.
    pub fn span(self) -> f64 {
        self.max - self.min
    }

    fn coordinate_bounds(self) -> Option<(f64, f64)> {
        let (min, max) = if self.min < self.max {
            (self.min, self.max)
        } else {
            let midpoint = self.min;
            let half_span = (midpoint.abs() * 0.002).max(1e-6) / 2.0;
            (midpoint - half_span, midpoint + half_span)
        };
        let span = max - min;
        (min.is_finite() && max.is_finite() && span.is_finite() && span > 0.0).then_some((min, max))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Errors returned when configuring or transforming a price scale.
/// Errors returned when configuring or transforming a price scale.
#[allow(missing_docs)]
pub enum PriceScaleError {
    InvalidPercentageBase,
    MissingPercentageBase,
    InvalidMargins,
    InvalidCoordinateBounds,
    InvalidRange,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Independent price-axis state, including range, mode, margins, and placement.
pub struct PriceScale {
    id: PriceScaleId,
    mode: PriceScaleMode,
    side: PriceScaleSide,
    range: PriceScaleRange,
    explicit_range: bool,
    percentage_base: Option<f64>,
    top_margin: f64,
    bottom_margin: f64,
    inverted: bool,
}

impl PriceScale {
    /// Default proportional margin reserved above and below the price range.
    pub const DEFAULT_MARGIN: f64 = 0.05;
    /// Maximum proportional margin accepted by a price scale.
    pub const MAX_MARGIN: f64 = 0.45;

    /// Creates an independent linear price scale with the supplied identity.
    pub fn new(id: PriceScaleId) -> Self {
        Self {
            id,
            mode: PriceScaleMode::Linear,
            side: PriceScaleSide::Right,
            range: PriceScaleRange { min: 0.0, max: 1.0 },
            explicit_range: false,
            percentage_base: None,
            top_margin: Self::DEFAULT_MARGIN,
            bottom_margin: Self::DEFAULT_MARGIN,
            inverted: false,
        }
    }

    /// Returns the stable identity of this price scale.
    pub const fn id(&self) -> PriceScaleId {
        self.id
    }

    /// Returns the current price scale mode.
    pub const fn mode(&self) -> PriceScaleMode {
        self.mode
    }

    /// Returns the side or overlay placement of this scale.
    pub const fn side(&self) -> PriceScaleSide {
        self.side
    }

    /// Returns the current market price range.
    pub const fn range(&self) -> PriceScaleRange {
        self.range
    }

    /// Returns the base price used by percentage mode, if configured.
    pub const fn percentage_base(&self) -> Option<f64> {
        self.percentage_base
    }

    /// Returns the top and bottom margins as fractions of the plot height.
    pub const fn margins(&self) -> (f64, f64) {
        (self.top_margin, self.bottom_margin)
    }

    /// Returns whether the vertical price direction is inverted.
    pub const fn inverted(&self) -> bool {
        self.inverted
    }

    /// Changes the scale mode and validates required percentage configuration.
    pub fn set_mode(&mut self, mode: PriceScaleMode) -> Result<(), PriceScaleError> {
        if mode == PriceScaleMode::Percentage && self.percentage_base.is_none() {
            return Err(PriceScaleError::MissingPercentageBase);
        }
        self.mode = mode;
        Ok(())
    }

    /// Changes the visible side or overlay placement of this scale.
    pub fn set_side(&mut self, side: PriceScaleSide) {
        self.side = side;
    }

    /// Sets an explicit market price range.
    pub fn set_range(&mut self, range: PriceScaleRange) {
        self.range = range;
        self.explicit_range = true;
    }

    /// Returns whether an explicit range overrides autoscaling.
    pub const fn has_explicit_range(&self) -> bool {
        self.explicit_range
    }

    /// Clears an explicit range so autoscaling can control the scale again.
    pub fn clear_explicit_range(&mut self) {
        self.explicit_range = false;
    }

    /// Applies a data-derived range while respecting the configured scale margins.
    pub fn apply_autoscale_range(
        &mut self,
        price_range: PriceScaleRange,
    ) -> Result<bool, PriceScaleError> {
        if self.explicit_range {
            return Ok(false);
        }

        let min = self
            .to_scale_value(price_range.min())
            .ok_or(PriceScaleError::InvalidRange)?;
        let max = self
            .to_scale_value(price_range.max())
            .ok_or(PriceScaleError::InvalidRange)?;
        let range = PriceScaleRange::new(min, max).map_err(|_| PriceScaleError::InvalidRange)?;
        self.range = range;
        Ok(true)
    }

    /// Sets the positive finite reference price required by percentage mode.
    pub fn set_percentage_base(&mut self, base: f64) -> Result<(), PriceScaleError> {
        if !base.is_finite() || base <= 0.0 {
            return Err(PriceScaleError::InvalidPercentageBase);
        }
        self.percentage_base = Some(base);
        Ok(())
    }

    /// Sets proportional top and bottom plot margins.
    pub fn set_margins(&mut self, top: f64, bottom: f64) -> Result<(), PriceScaleError> {
        if !top.is_finite()
            || !bottom.is_finite()
            || !(0.0..=Self::MAX_MARGIN).contains(&top)
            || !(0.0..=Self::MAX_MARGIN).contains(&bottom)
            || top + bottom >= 1.0
        {
            return Err(PriceScaleError::InvalidMargins);
        }
        self.top_margin = top;
        self.bottom_margin = bottom;
        Ok(())
    }

    /// Enables or disables vertical price-axis inversion.
    pub fn set_inverted(&mut self, inverted: bool) {
        self.inverted = inverted;
    }

    /// Converts a market price into the active scale domain.
    pub fn to_scale_value(&self, price: f64) -> Option<f64> {
        if !price.is_finite() {
            return None;
        }
        let value = match self.mode {
            PriceScaleMode::Linear => price,
            PriceScaleMode::Percentage => {
                let base = self.percentage_base?;
                (price / base - 1.0) * 100.0
            }
        };
        value.is_finite().then_some(value)
    }

    /// Converts an active scale-domain value back into a market price.
    pub fn from_scale_value(&self, value: f64) -> Option<f64> {
        if !value.is_finite() {
            return None;
        }
        let price = match self.mode {
            PriceScaleMode::Linear => value,
            PriceScaleMode::Percentage => {
                let base = self.percentage_base?;
                base * (1.0 + value / 100.0)
            }
        };
        price.is_finite().then_some(price)
    }

    /// Maps a market price to a vertical pixel coordinate.
    pub fn price_to_coordinate(&self, price: f64, top: f64, bottom: f64) -> Option<f64> {
        let value = self.to_scale_value(price)?;
        self.scale_value_to_coordinate(value, top, bottom)
    }

    /// Maps a vertical pixel coordinate back to a market price.
    pub fn coordinate_to_price(&self, coordinate: f64, top: f64, bottom: f64) -> Option<f64> {
        let value = self.coordinate_to_scale_value(coordinate, top, bottom)?;
        self.from_scale_value(value)
    }

    fn scale_value_to_coordinate(&self, value: f64, top: f64, bottom: f64) -> Option<f64> {
        let (min, max) = self.range.coordinate_bounds()?;
        let (usable_top, usable_bottom) = self.usable_coordinate_bounds(top, bottom)?;
        let fraction = if self.inverted {
            (value - min) / (max - min)
        } else {
            (max - value) / (max - min)
        };
        let coordinate = usable_top + fraction * (usable_bottom - usable_top);
        coordinate.is_finite().then_some(coordinate)
    }

    fn coordinate_to_scale_value(&self, coordinate: f64, top: f64, bottom: f64) -> Option<f64> {
        if !coordinate.is_finite() {
            return None;
        }
        let (min, max) = self.range.coordinate_bounds()?;
        let (usable_top, usable_bottom) = self.usable_coordinate_bounds(top, bottom)?;
        let fraction = (coordinate - usable_top) / (usable_bottom - usable_top);
        let value = if self.inverted {
            min + fraction * (max - min)
        } else {
            max - fraction * (max - min)
        };
        value.is_finite().then_some(value)
    }

    fn usable_coordinate_bounds(&self, top: f64, bottom: f64) -> Option<(f64, f64)> {
        let height = bottom - top;
        if !top.is_finite() || !bottom.is_finite() || !height.is_finite() || height <= 0.0 {
            return None;
        }
        let usable_top = top + height * self.top_margin;
        let usable_bottom = bottom - height * self.bottom_margin;
        (usable_top.is_finite() && usable_bottom.is_finite() && usable_bottom > usable_top)
            .then_some((usable_top, usable_bottom))
    }
}

impl Default for PriceScale {
    fn default() -> Self {
        Self::new(PriceScaleId::new(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scale() -> PriceScale {
        let mut scale = PriceScale::new(PriceScaleId::new(7));
        scale.set_range(PriceScaleRange::new(90.0, 110.0).unwrap());
        scale
    }

    #[test]
    fn identity_and_default_side_are_stable() {
        let scale = PriceScale::new(PriceScaleId::new(42));
        assert_eq!(scale.id().value(), 42);
        assert_eq!(scale.side(), PriceScaleSide::Right);
        assert_eq!(scale.mode(), PriceScaleMode::Linear);
    }

    #[test]
    fn linear_scale_maps_range_endpoints_to_plot_bounds_with_margins() {
        let scale = scale();
        assert_eq!(scale.price_to_coordinate(110.0, 0.0, 100.0), Some(5.0));
        assert_eq!(scale.price_to_coordinate(90.0, 0.0, 100.0), Some(95.0));
        assert_eq!(scale.coordinate_to_price(5.0, 0.0, 100.0), Some(110.0));
        assert_eq!(scale.coordinate_to_price(95.0, 0.0, 100.0), Some(90.0));
    }

    #[test]
    fn inverted_scale_reverses_coordinate_direction() {
        let mut scale = scale();
        scale.set_inverted(true);
        assert_eq!(scale.price_to_coordinate(90.0, 0.0, 100.0), Some(5.0));
        assert_eq!(scale.price_to_coordinate(110.0, 0.0, 100.0), Some(95.0));
    }

    #[test]
    fn percentage_mode_requires_a_positive_finite_base() {
        let mut scale = PriceScale::new(PriceScaleId::new(1));
        assert_eq!(
            scale.set_mode(PriceScaleMode::Percentage),
            Err(PriceScaleError::MissingPercentageBase)
        );
        assert_eq!(
            scale.set_percentage_base(0.0),
            Err(PriceScaleError::InvalidPercentageBase)
        );
        scale.set_percentage_base(100.0).unwrap();
        scale.set_mode(PriceScaleMode::Percentage).unwrap();
        let percentage = scale.to_scale_value(110.0).unwrap();
        assert!((percentage - 10.0).abs() <= 1e-12);
        let restored = scale.from_scale_value(10.0).unwrap();
        assert!((restored - 110.0).abs() <= 1e-12);
    }

    #[test]
    fn linear_and_percentage_round_trips_are_finite() {
        let mut scale = scale();
        for price in [90.0, 97.25, 100.0, 109.75, 110.0] {
            let coordinate = scale.price_to_coordinate(price, 10.0, 510.0).unwrap();
            let restored = scale.coordinate_to_price(coordinate, 10.0, 510.0).unwrap();
            assert!((restored - price).abs() <= 1e-10);
        }

        scale.set_percentage_base(100.0).unwrap();
        scale.set_mode(PriceScaleMode::Percentage).unwrap();
        scale.set_range(PriceScaleRange::new(-10.0, 10.0).unwrap());
        let coordinate = scale.price_to_coordinate(107.5, 10.0, 510.0).unwrap();
        let restored = scale.coordinate_to_price(coordinate, 10.0, 510.0).unwrap();
        assert!((restored - 107.5).abs() <= 1e-10);
    }

    #[test]
    fn constant_ranges_expand_only_for_coordinate_mapping() {
        let mut scale = PriceScale::new(PriceScaleId::new(1));
        scale.set_range(PriceScaleRange::new(0.0, 0.0).unwrap());
        let coordinate = scale.price_to_coordinate(0.0, 0.0, 100.0).unwrap();
        assert!((coordinate - 50.0).abs() <= 1e-10);
        assert_eq!(scale.range().span(), 0.0);
    }

    #[test]
    fn invalid_values_bounds_and_margins_are_rejected() {
        assert_eq!(
            PriceScaleRange::new(f64::NAN, 1.0),
            Err(PriceScaleRangeError::NonFiniteValue)
        );
        assert_eq!(
            PriceScaleRange::new(2.0, 1.0),
            Err(PriceScaleRangeError::InvalidBounds)
        );
        let mut scale = scale();
        assert_eq!(
            scale.set_margins(0.6, 0.05),
            Err(PriceScaleError::InvalidMargins)
        );
        assert_eq!(scale.price_to_coordinate(f64::INFINITY, 0.0, 100.0), None);
        assert_eq!(scale.price_to_coordinate(100.0, 10.0, 10.0), None);
        let mut extreme = PriceScale::new(PriceScaleId::new(3));
        extreme.set_range(PriceScaleRange::new(-f64::MAX, f64::MAX).unwrap());
        assert_eq!(extreme.price_to_coordinate(0.0, 0.0, 100.0), None);
    }

    #[test]
    fn autoscale_transforms_price_bounds_into_the_active_scale_domain() {
        let mut scale = PriceScale::new(PriceScaleId::new(1));
        let price_range = PriceScaleRange::new(90.0, 110.0).unwrap();
        assert!(scale.apply_autoscale_range(price_range).unwrap());
        assert_eq!(scale.range(), price_range);

        scale.set_percentage_base(100.0).unwrap();
        scale.set_mode(PriceScaleMode::Percentage).unwrap();
        assert!(scale.apply_autoscale_range(price_range).unwrap());
        assert!((scale.range().min() - (-10.0)).abs() <= 1e-12);
        assert!((scale.range().max() - 10.0).abs() <= 1e-12);
    }

    #[test]
    fn explicit_range_takes_precedence_until_cleared() {
        let mut scale = PriceScale::new(PriceScaleId::new(1));
        let explicit = PriceScaleRange::new(95.0, 105.0).unwrap();
        let automatic = PriceScaleRange::new(80.0, 120.0).unwrap();

        scale.set_range(explicit);
        assert!(scale.has_explicit_range());
        assert!(!scale.apply_autoscale_range(automatic).unwrap());
        assert_eq!(scale.range(), explicit);

        scale.clear_explicit_range();
        assert!(!scale.has_explicit_range());
        assert!(scale.apply_autoscale_range(automatic).unwrap());
        assert_eq!(scale.range(), automatic);
    }

    #[test]
    fn autoscale_rejects_invalid_transformed_ranges_without_mutating_state() {
        let mut scale = PriceScale::new(PriceScaleId::new(1));
        scale.set_percentage_base(f64::MIN_POSITIVE).unwrap();
        scale.set_mode(PriceScaleMode::Percentage).unwrap();
        let previous = scale.range();
        let price_range = PriceScaleRange::new(-f64::MAX, f64::MAX).unwrap();

        assert_eq!(
            scale.apply_autoscale_range(price_range),
            Err(PriceScaleError::InvalidRange)
        );
        assert_eq!(scale.range(), previous);
    }

    #[test]
    fn scales_keep_independent_state() {
        let mut left = PriceScale::new(PriceScaleId::new(1));
        let mut right = PriceScale::new(PriceScaleId::new(2));
        left.set_range(PriceScaleRange::new(10.0, 20.0).unwrap());
        right.set_range(PriceScaleRange::new(100.0, 200.0).unwrap());
        left.set_inverted(true);
        left.set_side(PriceScaleSide::Left);
        assert_eq!(left.range(), PriceScaleRange::new(10.0, 20.0).unwrap());
        assert_eq!(right.range(), PriceScaleRange::new(100.0, 200.0).unwrap());
        assert!(left.inverted());
        assert_eq!(left.side(), PriceScaleSide::Left);
        assert!(!right.inverted());
        assert_eq!(right.side(), PriceScaleSide::Right);
    }

    #[test]
    fn linear_logarithmic_and_percentage_types_round_trip() {
        for price in [
            -1_000_000.0,
            -42.5,
            -0.01,
            0.0,
            0.01,
            1.0,
            42.5,
            100.0,
            1_000_000.0,
        ] {
            let value = PriceScaleType::Linear.to_scale_value(price, None).unwrap();
            assert_eq!(
                PriceScaleType::Linear.from_scale_value(value, None),
                Some(price)
            );

            let value = PriceScaleType::Logarithmic
                .to_scale_value(price, None)
                .unwrap();
            let restored = PriceScaleType::Logarithmic
                .from_scale_value(value, None)
                .unwrap();
            assert!((restored - price).abs() <= price.abs() * 1e-12);

            let value = PriceScaleType::Percentage
                .to_scale_value(price, Some(100.0))
                .unwrap();
            let restored = PriceScaleType::Percentage
                .from_scale_value(value, Some(100.0))
                .unwrap();
            assert!((restored - price).abs() <= 1e-10);
        }
    }

    #[test]
    fn log_formula_matches_upstream_signed_transform_and_adapts_to_narrow_ranges() {
        let formula = LogFormula::default_formula();
        for price in [-1_000_000.0, -42.5, -0.01, 0.0, 0.01, 42.5, 1_000_000.0] {
            let logical = formula.to_log(price).unwrap();
            let restored = formula.from_log(logical).unwrap();
            assert!((restored - price).abs() <= price.abs().max(1.0) * 1e-12);
        }
        assert_eq!(formula.to_log(f64::NAN), None);
        assert_eq!(formula.from_log(f64::INFINITY), None);

        let narrow = LogFormula::for_price_range(0.001, 0.009).unwrap();
        assert!(narrow.logical_offset() > LogFormula::DEFAULT_LOGICAL_OFFSET);
        assert!(narrow.coord_offset() < LogFormula::DEFAULT_COORD_OFFSET);
        let value = narrow.to_log(0.005).unwrap();
        assert!((narrow.from_log(value).unwrap() - 0.005).abs() < 1e-12);
        assert_eq!(LogFormula::for_price_range(2.0, 1.0), None);
    }
    #[test]
    fn scale_type_rejects_invalid_prices_bases_and_overflow() {
        assert_eq!(PriceScaleType::Linear.to_scale_value(f64::NAN, None), None);
        assert_eq!(
            PriceScaleType::Logarithmic.to_scale_value(0.0, None),
            Some(0.0)
        );
        assert!(
            PriceScaleType::Logarithmic
                .to_scale_value(-1.0, None)
                .is_some()
        );
        assert_eq!(PriceScaleType::Percentage.to_scale_value(100.0, None), None);
        assert_eq!(
            PriceScaleType::Percentage.to_scale_value(100.0, Some(0.0)),
            None
        );
        assert_eq!(
            PriceScaleType::Percentage.to_scale_value(100.0, Some(f64::INFINITY)),
            None
        );
        assert_eq!(
            PriceScaleType::Logarithmic.from_scale_value(f64::MAX, None),
            None
        );
        assert_eq!(
            PriceScaleType::Linear.from_scale_value(f64::INFINITY, None),
            None
        );
    }
}
