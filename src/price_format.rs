//! Per-series price formatting rules and precision derivation.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
/// The semantic formatting mode applied to a series price value.
/// Semantic formatting modes available for series prices.
#[allow(missing_docs)]
pub enum PriceFormatKind {
    #[default]
    Price,
    Volume,
    Percent,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Validated per-series price formatting parameters.
pub struct PriceFormat {
    kind: PriceFormatKind,
    precision: Option<u8>,
    min_move: f64,
    base: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Validation failures for price format configuration.
/// Validation failures for price format configuration.
#[allow(missing_docs)]
pub enum PriceFormatError {
    InvalidPrecision,
    InvalidMinMove,
    InvalidBase,
    PrecisionTooSmallForMinMove,
}

impl Default for PriceFormat {
    fn default() -> Self {
        Self {
            kind: PriceFormatKind::Price,
            precision: None,
            min_move: 0.01,
            base: None,
        }
    }
}

impl PriceFormat {
    /// Creates a validated price format with optional precision, minimum movement, and base.
    pub fn new(
        kind: PriceFormatKind,
        precision: Option<u8>,
        min_move: f64,
        base: Option<f64>,
    ) -> Result<Self, PriceFormatError> {
        if precision.is_some_and(|value| value > 16) {
            return Err(PriceFormatError::InvalidPrecision);
        }
        if !min_move.is_finite() || min_move <= 0.0 {
            return Err(PriceFormatError::InvalidMinMove);
        }
        if base.is_some_and(|value| !value.is_finite() || value <= 0.0) {
            return Err(PriceFormatError::InvalidBase);
        }
        let resolved_base = base.unwrap_or(1.0 / min_move);
        if !resolved_base.is_finite() || resolved_base <= 0.0 {
            return Err(PriceFormatError::InvalidBase);
        }
        let format = Self {
            kind,
            precision,
            min_move,
            base,
        };
        if let Some(precision) = precision {
            let scale = 10_f64.powi(i32::from(precision));
            if (min_move * scale - (min_move * scale).round()).abs() > 1e-8 {
                return Err(PriceFormatError::PrecisionTooSmallForMinMove);
            }
        }
        Ok(format)
    }

    /// Returns the semantic formatting kind.
    pub const fn kind(self) -> PriceFormatKind {
        self.kind
    }
    /// Returns explicitly configured decimal precision, if any.
    pub const fn precision(self) -> Option<u8> {
        self.precision
    }
    /// Returns the configured minimum price movement.
    pub const fn min_move(self) -> f64 {
        self.min_move
    }
    /// Returns the optional explicit scale base.
    pub const fn base(self) -> Option<f64> {
        self.base
    }

    /// Returns the effective minimum price movement.
    pub fn resolved_min_move(self) -> f64 {
        self.base.map_or(self.min_move, |base| 1.0 / base)
    }

    /// Returns the effective formatting base.
    pub fn resolved_base(self) -> f64 {
        self.base.unwrap_or(1.0 / self.min_move)
    }

    /// Returns explicit precision or derives it from the minimum movement.
    pub fn resolved_precision(self) -> u8 {
        self.precision
            .unwrap_or_else(|| precision_by_min_move(self.min_move))
    }

