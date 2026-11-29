use crate::rendering::RenderColor;

#[derive(Debug, Clone)]
pub struct PriceAxisLabel {
    pub text: String,
    pub y: f32,
}

#[derive(Debug, Clone)]
pub struct TimeAxisLabel {
    pub text: String,
    pub x: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct CrosshairRender {
    pub x: f32,
    pub y: f32,
    pub price: f64,
    pub index: usize,
    pub color: RenderColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InvalidationReason {
    #[default]
    None,
    CursorOnly,
    Overlay,
    SeriesData,
    ScaleLayout,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InvalidationMask {
    pub level: InvalidationReason,
}

impl InvalidationMask {
    pub fn none() -> Self {
        Self {
            level: InvalidationReason::None,
        }
    }

    pub fn is_none(&self) -> bool {
        self.level == InvalidationReason::None
    }

    pub fn merge(self, other: Self) -> Self {
        let level = if self.level as u8 > other.level as u8 {
            self.level
        } else {
            other.level
        };
        Self { level }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalidation_mask_merges_by_severity() {
        let cursor = InvalidationMask {
            level: InvalidationReason::CursorOnly,
        };
        let data = InvalidationMask {
            level: InvalidationReason::SeriesData,
        };

        assert_eq!(cursor.merge(data), data);
        assert_eq!(data.merge(cursor), data);
    }

    #[test]
    fn invalidation_mask_none_is_identity() {
        let mask = InvalidationMask {
            level: InvalidationReason::Overlay,
        };

        assert_eq!(mask.merge(InvalidationMask::none()), mask);
        assert_eq!(InvalidationMask::none().merge(mask), mask);
        assert!(InvalidationMask::none().is_none());
        assert!(!mask.is_none());
    }
}
