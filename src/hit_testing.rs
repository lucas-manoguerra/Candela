use crate::coordinates::{DataPoint, ScreenPoint};

#[derive(Debug, Clone, PartialEq)]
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
pub struct HitSeriesId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HitDrawingId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HitMarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HitOverlayId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitAxis {
    Price,
    Time,
}

#[derive(Debug, Clone)]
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