    /// Formats a finite value according to this price format.
    pub fn format(self, value: f64) -> Option<String> {
        if !value.is_finite() || self.kind == PriceFormatKind::Custom {
            return None;
        }
        match self.kind {
            PriceFormatKind::Price => Some(format_price(value, self)),
            PriceFormatKind::Volume => Some(format_volume(value, self.resolved_precision())),
            PriceFormatKind::Percent => Some(format!(
                "{}%",
                format_decimal(value, self.resolved_precision())
            )),
            PriceFormatKind::Custom => None,
        }
    }
}

/// Derives decimal precision from a positive minimum price movement.
pub fn precision_by_min_move(mut min_move: f64) -> u8 {
    if !min_move.is_finite() || min_move <= 0.0 {
        return 0;
    }
    if min_move >= 1.0 {
        return 0;
    }
    for precision in 0..8 {
        let integer_part = min_move.round();
        let fractional_part = (integer_part - min_move).abs();
        if fractional_part < 1e-8 {
            return precision;
        }
        min_move *= 10.0;
    }
    8
}
fn format_price(value: f64, format: PriceFormat) -> String {
    let precision = format.resolved_precision();
    let step = format.min_move;
    let rounded = (value / step).round() * step;
    format_decimal(rounded, precision)
}

fn format_decimal(value: f64, precision: u8) -> String {
    let precision = usize::from(precision.min(16));
    let mut rendered = format!("{value:.precision$}");
    if rendered.starts_with('-') {
        rendered.replace_range(0..1, "\u{2212}");
    }
    rendered
}
fn format_volume(value: f64, precision: u8) -> String {
    let sign = if value < 0.0 { "-" } else { "" };
    let magnitude = value.abs();
    let (scaled, suffix) = if magnitude < 995.0 {
        (magnitude, "")
    } else if magnitude < 999_995.0 {
        (magnitude / 1_000.0, "K")
    } else if magnitude < 999_999_995.0 {
        ((magnitude / 1_000.0).round() / 1_000.0, "M")
    } else {
        ((magnitude / 1_000_000.0).round() / 1_000.0, "B")
    };
    let precision = usize::from(precision.min(16));
    let mut number = format!("{scaled:.precision$}");
    while number.contains('.') && number.ends_with('0') {
        number.pop();
    }
    if number.ends_with('.') {
        number.pop();
    }
    format!("{sign}{number}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_upstream_price_defaults() {
        let format = PriceFormat::default();
        assert_eq!(format.kind(), PriceFormatKind::Price);
        assert_eq!(format.min_move(), 0.01);
        assert_eq!(format.resolved_precision(), 2);
        assert_eq!(format.format(12.345), Some("12.35".into()));
    }

    #[test]
    fn precision_is_derived_from_min_move() {
        assert_eq!(precision_by_min_move(1.0), 0);
        assert_eq!(precision_by_min_move(0.05), 2);
        assert_eq!(precision_by_min_move(0.0001), 4);
        assert_eq!(precision_by_min_move(0.00000001), 8);
        assert_eq!(precision_by_min_move(0.000000001), 0);
        assert_eq!(
            PriceFormat::new(PriceFormatKind::Price, None, 0.05, None)
                .unwrap()
                .format(1.13),
            Some("1.15".into())
        );
    }

    #[test]
    fn explicit_precision_preserves_trailing_zeroes_and_rounds_to_step() {
        let format = PriceFormat::new(PriceFormatKind::Price, Some(3), 0.01, None).unwrap();
        assert_eq!(format.format(1.134), Some("1.130".into()));
    }

    #[test]
    fn explicit_base_overrides_min_move_for_scale_metadata() {
        let format = PriceFormat::new(PriceFormatKind::Price, Some(4), 0.01, Some(1e18)).unwrap();
        assert_eq!(format.resolved_base(), 1e18);
        assert_eq!(format.resolved_precision(), 4);
    }

    #[test]
    fn volume_uses_upstream_suffix_thresholds() {
        let format = PriceFormat::new(PriceFormatKind::Volume, Some(2), 1.0, None).unwrap();
        assert_eq!(format.format(994.0), Some("994".into()));
        assert_eq!(format.format(1_200.0), Some("1.2K".into()));
        assert_eq!(format.format(12_670_000.0), Some("12.67M".into()));
        assert_eq!(format.format(2_400_000_000.0), Some("2.4B".into()));
        assert_eq!(format.format(-1_200.0), Some("-1.2K".into()));
    }

    #[test]
    fn percent_and_custom_have_distinct_semantics() {
        let percent = PriceFormat::new(PriceFormatKind::Percent, Some(2), 0.01, None).unwrap();
        let custom = PriceFormat::new(PriceFormatKind::Custom, None, 0.01, None).unwrap();
        assert_eq!(percent.format(-1.25), Some("\u{2212}1.25%".into()));
        assert_eq!(custom.format(1.25), None);
    }

    #[test]
    fn invalid_format_parameters_are_rejected() {
        assert_eq!(
            PriceFormat::new(PriceFormatKind::Price, Some(17), 0.01, None),
            Err(PriceFormatError::InvalidPrecision)
        );
        assert_eq!(
            PriceFormat::new(PriceFormatKind::Price, None, 0.0, None),
            Err(PriceFormatError::InvalidMinMove)
        );
        assert_eq!(
            PriceFormat::new(PriceFormatKind::Price, None, 0.01, Some(f64::INFINITY)),
            Err(PriceFormatError::InvalidBase)
        );
        assert_eq!(
            PriceFormat::new(PriceFormatKind::Price, Some(1), 0.05, None),
            Err(PriceFormatError::PrecisionTooSmallForMinMove)
        );
    }
}
