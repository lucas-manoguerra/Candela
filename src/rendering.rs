//! Renderer-neutral geometry generation from chart series data.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// An RGBA color used by renderer-neutral geometry.
#[allow(missing_docs)]
pub struct RenderColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

impl RenderColor {
    /// Opaque green color constant.
    pub const GREEN: Self = Self::rgba(0, 255, 0, 255);
    /// Opaque red color constant.
    pub const RED: Self = Self::rgba(255, 0, 0, 255);
    /// Opaque orange color constant.
    pub const ORANGE: Self = Self::rgba(255, 165, 0, 255);

    /// Creates a color from red, green, blue, and alpha channels.
    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }
}

#[derive(Debug, Clone, Copy)]
/// Screen-space wick and body geometry for one candlestick.
#[allow(missing_docs)]
pub struct CandleRender {
    pub index: usize,
    pub open_y: f32,
    pub high_y: f32,
    pub low_y: f32,
    pub close_y: f32,
    pub center_x: f32,
    pub body_width: f32,
    pub wick_width: f32,
    pub color: RenderColor,
    pub volume: f64,
}

#[derive(Debug, Clone, Copy)]
/// Screen-space rectangle geometry for one histogram bar.
#[allow(missing_docs)]
pub struct VolumeBarRender {
    pub index: usize,
    pub center_x: f32,
    pub height: f32,
    pub base_y: f32,
    pub color: RenderColor,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Screen-space rectangle geometry for one independently scaled histogram observation.
pub struct HistogramBarRender {
    /// Shared logical time-scale index.
    pub index: usize,
    /// Horizontal center in screen pixels.
    pub center_x: f32,
    /// Top edge in screen pixels.
    pub top_y: f32,
    /// Bottom edge in screen pixels.
    pub bottom_y: f32,
    /// Rectangle width in screen pixels.
    pub width: f32,
    /// Fill color.
    pub color: RenderColor,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// One colored vertex in renderer-neutral geometry.
#[allow(missing_docs)]
pub struct RenderVertex {
    pub position: [f32; 2],
    pub color: RenderColor,
}

#[derive(Debug, Clone, Default, PartialEq)]
/// Vertex buffer data generated from candle and volume primitives.
#[allow(missing_docs)]
pub struct RenderGeometry {
    pub vertices: Vec<RenderVertex>,
}

fn push_rectangle(
    vertices: &mut Vec<RenderVertex>,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    color: RenderColor,
) {
    if ![left, top, right, bottom]
        .iter()
        .all(|value| value.is_finite())
    {
        return;
    }

    let (left, right) = (left.min(right), left.max(right));
    let (top, bottom) = (top.min(bottom), top.max(bottom));

    if right <= left || bottom <= top {
        return;
    }

    let top_left = RenderVertex {
        position: [left, top],
        color,
    };
    let top_right = RenderVertex {
        position: [right, top],
        color,
    };
    let bottom_right = RenderVertex {
        position: [right, bottom],
        color,
    };
    let bottom_left = RenderVertex {
        position: [left, bottom],
        color,
    };

    vertices.extend([
        top_left,
        top_right,
        bottom_right,
        top_left,
        bottom_right,
        bottom_left,
    ]);
}

fn push_wick(vertices: &mut Vec<RenderVertex>, candle: &CandleRender) {
    push_rectangle(
        vertices,
        candle.center_x - candle.wick_width.abs().max(0.5) * 0.5,
        candle.high_y,
        candle.center_x + candle.wick_width.abs().max(0.5) * 0.5,
        candle.low_y,
        candle.color,
    );
}

fn push_body(vertices: &mut Vec<RenderVertex>, candle: &CandleRender) {
    if !candle.open_y.is_finite() || !candle.close_y.is_finite() {
        return;
    }

    let center_y = (candle.open_y + candle.close_y) * 0.5;
    let half_height = ((candle.open_y - candle.close_y).abs() * 0.5).max(0.5);
    let half_width = candle.body_width.abs() * 0.5;

    push_rectangle(
        vertices,
        candle.center_x - half_width,
        center_y - half_height,
        candle.center_x + half_width,
        center_y + half_height,
        candle.color,
    );
}

fn push_volume(vertices: &mut Vec<RenderVertex>, bar: &VolumeBarRender, width: f32) {
    if !bar.height.is_finite() || bar.height <= 0.0 || !bar.base_y.is_finite() {
        return;
    }

    let half_width = width.abs() * 0.5;
    push_rectangle(
        vertices,
        bar.center_x - half_width,
        bar.base_y - bar.height,
        bar.center_x + half_width,
        bar.base_y,
        bar.color,
    );
}

/// Builds a flat vertex buffer from independently scaled histogram bars.
pub fn build_histogram_geometry(bars: &[HistogramBarRender]) -> RenderGeometry {
    let mut geometry = RenderGeometry {
        vertices: Vec::with_capacity(bars.len().saturating_mul(6)),
    };
    for bar in bars {
        if !bar.center_x.is_finite()
            || !bar.top_y.is_finite()
            || !bar.bottom_y.is_finite()
            || !bar.width.is_finite()
            || bar.width <= 0.0
            || bar.bottom_y <= bar.top_y
        {
            continue;
        }
        let half_width = bar.width * 0.5;
        push_rectangle(
            &mut geometry.vertices,
            bar.center_x - half_width,
            bar.top_y,
            bar.center_x + half_width,
            bar.bottom_y,
            bar.color,
        );
    }
    geometry
}

/// Builds a flat vertex buffer from candlestick and histogram render primitives.
pub fn build_geometry(candles: &[CandleRender], volume_bars: &[VolumeBarRender]) -> RenderGeometry {
    let mut geometry = RenderGeometry {
        vertices: Vec::with_capacity(
            candles
                .len()
                .saturating_add(volume_bars.len())
                .saturating_mul(18),
        ),
    };

    for candle in candles {
        push_wick(&mut geometry.vertices, candle);
        push_body(&mut geometry.vertices, candle);
    }

    for (index, bar) in volume_bars.iter().enumerate() {
        let width = candles
            .get(index)
            .filter(|candle| candle.index == bar.index)
            .map(|candle| candle.body_width)
            .unwrap_or(1.0);
        push_volume(&mut geometry.vertices, bar, width);
    }

    geometry
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_candles() -> Vec<CandleRender> {
        vec![CandleRender {
            index: 7,
            open_y: 30.0,
            high_y: 10.0,
            low_y: 50.0,
            close_y: 40.0,
            center_x: 20.0,
            body_width: 8.0,
            wick_width: 1.0,
            color: RenderColor::GREEN,
            volume: 500.0,
        }]
    }

    fn sample_volume_bars() -> Vec<VolumeBarRender> {
        vec![VolumeBarRender {
            index: 7,
            center_x: 20.0,
            height: 12.0,
            base_y: 90.0,
            color: RenderColor::GREEN,
        }]
    }

    #[test]
    fn builds_wick_body_and_volume_as_triangle_list_quads() {
        let geometry = build_geometry(&sample_candles(), &sample_volume_bars());
        assert_eq!(geometry.vertices.len(), 18);
        assert!(geometry.vertices.iter().all(|vertex| {
            vertex
                .position
                .iter()
                .all(|coordinate| coordinate.is_finite())
        }));
        assert!(
            geometry
                .vertices
                .iter()
                .all(|vertex| vertex.color == RenderColor::GREEN)
        );
    }

    #[test]
    fn empty_series_produce_empty_geometry() {
        assert!(build_geometry(&[], &[]).vertices.is_empty());
    }

    #[test]
    fn independently_scaled_histogram_geometry_uses_explicit_vertical_edges() {
        let geometry = build_histogram_geometry(&[HistogramBarRender {
            index: 3,
            center_x: 20.0,
            top_y: 30.0,
            bottom_y: 70.0,
            width: 8.0,
            color: RenderColor::GREEN,
        }]);
        assert_eq!(geometry.vertices.len(), 6);
        let min_y = geometry
            .vertices
            .iter()
            .map(|vertex| vertex.position[1])
            .fold(f32::INFINITY, f32::min);
        let max_y = geometry
            .vertices
            .iter()
            .map(|vertex| vertex.position[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert_eq!((min_y, max_y), (30.0, 70.0));
    }

    #[test]
    fn invalid_coordinates_are_not_uploaded_as_vertices() {
        let mut candles = sample_candles();
        let mut bars = sample_volume_bars();
        candles[0].high_y = f32::NAN;
        candles[0].low_y = f32::INFINITY;
        candles[0].open_y = f32::NAN;
        candles[0].close_y = f32::INFINITY;
        bars[0].height = f32::NAN;
        assert!(build_geometry(&candles, &bars).vertices.is_empty());
    }

    #[test]
    fn zero_height_candles_keep_a_visible_body() {
        let mut candles = sample_candles();
        candles[0].open_y = 25.0;
        candles[0].close_y = 25.0;
        let geometry = build_geometry(&candles, &sample_volume_bars());
        assert_eq!(geometry.vertices.len(), 18);
        let body = &geometry.vertices[6..12];
        let min_y = body
            .iter()
            .map(|vertex| vertex.position[1])
            .fold(f32::INFINITY, f32::min);
        let max_y = body
            .iter()
            .map(|vertex| vertex.position[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert_eq!(max_y - min_y, 1.0);
    }

    #[test]
    fn volume_without_matching_candle_uses_minimum_fallback_width() {
        let mut bars = sample_volume_bars();
        bars[0].index = 9;
        let geometry = build_geometry(&[], &bars);
        assert_eq!(geometry.vertices.len(), 6);
        let xs = geometry.vertices.iter().map(|vertex| vertex.position[0]);
        assert_eq!(xs.fold(f32::INFINITY, f32::min), 19.5);
    }
}
