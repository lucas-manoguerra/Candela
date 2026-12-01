//! Geometric hit testing for chart render objects.

use super::r#trait::HitTestable;
use super::{HitKind, HitResult, HitSeriesId};
use super::{HitTestContext, PaneHitTestContext, PaneHitTestObject};
use crate::coordinates::{DataPoint, ScreenPoint};
use crate::layout::Rect;
use crate::pane::PaneId;
use crate::price_scale::PriceScaleSide;
use crate::rendering::{CandleRender, HistogramBarRender, VolumeBarRender};
use crate::scene::{
    CurrentPriceMarker, HistogramRenderLayer, RenderLayer, SeriesMarkerRender, SeriesRenderLayer,
};
use crate::series_markers::{SeriesMarkerShape, SeriesMarkerZOrder};

#[derive(Debug, Clone)]
/// A hit-test result paired with the index of the matched object.
#[allow(missing_docs)]
pub struct HitTesterResult {
    pub hit: HitResult,
    pub object_index: usize,
}

/// Returns the nearest matching object among the supplied hit-test candidates.
pub fn hit_test_objects<T>(objects: &[T], ctx: &HitTestContext<'_>) -> Option<HitTesterResult>
where
    T: HitTestable,
{
    if !ctx.is_inside_plot() {
        return None;
    }

    select_best_hit(objects.iter().enumerate().rev(), |object| {
        object.hit_test(ctx)
    })
}

/// Returns the nearest matching object assigned to the selected pane.
///
/// Objects are considered only when their owning pane matches the pane-scoped context. This
/// prevents an adjacent pane's object from being selected by a tolerance that crosses a pane
/// boundary. Existing [`HitTestable`] implementations remain compatible; implementations that
/// need pane-local data coordinates may override [`HitTestable::hit_test_in_pane`].
pub fn hit_test_objects_in_pane<T>(
    objects: &[PaneHitTestObject<T>],
    ctx: &PaneHitTestContext<'_>,
) -> Option<HitTesterResult>
where
    T: HitTestable,
{
    if !ctx.is_inside_plot() {
        return None;
    }

    let candidates = objects
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, object)| object.pane_id() == ctx.pane_id())
        .map(|(index, object)| (index, object.object()));

    select_best_hit(candidates, |object| object.hit_test_in_pane(ctx))
}

/// Returns the nearest matching volume-panel object among the supplied candidates.
///
/// Unlike [`hit_test_objects`], this helper scopes pointer containment to the dedicated volume
/// panel rather than the price plot.
pub fn hit_test_volume_objects<T>(
    objects: &[T],
    ctx: &HitTestContext<'_>,
) -> Option<HitTesterResult>
where
    T: HitTestable,
{
    if !ctx.is_inside_volume_panel() {
        return None;
    }

    select_best_hit(objects.iter().enumerate().rev(), |object| {
        object.hit_test(ctx)
    })
}

/// Returns every matching volume-panel object, in front-to-back order.
pub fn hit_test_all_volume_objects<T>(
    objects: &[T],
    ctx: &HitTestContext<'_>,
) -> Vec<(usize, HitResult)>
where
    T: HitTestable,
{
    if !ctx.is_inside_volume_panel() {
        return Vec::new();
    }

    collect_hits(objects.iter().enumerate().rev(), |object| {
        object.hit_test(ctx)
    })
}

/// Returns every candidate whose hit region intersects the pointer tolerance.
pub fn hit_test_all<T>(objects: &[T], ctx: &HitTestContext<'_>) -> Vec<(usize, HitResult)>
where
    T: HitTestable,
{
    if !ctx.is_inside_plot() {
        return Vec::new();
    }

    collect_hits(objects.iter().enumerate().rev(), |object| {
        object.hit_test(ctx)
    })
}

/// Returns every matching object assigned to the selected pane, in front-to-back order.
pub fn hit_test_all_in_pane<T>(
    objects: &[PaneHitTestObject<T>],
    ctx: &PaneHitTestContext<'_>,
) -> Vec<(usize, HitResult)>
where
    T: HitTestable,
{
    if !ctx.is_inside_plot() {
        return Vec::new();
    }

    let candidates = objects
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, object)| object.pane_id() == ctx.pane_id())
        .map(|(index, object)| (index, object.object()));

    collect_hits(candidates, |object| object.hit_test_in_pane(ctx))
}

fn select_best_hit<'a, T, I, F>(objects: I, mut hit_test: F) -> Option<HitTesterResult>
where
    I: Iterator<Item = (usize, &'a T)>,
    F: FnMut(&T) -> Option<HitResult>,
    T: 'a,
{
    let mut best: Option<HitTesterResult> = None;

    for (index, object) in objects {
        if let Some(hit) = hit_test(object) {
            let candidate = HitTesterResult {
                hit,
                object_index: index,
            };

            match &best {
                None => best = Some(candidate),
                Some(current)
                    if candidate.hit.distance < current.hit.distance
                        || (candidate.hit.distance - current.hit.distance).abs() < f64::EPSILON
                            && candidate.object_index > current.object_index =>
                {
                    best = Some(candidate);
                }
                Some(_) => {}
            }
        }
    }

    best
}

fn collect_hits<'a, T, I, F>(objects: I, mut hit_test: F) -> Vec<(usize, HitResult)>
where
    I: Iterator<Item = (usize, &'a T)>,
    F: FnMut(&T) -> Option<HitResult>,
    T: 'a,
{
    objects
        .filter_map(|(index, object)| hit_test(object).map(|hit| (index, hit)))
        .collect()
}

#[derive(Debug, Clone, Copy)]
/// Hit-test geometry and identity for one candlestick.
#[allow(missing_docs)]
pub struct CandleHitTest {
    pub index: usize,
    pub center_x: f64,
    pub y_open: f64,
    pub y_close: f64,
    pub price: f64,
    pub series_id: HitSeriesId,
    pub tolerance: f64,
}

impl HitTestable for CandleHitTest {
    fn hit_test(&self, ctx: &HitTestContext) -> Option<HitResult> {
        let dx = (ctx.screen_x - self.center_x).abs();
        let y_min = self.y_open.min(self.y_close);
        let y_max = self.y_open.max(self.y_close);
        let dy = if ctx.screen_y >= y_min - self.tolerance && ctx.screen_y <= y_max + self.tolerance
        {
            0.0
        } else {
            (ctx.screen_y - y_min)
                .abs()
                .min((ctx.screen_y - y_max).abs())
        };

        let distance = (dx * dx + dy * dy).sqrt();
        if distance > self.tolerance {
            return None;
        }

        Some(HitResult {
            kind: HitKind::Candle { index: self.index },
            screen_point: ScreenPoint {
                x: self.center_x,
                y: ctx.screen_y,
            },
            data_point: DataPoint {
                index: self.index as f64,
                price: self.price,
            },
            distance,
        })
    }
}

/// Hit-test adapter whose geometry exactly follows a rendered candlestick body and wick.
///
/// Construct this from the same [`CandleRender`] values supplied to the renderer. Unlike the
/// legacy [`CandleHitTest`], this adapter uses the rendered body width, wick width, and minimum
/// primitive dimensions when calculating pointer distance.
#[derive(Debug, Clone, Copy)]
pub struct CandleRenderHitTest {
    render: CandleRender,
    tolerance: f64,
}

impl CandleRenderHitTest {
    /// Creates a hit-test adapter from rendered candle geometry and a pixel tolerance.
    ///
    /// Returns `None` when the tolerance is negative or non-finite. Invalid individual
    /// primitives are skipped during hit testing, matching the renderer's geometry validation.
    pub fn new(render: CandleRender, tolerance: f64) -> Option<Self> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return None;
        }
        Some(Self { render, tolerance })
    }

    /// Returns the rendered candle geometry used by this adapter.
    pub fn render(&self) -> CandleRender {
        self.render
    }

    /// Returns the pointer tolerance in screen pixels.
    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }

    fn hit_test_at(
        &self,
        screen_x: f64,
        screen_y: f64,
        cursor_data: DataPoint,
        clip_rect: Rect,
    ) -> Option<HitResult> {
        if !screen_x.is_finite() || !screen_y.is_finite() {
            return None;
        }

        let mut best: Option<(f64, ScreenPoint)> = None;
        // The renderer draws the wick first and the body second. On an exact distance tie,
        // prefer the body because it is the front-most primitive.
        for rect in [self.wick_rect(), self.body_rect()].into_iter().flatten() {
            let Some(rect) = rect.intersection(clip_rect) else {
                continue;
            };
            let (distance, screen_point) = rect.distance_to(screen_x, screen_y);
            if distance <= self.tolerance
                && best
                    .as_ref()
                    .is_none_or(|(best_distance, _)| distance <= *best_distance)
            {
                best = Some((distance, screen_point));
            }
        }

        let (distance, screen_point) = best?;
        Some(HitResult {
            kind: HitKind::Candle {
                index: self.render.index,
            },
            screen_point,
            data_point: DataPoint {
                index: self.render.index as f64,
                price: cursor_data.price,
            },
            distance,
        })
    }

    fn body_rect(&self) -> Option<HitRect> {
        // Keep the calculations in f32 to mirror push_body exactly, including overflow and
        // precision collapse that cause the renderer to skip a primitive.
        let center_y = (self.render.open_y + self.render.close_y) * 0.5;
        let half_height = ((self.render.open_y - self.render.close_y).abs() * 0.5).max(0.5);
        let half_width = self.render.body_width.abs() * 0.5;
        HitRect::new(
            f64::from(self.render.center_x - half_width),
            f64::from(center_y - half_height),
            f64::from(self.render.center_x + half_width),
            f64::from(center_y + half_height),
        )
    }

    fn wick_rect(&self) -> Option<HitRect> {
        // Keep the calculations in f32 to mirror push_wick and push_rectangle exactly.
        let half_width = self.render.wick_width.abs().max(0.5) * 0.5;
        HitRect::new(
            f64::from(self.render.center_x - half_width),
            f64::from(self.render.high_y),
            f64::from(self.render.center_x + half_width),
            f64::from(self.render.low_y),
        )
    }
}

impl HitTestable for CandleRenderHitTest {
    fn hit_test(&self, ctx: &HitTestContext) -> Option<HitResult> {
        self.hit_test_at(
            ctx.screen_x,
            ctx.screen_y,
            ctx.cursor_to_data()?,
            ctx.layout.plot,
        )
    }

    fn hit_test_in_pane(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        let legacy = ctx.hit_test_context();
        self.hit_test_at(
            legacy.screen_x,
            legacy.screen_y,
            ctx.cursor_to_data()?,
            ctx.plot_rect(),
        )
    }
}

/// Hit-test adapter whose rectangle matches one rendered histogram bar.
///
/// The adapter preserves the histogram series identity and logical index while measuring
/// pointer distance against the same rectangle emitted by [`crate::rendering::build_histogram_geometry`].
#[derive(Debug, Clone, Copy)]
pub struct HistogramRenderHitTest {
    render: HistogramBarRender,
    series_id: HitSeriesId,
    tolerance: f64,
}

impl HistogramRenderHitTest {
    /// Creates a histogram hit-test adapter from rendered geometry and a pixel tolerance.
    ///
    /// Returns `None` when the tolerance is negative or non-finite. Invalid bar geometry is
    /// skipped during hit testing, matching the renderer's validation rules.
    pub fn new(render: HistogramBarRender, series_id: HitSeriesId, tolerance: f64) -> Option<Self> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return None;
        }
        Some(Self {
            render,
            series_id,
            tolerance,
        })
    }

    /// Returns the rendered histogram bar geometry used by this adapter.
    pub fn render(&self) -> HistogramBarRender {
        self.render
    }

    /// Returns the identity of the histogram series that owns the bar.
    pub fn series_id(&self) -> HitSeriesId {
        self.series_id
    }

    /// Returns the pointer tolerance in screen pixels.
    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }

    fn hit_test_at(
        &self,
        screen_x: f64,
        screen_y: f64,
        cursor_data: DataPoint,
        clip_rect: Rect,
    ) -> Option<HitResult> {
        if !screen_x.is_finite() || !screen_y.is_finite() {
            return None;
        }
        let rect = self.bar_rect()?.intersection(clip_rect)?;
        let (distance, screen_point) = rect.distance_to(screen_x, screen_y);
        if distance > self.tolerance {
            return None;
        }
        Some(HitResult {
            kind: HitKind::Series {
                series_id: self.series_id,
            },
            screen_point,
            data_point: DataPoint {
                index: self.render.index as f64,
                price: cursor_data.price,
            },
            distance,
        })
    }

    fn bar_rect(&self) -> Option<HitRect> {
        // Match build_histogram_geometry's f32 validation and arithmetic exactly.
        if !self.render.center_x.is_finite()
            || !self.render.top_y.is_finite()
            || !self.render.bottom_y.is_finite()
            || !self.render.width.is_finite()
            || self.render.width <= 0.0
            || self.render.bottom_y <= self.render.top_y
        {
            return None;
        }
        let half_width = self.render.width * 0.5;
        HitRect::new(
            f64::from(self.render.center_x - half_width),
            f64::from(self.render.top_y),
            f64::from(self.render.center_x + half_width),
            f64::from(self.render.bottom_y),
        )
    }
}

impl HitTestable for HistogramRenderHitTest {
    fn hit_test(&self, ctx: &HitTestContext) -> Option<HitResult> {
        let pane_id = ctx.layout.pane_id_at_y(ctx.screen_y)?;
        let pane_rect = ctx.layout.pane_rect(pane_id)?;
        self.hit_test_at(
            ctx.screen_x,
            ctx.screen_y,
            ctx.cursor_to_data_for_series(crate::series::SeriesId::new(self.series_id.0))?,
            pane_rect,
        )
    }

    fn hit_test_in_pane(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        let legacy = ctx.hit_test_context();
        self.hit_test_at(
            legacy.screen_x,
            legacy.screen_y,
            ctx.cursor_to_data_for_series(crate::series::SeriesId::new(self.series_id.0))?,
            ctx.plot_rect(),
        )
    }
}

/// Hit-test adapter for one renderer-neutral series-marker glyph and optional label.
#[derive(Debug, Clone)]
pub struct SeriesMarkerRenderHitTest {
    marker: SeriesMarkerRender,
    tolerance: f64,
}

impl SeriesMarkerRenderHitTest {
    /// Creates a marker hit tester, rejecting invalid tolerance or unusable geometry.
    pub fn new(marker: SeriesMarkerRender, tolerance: f64) -> Option<Self> {
        if !tolerance.is_finite() || tolerance < 0.0 || !marker.price.is_finite() {
            return None;
        }
        let has_glyph = marker.x.is_finite()
            && marker.glyph_y.is_finite()
            && marker.glyph_size.is_finite()
            && marker.glyph_size > 0.0
            && marker.shape_size.is_finite()
            && marker.shape_size > 1.0
            && match marker.shape {
                SeriesMarkerShape::Circle | SeriesMarkerShape::Square => true,
                SeriesMarkerShape::ArrowUp | SeriesMarkerShape::ArrowDown => marker
                    .arrow_base_width
                    .is_some_and(|width| width.is_finite() && width > 0.0),
            };
        let has_text = Self::text_rect(&marker).is_some();
        (has_glyph || has_text).then_some(Self { marker, tolerance })
    }

    /// Returns the marker render data used by this adapter.
    pub fn marker(&self) -> &SeriesMarkerRender {
        &self.marker
    }

    /// Returns the pointer tolerance in screen pixels.
    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }

    fn text_rect(marker: &SeriesMarkerRender) -> Option<HitRect> {
        marker.text.as_ref()?;
        let text = marker.text_layout.as_ref()?;
        if ![text.x, text.y, text.width, text.height]
            .iter()
            .all(|value| value.is_finite())
            || text.width <= 0.0
            || text.height <= 0.0
        {
            return None;
        }
        HitRect::new(
            f64::from(text.x),
            f64::from(text.y) - f64::from(text.height) * 0.5,
            f64::from(text.x) + f64::from(text.width),
            f64::from(text.y) + f64::from(text.height) * 0.5,
        )
    }

    fn hit_test_at(&self, screen_x: f64, screen_y: f64, pane_rect: Rect) -> Option<HitResult> {
        if !screen_x.is_finite() || !screen_y.is_finite() || !pane_rect.is_valid() {
            return None;
        }

        let mut best: Option<(f64, ScreenPoint)> = self.glyph_hit(screen_x, screen_y, pane_rect);
        if let Some(text_rect) =
            Self::text_rect(&self.marker).and_then(|rect| rect.intersection(pane_rect))
        {
            let (distance, screen_point) = text_rect.distance_to(screen_x, screen_y);
            if distance <= self.tolerance
                && best.is_none_or(|(best_distance, _)| distance < best_distance)
            {
                best = Some((distance, screen_point));
            }
        }

        let (distance, screen_point) = best?;
        Some(HitResult {
            kind: HitKind::SeriesMarker {
                series_id: self.marker.series_id,
                marker_id: self.marker.marker_id.clone(),
                collection_index: self.marker.collection_index,
                timestamp_ms: self.marker.timestamp_ms,
                logical_index: self.marker.logical_index,
            },
            screen_point,
            data_point: DataPoint {
                index: self.marker.logical_index as f64,
                price: self.marker.price,
            },
            distance,
        })
    }

    fn glyph_hit(
        &self,
        screen_x: f64,
        screen_y: f64,
        pane_rect: Rect,
    ) -> Option<(f64, ScreenPoint)> {
        let marker = &self.marker;
        if marker.glyph_size <= 0.0 || marker.shape_size <= 0.0 {
            return None;
        }

        let center_x = f64::from(marker.x);
        let center_y = f64::from(marker.glyph_y);
        let shape_size = f64::from(marker.shape_size);
        let half_shape = (shape_size - 1.0) * 0.5;

        match marker.shape {
            SeriesMarkerShape::Circle => {
                let (distance, screen_point) = clipped_circle_distance(
                    center_x, center_y, half_shape, screen_x, screen_y, pane_rect,
                )?;
                (distance <= self.tolerance).then_some((distance, screen_point))
            }
            SeriesMarkerShape::Square => {
                let left = center_x - half_shape;
                let top = center_y - half_shape;
                let rect = HitRect::new(left, top, left + shape_size, top + shape_size)?
                    .intersection(pane_rect)?;
                let (distance, screen_point) = rect.distance_to(screen_x, screen_y);
                (distance <= self.tolerance).then_some((distance, screen_point))
            }
            SeriesMarkerShape::ArrowUp | SeriesMarkerShape::ArrowDown => self.arrow_hit(
                screen_x, screen_y, pane_rect, center_x, center_y, half_shape,
            ),
        }
    }

    fn arrow_hit(
        &self,
        screen_x: f64,
        screen_y: f64,
        pane_rect: Rect,
        center_x: f64,
        center_y: f64,
        half_arrow: f64,
    ) -> Option<(f64, ScreenPoint)> {
        let base_width = f64::from(self.marker.arrow_base_width?);
        if half_arrow <= 0.0 || base_width <= 0.0 {
            return None;
        }
        let half_base = (base_width - 1.0) * 0.5;
        let up = self.marker.shape == SeriesMarkerShape::ArrowUp;
        let mut best: Option<(f64, ScreenPoint)> = None;

        let triangle = if up {
            [
                ScreenPoint {
                    x: center_x - half_arrow,
                    y: center_y,
                },
                ScreenPoint {
                    x: center_x,
                    y: center_y - half_arrow,
                },
                ScreenPoint {
                    x: center_x + half_arrow,
                    y: center_y,
                },
            ]
        } else {
            [
                ScreenPoint {
                    x: center_x - half_arrow,
                    y: center_y,
                },
                ScreenPoint {
                    x: center_x,
                    y: center_y + half_arrow,
                },
                ScreenPoint {
                    x: center_x + half_arrow,
                    y: center_y,
                },
            ]
        };
        let (clipped_triangle, clipped_len) = clip_triangle_to_rect(&triangle, pane_rect);
        if clipped_len >= 3 {
            let (distance, point) =
                polygon_distance(&clipped_triangle[..clipped_len], screen_x, screen_y);
            if distance <= self.tolerance {
                best = Some((distance, point));
            }
        }

        let shaft_top = if up { center_y } else { center_y - half_arrow };
        let shaft_bottom = if up { center_y + half_arrow } else { center_y };
        let shaft_hit = if half_base == 0.0 {
            let start = ScreenPoint {
                x: center_x,
                y: shaft_top,
            };
            let end = ScreenPoint {
                x: center_x,
                y: shaft_bottom,
            };
            clip_segment_to_rect(start, end, pane_rect).and_then(|(start, end)| {
                let (distance, point) = segment_distance(
                    ScreenPoint {
                        x: screen_x,
                        y: screen_y,
                    },
                    start,
                    end,
                );
                (distance <= self.tolerance).then_some((distance, point))
            })
        } else {
            HitRect::new(
                center_x - half_base,
                shaft_top,
                center_x + half_base,
                shaft_bottom,
            )
            .and_then(|rect| rect.intersection(pane_rect))
            .and_then(|shaft| {
                let (distance, point) = shaft.distance_to(screen_x, screen_y);
                (distance <= self.tolerance).then_some((distance, point))
            })
        };
        if let Some((distance, point)) = shaft_hit
            && best.is_none_or(|(best_distance, _)| distance < best_distance)
        {
            best = Some((distance, point));
        }
        best
    }
}

fn clipped_circle_distance(
    center_x: f64,
    center_y: f64,
    radius: f64,
    x: f64,
    y: f64,
    clip: Rect,
) -> Option<(f64, ScreenPoint)> {
    if radius < 0.0 || !radius.is_finite() || !clip.is_valid() {
        return None;
    }
    let dx = x - center_x;
    let dy = y - center_y;
    let length = dx.hypot(dy);
    if length <= radius {
        return Some((0.0, ScreenPoint { x, y }));
    }

    let mut best: Option<(f64, ScreenPoint)> = None;
    if length > 0.0 {
        let point = ScreenPoint {
            x: center_x + dx / length * radius,
            y: center_y + dy / length * radius,
        };
        if point.x >= clip.left
            && point.x <= clip.right
            && point.y >= clip.top
            && point.y <= clip.bottom
        {
            best = Some(((x - point.x).hypot(y - point.y), point));
        }
    }

    for edge_x in [clip.left, clip.right] {
        let offset = edge_x - center_x;
        let remainder = radius * radius - offset * offset;
        if remainder >= 0.0 {
            let delta = remainder.sqrt();
            for edge_y in [center_y - delta, center_y + delta] {
                if edge_y >= clip.top && edge_y <= clip.bottom {
                    let point = ScreenPoint {
                        x: edge_x,
                        y: edge_y,
                    };
                    let candidate = ((x - point.x).hypot(y - point.y), point);
                    if best.is_none_or(|current| candidate.0 < current.0) {
                        best = Some(candidate);
                    }
                }
            }
        }
    }
    for edge_y in [clip.top, clip.bottom] {
        let offset = edge_y - center_y;
        let remainder = radius * radius - offset * offset;
        if remainder >= 0.0 {
            let delta = remainder.sqrt();
            for edge_x in [center_x - delta, center_x + delta] {
                if edge_x >= clip.left && edge_x <= clip.right {
                    let point = ScreenPoint {
                        x: edge_x,
                        y: edge_y,
                    };
                    let candidate = ((x - point.x).hypot(y - point.y), point);
                    if best.is_none_or(|current| candidate.0 < current.0) {
                        best = Some(candidate);
                    }
                }
            }
        }
    }
    best
}

fn clip_segment_to_rect(
    start: ScreenPoint,
    end: ScreenPoint,
    clip: Rect,
) -> Option<(ScreenPoint, ScreenPoint)> {
    if !clip.is_valid() {
        return None;
    }
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let mut t_enter: f64 = 0.0;
    let mut t_exit: f64 = 1.0;

    for (p, q) in [
        (-dx, start.x - clip.left),
        (dx, clip.right - start.x),
        (-dy, start.y - clip.top),
        (dy, clip.bottom - start.y),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let ratio = q / p;
        if p < 0.0 {
            t_enter = t_enter.max(ratio);
        } else {
            t_exit = t_exit.min(ratio);
        }
        if t_enter > t_exit {
            return None;
        }
    }

    Some((
        ScreenPoint {
            x: start.x + t_enter * dx,
            y: start.y + t_enter * dy,
        },
        ScreenPoint {
            x: start.x + t_exit * dx,
            y: start.y + t_exit * dy,
        },
    ))
}

fn clip_triangle_to_rect(points: &[ScreenPoint; 3], clip: Rect) -> ([ScreenPoint; 8], usize) {
    let empty = ScreenPoint { x: 0.0, y: 0.0 };
    let mut polygon = [empty; 8];
    polygon[..3].copy_from_slice(points);
    let mut polygon_len = 3;

    for edge in 0..4 {
        if polygon_len == 0 {
            break;
        }
        let mut output = [empty; 8];
        let mut output_len = 0;
        let inside = |point: ScreenPoint| match edge {
            0 => point.x >= clip.left,
            1 => point.x <= clip.right,
            2 => point.y >= clip.top,
            _ => point.y <= clip.bottom,
        };
        let intersection = |start: ScreenPoint, end: ScreenPoint| match edge {
            0 | 1 => {
                let x = if edge == 0 { clip.left } else { clip.right };
                let t = (x - start.x) / (end.x - start.x);
                ScreenPoint {
                    x,
                    y: start.y + t * (end.y - start.y),
                }
            }
            _ => {
                let y = if edge == 2 { clip.top } else { clip.bottom };
                let t = (y - start.y) / (end.y - start.y);
                ScreenPoint {
                    x: start.x + t * (end.x - start.x),
                    y,
                }
            }
        };

        let mut previous = polygon[polygon_len - 1];
        for current in polygon[..polygon_len].iter().copied() {
            let previous_inside = inside(previous);
            let current_inside = inside(current);
            match (previous_inside, current_inside) {
                (true, true) => {
                    output[output_len] = current;
                    output_len += 1;
                }
                (true, false) => {
                    output[output_len] = intersection(previous, current);
                    output_len += 1;
                }
                (false, true) => {
                    output[output_len] = intersection(previous, current);
                    output_len += 1;
                    output[output_len] = current;
                    output_len += 1;
                }
                (false, false) => {}
            }
            previous = current;
        }
        polygon = output;
        polygon_len = output_len;
    }
    (polygon, polygon_len)
}

fn point_on_segment(point: ScreenPoint, start: ScreenPoint, end: ScreenPoint) -> bool {
    let cross = (point.x - start.x) * (end.y - start.y) - (point.y - start.y) * (end.x - start.x);
    cross.abs() <= 1e-9
        && point.x >= start.x.min(end.x)
        && point.x <= start.x.max(end.x)
        && point.y >= start.y.min(end.y)
        && point.y <= start.y.max(end.y)
}

fn polygon_distance(points: &[ScreenPoint], x: f64, y: f64) -> (f64, ScreenPoint) {
    let point = ScreenPoint { x, y };
    let mut inside = false;
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        if point_on_segment(point, a, b) {
            return (0.0, point);
        }
        if (a.y > y) != (b.y > y) && x < (b.x - a.x) * (y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    if inside {
        return (0.0, point);
    }
    (0..points.len())
        .map(|index| segment_distance(point, points[index], points[(index + 1) % points.len()]))
        .min_by(|left, right| left.0.total_cmp(&right.0))
        .unwrap_or((f64::INFINITY, point))
}

impl HitTestable for SeriesMarkerRenderHitTest {
    fn hit_test(&self, ctx: &HitTestContext) -> Option<HitResult> {
        let pane_rect = ctx.layout.pane_rect(self.marker.pane_id)?;
        if ctx.screen_x < pane_rect.left
            || ctx.screen_x > pane_rect.right
            || ctx.screen_y < pane_rect.top
            || ctx.screen_y > pane_rect.bottom
        {
            return None;
        }
        self.hit_test_at(ctx.screen_x, ctx.screen_y, pane_rect)
    }

    fn hit_test_in_pane(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        if ctx.pane_id() != self.marker.pane_id || !ctx.is_inside_plot() {
            return None;
        }
        let legacy = ctx.hit_test_context();
        self.hit_test_at(legacy.screen_x, legacy.screen_y, ctx.plot_rect())
    }
}

/// Scene-owned marker hit-test candidates, ordered from back to front in paint order.
#[derive(Debug, Clone)]
pub struct SceneSeriesMarkerHitTestCandidates {
    objects: Vec<PaneHitTestObject<SeriesMarkerRenderHitTest>>,
}

impl SceneSeriesMarkerHitTestCandidates {
    /// Builds marker hit-test candidates from the marker render layer.
    ///
    /// Candidates are sorted by marker layer, owning-series z-order, timestamp,
    /// and collection order so reverse iteration follows visual paint order.
    pub fn new(layer: &RenderLayer, tolerance: f64) -> Option<Self> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return None;
        }
        let mut markers = layer.series_markers.iter().enumerate().collect::<Vec<_>>();
        markers.sort_by_key(|(index, marker)| {
            let layer = match marker.z_order {
                SeriesMarkerZOrder::Normal => 0_u8,
                SeriesMarkerZOrder::AboveSeries => 1,
                SeriesMarkerZOrder::Top => 2,
            };
            (
                layer,
                marker.series_z_order,
                marker.timestamp_ms,
                marker.collection_index,
                *index,
            )
        });
        let objects = markers
            .into_iter()
            .filter_map(|(_, marker)| {
                SeriesMarkerRenderHitTest::new(marker.clone(), tolerance)
                    .map(|adapter| PaneHitTestObject::new(marker.pane_id, adapter))
            })
            .collect();
        Some(Self { objects })
    }

    /// Returns the nearest marker hit, preferring the visually topmost marker on equal distances.
    pub fn hit_test(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitTesterResult> {
        hit_test_objects_in_pane(&self.objects, ctx)
    }

    /// Returns all matching markers in front-to-back paint order.
    pub fn hit_test_all(&self, ctx: &PaneHitTestContext<'_>) -> Vec<(usize, HitResult)> {
        hit_test_all_in_pane(&self.objects, ctx)
    }

    /// Returns the number of valid marker candidates.
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    /// Returns whether no valid marker candidates were produced.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }
}
/// Hit-test adapter for the rendered horizontal line of a current-price marker.
#[derive(Debug, Clone)]
pub struct PriceLineRenderHitTest {
    marker: CurrentPriceMarker,
    tolerance: f64,
}

impl PriceLineRenderHitTest {
    /// Creates a price-line hit tester from rendered marker geometry and pixel tolerance.
    ///
    /// Returns `None` when the tolerance is negative or non-finite. Invalid marker geometry is
    /// skipped during hit testing and scene candidate construction.
    pub fn new(marker: CurrentPriceMarker, tolerance: f64) -> Option<Self> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return None;
        }
        Some(Self { marker, tolerance })
    }

    /// Returns the rendered current-price marker used by this adapter.
    pub fn marker(&self) -> &CurrentPriceMarker {
        &self.marker
    }

    /// Returns the pointer tolerance in screen pixels.
    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }

    fn line_rect(&self) -> Option<HitRect> {
        if !self.marker.price.is_finite()
            || !self.marker.y.is_finite()
            || !self.marker.line_start_x.is_finite()
            || !self.marker.line_end_x.is_finite()
            || self.marker.line_end_x <= self.marker.line_start_x
            || !self.marker.line_width.is_finite()
            || self.marker.line_width <= 0.0
        {
            return None;
        }
        let half_width = f64::from(self.marker.line_width) * 0.5;
        HitRect::new(
            f64::from(self.marker.line_start_x),
            f64::from(self.marker.y) - half_width,
            f64::from(self.marker.line_end_x),
            f64::from(self.marker.y) + half_width,
        )
    }

    fn hit_test_at(
        &self,
        screen_x: f64,
        screen_y: f64,
        data_index: f64,
        plot_rect: Rect,
    ) -> Option<HitResult> {
        if !screen_x.is_finite() || !screen_y.is_finite() || !data_index.is_finite() {
            return None;
        }
        let rect = self.line_rect()?.intersection(plot_rect)?;
        let (distance, screen_point) = rect.distance_to(screen_x, screen_y);
        if distance > self.tolerance {
            return None;
        }
        Some(HitResult {
            kind: HitKind::PriceLine {
                price: self.marker.price,
            },
            screen_point,
            data_point: DataPoint {
                index: data_index,
                price: self.marker.price,
            },
            distance,
        })
    }
}

impl HitTestable for PriceLineRenderHitTest {
    fn hit_test(&self, ctx: &HitTestContext) -> Option<HitResult> {
        let data = ctx.cursor_to_data()?;
        self.hit_test_at(ctx.screen_x, ctx.screen_y, data.index, ctx.layout.plot)
    }

    fn hit_test_in_pane(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        let data = ctx.cursor_to_data()?;
        let legacy = ctx.hit_test_context();
        self.hit_test_at(
            legacy.screen_x,
            legacy.screen_y,
            data.index,
            ctx.plot_rect(),
        )
    }
}

/// Pane-scoped current-price line candidates composed from a renderer-neutral [`RenderLayer`].
pub struct ScenePriceLineHitTestCandidates {
    objects: Vec<PaneHitTestObject<PriceLineRenderHitTest>>,
}

impl ScenePriceLineHitTestCandidates {
    /// Builds price-line candidates from per-axis markers, falling back to the legacy primary marker.
    ///
    /// Returns `None` when the tolerance is negative or non-finite. Invalid marker geometry is
    /// ignored; an empty layer produces an empty candidate set.
    pub fn new(layer: &RenderLayer, tolerance: f64) -> Option<Self> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return None;
        }

        let mut objects = Vec::new();
        if layer.price_axes.is_empty() {
            if let Some(marker) = layer.current_price_marker.as_ref() {
                let adapter = PriceLineRenderHitTest::new(marker.clone(), tolerance)?;
                if adapter.line_rect().is_some() {
                    objects.push(PaneHitTestObject::new(PaneId::PRIMARY, adapter));
                }
            }
        } else {
            for axis in &layer.price_axes {
                let Some(marker) = axis.current_price_marker.as_ref() else {
                    continue;
                };
                let Some(adapter) = PriceLineRenderHitTest::new(marker.clone(), tolerance) else {
                    continue;
                };
                if adapter.line_rect().is_some() {
                    objects.push(PaneHitTestObject::new(axis.pane_id, adapter));
                }
            }
        }

        Some(Self { objects })
    }

    /// Returns the number of valid price-line markers represented by these candidates.
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    /// Returns whether no valid price-line markers were found.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// Returns the nearest current-price line hit in the selected pane.
    pub fn hit_test(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        hit_test_objects_in_pane(&self.objects, ctx).map(|result| result.hit)
    }

    /// Returns every current-price line hit in the selected pane, front-to-back.
    pub fn hit_test_all(&self, ctx: &PaneHitTestContext<'_>) -> Vec<HitResult> {
        hit_test_all_in_pane(&self.objects, ctx)
            .into_iter()
            .map(|(_, hit)| hit)
            .collect()
    }
}

/// Hit-test adapter for a rendered current-price badge in a visible price-axis gutter.
#[derive(Debug, Clone)]
pub struct PriceAxisMarkerRenderHitTest {
    marker: CurrentPriceMarker,
    side: PriceScaleSide,
    tolerance: f64,
}

impl PriceAxisMarkerRenderHitTest {
    /// Creates an axis-badge hit tester from rendered marker geometry and pixel tolerance.
    ///
    /// Overlay scales have no visible axis badge and are rejected. Invalid badge geometry is
    /// skipped during scene candidate construction.
    pub fn new(marker: CurrentPriceMarker, side: PriceScaleSide, tolerance: f64) -> Option<Self> {
        if !tolerance.is_finite()
            || tolerance < 0.0
            || side == PriceScaleSide::Overlay
            || marker.axis_on_left != (side == PriceScaleSide::Left)
        {
            return None;
        }
        let adapter = Self {
            marker,
            side,
            tolerance,
        };
        adapter.badge_rect()?;
        Some(adapter)
    }

    /// Returns the rendered current-price marker used by this adapter.
    pub fn marker(&self) -> &CurrentPriceMarker {
        &self.marker
    }

    /// Returns the visible side that owns the badge.
    pub fn side(&self) -> PriceScaleSide {
        self.side
    }

    /// Returns the pointer tolerance in screen pixels.
    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }

    fn badge_rect(&self) -> Option<HitRect> {
        HitRect::new(
            f64::from(self.marker.axis_marker_left),
            f64::from(self.marker.axis_marker_top),
            f64::from(self.marker.axis_marker_right),
            f64::from(self.marker.axis_marker_bottom),
        )
    }

    fn hit_test_in_layout(
        &self,
        screen_x: f64,
        screen_y: f64,
        pane_id: PaneId,
        viewport: &crate::scene::ChartViewportSnapshot,
        layout: &crate::layout::ChartLayout,
        candle_count: usize,
    ) -> Option<HitResult> {
        if candle_count == 0
            || !screen_x.is_finite()
            || !screen_y.is_finite()
            || !self.marker.price.is_finite()
        {
            return None;
        }
        let pane = layout.pane_rect(pane_id)?;
        let axis_rects = match self.side {
            PriceScaleSide::Left => &layout.left_price_axes,
            PriceScaleSide::Right => &layout.right_price_axes,
            PriceScaleSide::Overlay => return None,
        };
        let badge = self.badge_rect()?;
        let axis_clip = axis_rects
            .iter()
            .filter_map(|rect| {
                let clipped = Rect::new(
                    rect.left,
                    rect.top.max(pane.top),
                    rect.right,
                    rect.bottom.min(pane.bottom),
                );
                if clipped.is_valid() {
                    Some(clipped)
                } else {
                    None
                }
            })
            .find_map(|rect| badge.intersection(rect))?;
        let (distance, screen_point) = axis_clip.distance_to(screen_x, screen_y);
        if distance > self.tolerance {
            return None;
        }
        let plot_x = screen_x.clamp(pane.left, pane.right);
        let index = viewport
            .screen_to_logical(
                plot_x - pane.left,
                candle_count.checked_sub(1),
                pane.width(),
            )
            .round()
            .clamp(0.0, candle_count as f64 - 1.0);
        Some(HitResult {
            kind: HitKind::AxisLabel {
                axis: super::HitAxis::Price,
                label: self.marker.label.clone(),
            },
            screen_point,
            data_point: DataPoint {
                index,
                price: self.marker.price,
            },
            distance,
        })
    }
}

impl HitTestable for PriceAxisMarkerRenderHitTest {
    fn hit_test(&self, ctx: &HitTestContext) -> Option<HitResult> {
        self.hit_test_in_layout(
            ctx.screen_x,
            ctx.screen_y,
            PaneId::PRIMARY,
            ctx.viewport,
            ctx.layout,
            ctx.candle_count,
        )
    }

    fn hit_test_in_pane(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        let legacy = ctx.hit_test_context();
        self.hit_test_in_layout(
            legacy.screen_x,
            legacy.screen_y,
            ctx.pane_id(),
            legacy.viewport,
            legacy.layout,
            legacy.candle_count,
        )
    }
}

/// Pane-scoped current-price axis-badge candidates composed from a renderer-neutral render layer.
pub struct ScenePriceAxisMarkerHitTestCandidates {
    objects: Vec<PaneHitTestObject<PriceAxisMarkerRenderHitTest>>,
}

impl ScenePriceAxisMarkerHitTestCandidates {
    /// Builds visible price-axis badge candidates from per-axis markers.
    ///
    /// The legacy primary marker uses its `axis_on_left` flag when no per-axis
    /// render layers are present. Invalid geometry and overlay scales are ignored.
    pub fn new(layer: &RenderLayer, tolerance: f64) -> Option<Self> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return None;
        }
        let mut objects = Vec::new();
        if layer.price_axes.is_empty() {
            if let Some(marker) = layer.current_price_marker.as_ref()
                && let Some(adapter) = PriceAxisMarkerRenderHitTest::new(
                    marker.clone(),
                    if marker.axis_on_left {
                        PriceScaleSide::Left
                    } else {
                        PriceScaleSide::Right
                    },
                    tolerance,
                )
            {
                objects.push(PaneHitTestObject::new(PaneId::PRIMARY, adapter));
            }
        } else {
            for axis in &layer.price_axes {
                let Some(marker) = axis.current_price_marker.as_ref() else {
                    continue;
                };
                let Some(adapter) =
                    PriceAxisMarkerRenderHitTest::new(marker.clone(), axis.side, tolerance)
                else {
                    continue;
                };
                objects.push(PaneHitTestObject::new(axis.pane_id, adapter));
            }
        }
        Some(Self { objects })
    }

    /// Returns the number of valid visible axis badges represented by these candidates.
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    /// Returns whether no visible axis badges were found.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// Returns the nearest axis-badge hit in the selected pane, including gutter coordinates.
    pub fn hit_test(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        select_best_hit(
            self.objects
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, object)| object.pane_id() == ctx.pane_id())
                .map(|(index, object)| (index, object.object())),
            |object| object.hit_test_in_pane(ctx),
        )
        .map(|result| result.hit)
    }

    /// Returns all matching axis badges in front-to-back order, including gutter coordinates.
    pub fn hit_test_all(&self, ctx: &PaneHitTestContext<'_>) -> Vec<HitResult> {
        collect_hits(
            self.objects
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, object)| object.pane_id() == ctx.pane_id())
                .map(|(index, object)| (index, object.object())),
            |object| object.hit_test_in_pane(ctx),
        )
        .into_iter()
        .map(|(_, hit)| hit)
        .collect()
    }
}
/// Hit-test adapter for one rendered crosshair axis badge.
#[derive(Debug, Clone)]
pub struct CrosshairLabelRenderHitTest {
    rect: HitRect,
    pane_id: PaneId,
    axis: super::HitAxis,
    label: String,
    price: f64,
    index: f64,
    tolerance: f64,
}

impl CrosshairLabelRenderHitTest {
    /// Creates a hit tester from a rendered crosshair badge rectangle.
    ///
    /// Returns None for invalid geometry, non-finite data coordinates, or invalid tolerance.
    pub fn new(
        rect: Rect,
        pane_id: PaneId,
        axis: super::HitAxis,
        label: String,
        price: f64,
        index: f64,
        tolerance: f64,
    ) -> Option<Self> {
        if !price.is_finite() || !index.is_finite() || !tolerance.is_finite() || tolerance < 0.0 {
            return None;
        }
        let rect = HitRect::new(rect.left, rect.top, rect.right, rect.bottom)?;
        Some(Self {
            rect,
            pane_id,
            axis,
            label,
            price,
            index,
            tolerance,
        })
    }

    /// Returns the pane that owns this crosshair badge.
    pub fn pane_id(&self) -> PaneId {
        self.pane_id
    }

    /// Returns the axis represented by this badge.
    pub fn axis(&self) -> super::HitAxis {
        self.axis
    }

    /// Returns the formatted label displayed by this badge.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Returns the pointer tolerance in screen pixels.
    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }

    fn clipped_rect(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitRect> {
        let legacy = ctx.hit_test_context();
        let pane = legacy.layout.pane_rect(self.pane_id)?;
        match self.axis {
            super::HitAxis::Price => {
                let axis_rects = legacy
                    .layout
                    .left_price_axes
                    .iter()
                    .chain(legacy.layout.right_price_axes.iter());
                axis_rects
                    .filter_map(|rect| {
                        let clipped = Rect::new(
                            rect.left,
                            rect.top.max(pane.top),
                            rect.right,
                            rect.bottom.min(pane.bottom),
                        );
                        if clipped.is_valid() {
                            Some(clipped)
                        } else {
                            None
                        }
                    })
                    .find_map(|rect| self.rect.intersection(rect))
            }
            super::HitAxis::Time => self.rect.intersection(legacy.layout.time_axis),
        }
    }

    fn hit_test_in_pane_context(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        if ctx.pane_id() != self.pane_id {
            return None;
        }
        let legacy = ctx.hit_test_context();
        if !legacy.screen_x.is_finite() || !legacy.screen_y.is_finite() {
            return None;
        }
        let rect = self.clipped_rect(ctx)?;
        let (distance, screen_point) = rect.distance_to(legacy.screen_x, legacy.screen_y);
        if distance > self.tolerance {
            return None;
        }
        Some(HitResult {
            kind: HitKind::AxisLabel {
                axis: self.axis,
                label: self.label.clone(),
            },
            screen_point,
            data_point: DataPoint {
                index: self.index,
                price: self.price,
            },
            distance,
        })
    }
}

impl HitTestable for CrosshairLabelRenderHitTest {
    fn hit_test(&self, ctx: &HitTestContext) -> Option<HitResult> {
        if self.pane_id != PaneId::PRIMARY {
            return None;
        }
        let pane_ctx = HitTestContext::new_for_pane(
            ctx.viewport,
            ctx.layout,
            self.pane_id,
            ctx.screen_x,
            ctx.screen_y,
            ctx.candle_count,
        )?;
        self.hit_test_in_pane_context(&pane_ctx)
    }

    fn hit_test_in_pane(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        self.hit_test_in_pane_context(ctx)
    }
}

/// Hit-test candidates for rendered crosshair price and time-axis badges.
pub struct SceneCrosshairLabelHitTestCandidates {
    objects: Vec<CrosshairLabelRenderHitTest>,
}

impl SceneCrosshairLabelHitTestCandidates {
    fn marker_rect(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
        Rect::new(
            f64::from(left),
            f64::from(top),
            f64::from(right),
            f64::from(bottom),
        )
    }

    /// Builds crosshair badge candidates from a renderer-neutral render layer.
    ///
    /// Per-scale price badges are preferred; the primary price badge is used as a legacy
    /// fallback when no per-scale labels are available. The time badge is included when labeled.
    pub fn new(layer: &RenderLayer, tolerance: f64) -> Option<Self> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return None;
        }
        let mut objects = Vec::new();
        let Some(crosshair) = layer.crosshair.as_ref() else {
            return Some(Self { objects });
        };

        if !crosshair.time_label.is_empty()
            && let Some(adapter) = CrosshairLabelRenderHitTest::new(
                Self::marker_rect(
                    crosshair.time_marker_left,
                    crosshair.time_marker_top,
                    crosshair.time_marker_right,
                    crosshair.time_marker_bottom,
                ),
                crosshair.pane_id,
                super::HitAxis::Time,
                crosshair.time_label.clone(),
                crosshair.price,
                crosshair.index as f64,
                tolerance,
            )
        {
            objects.push(adapter);
        }

        if crosshair.price_labels.is_empty() {
            if !crosshair.price_label.is_empty()
                && let Some(adapter) = CrosshairLabelRenderHitTest::new(
                    Self::marker_rect(
                        crosshair.price_marker_left,
                        crosshair.price_marker_top,
                        crosshair.price_marker_right,
                        crosshair.price_marker_bottom,
                    ),
                    crosshair.pane_id,
                    super::HitAxis::Price,
                    crosshair.price_label.clone(),
                    crosshair.price,
                    crosshair.index as f64,
                    tolerance,
                )
            {
                objects.push(adapter);
            }
        } else {
            for label in &crosshair.price_labels {
                if let Some(adapter) = CrosshairLabelRenderHitTest::new(
                    Self::marker_rect(
                        label.marker_left,
                        label.marker_top,
                        label.marker_right,
                        label.marker_bottom,
                    ),
                    crosshair.pane_id,
                    super::HitAxis::Price,
                    label.label.clone(),
                    label.price,
                    crosshair.index as f64,
                    tolerance,
                ) {
                    objects.push(adapter);
                }
            }
        }
        Some(Self { objects })
    }

    /// Returns the number of valid crosshair badges represented by these candidates.
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    /// Returns whether no valid crosshair badges were found.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// Returns the nearest crosshair badge hit in the selected pane.
    pub fn hit_test(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        select_best_hit(self.objects.iter().enumerate().rev(), |object| {
            object.hit_test_in_pane_context(ctx)
        })
        .map(|result| result.hit)
    }

    /// Returns all matching crosshair badge hits in front-to-back order.
    pub fn hit_test_all(&self, ctx: &PaneHitTestContext<'_>) -> Vec<HitResult> {
        collect_hits(self.objects.iter().enumerate().rev(), |object| {
            object.hit_test_in_pane_context(ctx)
        })
        .into_iter()
        .map(|(_, hit)| hit)
        .collect()
    }
}
/// Hit-test adapter for one rendered crosshair line.
#[derive(Debug, Clone)]
pub struct CrosshairLineRenderHitTest {
    rect: HitRect,
    pane_id: PaneId,
    axis: super::HitAxis,
    price: f64,
    index: f64,
    tolerance: f64,
}

impl CrosshairLineRenderHitTest {
    /// Creates a line hit tester from rendered stroke geometry and crosshair coordinates.
    ///
    /// Returns None for invalid geometry, non-finite data coordinates, or invalid tolerance.
    pub fn new(
        rect: Rect,
        pane_id: PaneId,
        axis: super::HitAxis,
        price: f64,
        index: f64,
        tolerance: f64,
    ) -> Option<Self> {
        if (axis == super::HitAxis::Price && !price.is_finite())
            || !index.is_finite()
            || !tolerance.is_finite()
            || tolerance < 0.0
        {
            return None;
        }
        let rect = HitRect::new(rect.left, rect.top, rect.right, rect.bottom)?;
        Some(Self {
            rect,
            pane_id,
            axis,
            price,
            index,
            tolerance,
        })
    }

    /// Returns the pane that owns the horizontal crosshair line.
    pub fn pane_id(&self) -> PaneId {
        self.pane_id
    }

    /// Returns the crosshair axis represented by this line.
    pub fn axis(&self) -> super::HitAxis {
        self.axis
    }

    /// Returns the pointer tolerance in screen pixels.
    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }

    fn hit_test_in_pane_context(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        if self.axis == super::HitAxis::Price && ctx.pane_id() != self.pane_id {
            return None;
        }
        let rect = self.rect.intersection(ctx.plot_rect())?;
        let (distance, screen_point) = rect.distance_to(
            ctx.hit_test_context().screen_x,
            ctx.hit_test_context().screen_y,
        );
        if distance > self.tolerance {
            return None;
        }
        let mut data_point = ctx.cursor_to_data()?;
        match self.axis {
            super::HitAxis::Time => data_point.index = self.index,
            super::HitAxis::Price => data_point.price = self.price,
        }
        Some(HitResult {
            kind: HitKind::Crosshair { axis: self.axis },
            screen_point,
            data_point,
            distance,
        })
    }
}

fn pane_id_at_pointer(ctx: &HitTestContext<'_>) -> Option<PaneId> {
    let pane_id = ctx.layout.pane_id_at_y(ctx.screen_y)?;
    let pane_rect = ctx.layout.pane_rect(pane_id)?;
    (ctx.screen_x >= pane_rect.left && ctx.screen_x <= pane_rect.right).then_some(pane_id)
}

impl HitTestable for CrosshairLineRenderHitTest {
    fn hit_test(&self, ctx: &HitTestContext) -> Option<HitResult> {
        let pane_id = pane_id_at_pointer(ctx)?;
        let pane_ctx = HitTestContext::new_for_pane(
            ctx.viewport,
            ctx.layout,
            pane_id,
            ctx.screen_x,
            ctx.screen_y,
            ctx.candle_count,
        )?;
        self.hit_test_in_pane_context(&pane_ctx)
    }

    fn hit_test_in_pane(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        self.hit_test_in_pane_context(ctx)
    }
}

/// Hit-test candidates for the rendered vertical time and horizontal price crosshair lines.
pub struct SceneCrosshairLineHitTestCandidates {
    objects: Vec<CrosshairLineRenderHitTest>,
}

impl SceneCrosshairLineHitTestCandidates {
    /// Builds crosshair line candidates from a renderer-neutral render layer.
    ///
    /// The vertical line is clipped independently to each pane in the plot stack. The
    /// horizontal line is selectable only in the pane that owns the crosshair.
    pub fn new(layer: &RenderLayer, tolerance: f64) -> Option<Self> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return None;
        }
        let mut objects = Vec::new();
        let Some(crosshair) = layer.crosshair.as_ref() else {
            return Some(Self { objects });
        };
        if !crosshair.line_width.is_finite() || crosshair.line_width <= 0.0 {
            return Some(Self { objects });
        }

        let half_width = f64::from(crosshair.line_width) / 2.0;
        if crosshair.x.is_finite()
            && let Some(vertical) = CrosshairLineRenderHitTest::new(
                Rect::new(
                    f64::from(crosshair.x) - half_width,
                    f64::from(crosshair.vertical_line_top),
                    f64::from(crosshair.x) + half_width,
                    f64::from(crosshair.vertical_line_bottom),
                ),
                crosshair.pane_id,
                super::HitAxis::Time,
                crosshair.price,
                crosshair.index as f64,
                tolerance,
            )
        {
            objects.push(vertical);
        }
        if crosshair.y.is_finite()
            && crosshair.price.is_finite()
            && let Some(horizontal) = CrosshairLineRenderHitTest::new(
                Rect::new(
                    f64::from(crosshair.horizontal_line_left),
                    f64::from(crosshair.y) - half_width,
                    f64::from(crosshair.horizontal_line_right),
                    f64::from(crosshair.y) + half_width,
                ),
                crosshair.pane_id,
                super::HitAxis::Price,
                crosshair.price,
                crosshair.index as f64,
                tolerance,
            )
        {
            objects.push(horizontal);
        }
        Some(Self { objects })
    }

    /// Returns the number of valid crosshair lines represented by these candidates.
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    /// Returns whether no valid crosshair lines were found.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// Returns the nearest crosshair line hit in the selected pane.
    pub fn hit_test(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        select_best_hit(self.objects.iter().enumerate().rev(), |object| {
            object.hit_test_in_pane_context(ctx)
        })
        .map(|result| result.hit)
    }

    /// Returns all matching crosshair line hits in front-to-back order.
    pub fn hit_test_all(&self, ctx: &PaneHitTestContext<'_>) -> Vec<HitResult> {
        collect_hits(self.objects.iter().enumerate().rev(), |object| {
            object.hit_test_in_pane_context(ctx)
        })
        .into_iter()
        .map(|(_, hit)| hit)
        .collect()
    }
}
enum SceneSeriesLayerRef<'a> {
    Candlestick(&'a SeriesRenderLayer),
    Histogram(&'a HistogramRenderLayer),
}

impl SceneSeriesLayerRef<'_> {
    fn z_order(&self) -> usize {
        match self {
            Self::Candlestick(layer) => layer.z_order,
            Self::Histogram(layer) => layer.z_order,
        }
    }
}

enum SceneHitTestObject {
    Candlestick {
        series_id: HitSeriesId,
        series_z_order: usize,
        adapter: CandleRenderHitTest,
    },
    Histogram {
        series_id: HitSeriesId,
        series_z_order: usize,
        adapter: HistogramRenderHitTest,
    },
}

impl SceneHitTestObject {
    fn with_series_identity(mut hit: HitResult, series_id: HitSeriesId) -> HitResult {
        hit.kind = HitKind::Series { series_id };
        hit
    }
}

impl HitTestable for SceneHitTestObject {
    fn hit_test(&self, ctx: &HitTestContext) -> Option<HitResult> {
        match self {
            Self::Candlestick {
                series_id, adapter, ..
            } => {
                let pane_id = ctx.layout.pane_id_at_y(ctx.screen_y)?;
                let pane_rect = ctx.layout.pane_rect(pane_id)?;
                adapter
                    .hit_test_at(
                        ctx.screen_x,
                        ctx.screen_y,
                        ctx.cursor_to_data_for_series(crate::series::SeriesId::new(series_id.0))?,
                        pane_rect,
                    )
                    .map(|hit| Self::with_series_identity(hit, *series_id))
            }
            Self::Histogram { adapter, .. } => adapter.hit_test(ctx),
        }
    }

    fn hit_test_in_pane(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        match self {
            Self::Candlestick {
                series_id, adapter, ..
            } => {
                let legacy = ctx.hit_test_context();
                adapter
                    .hit_test_at(
                        legacy.screen_x,
                        legacy.screen_y,
                        ctx.cursor_to_data_for_series(crate::series::SeriesId::new(series_id.0))?,
                        ctx.plot_rect(),
                    )
                    .map(|hit| Self::with_series_identity(hit, *series_id))
            }
            Self::Histogram { adapter, .. } => adapter.hit_test_in_pane(ctx),
        }
    }
}

/// Pane-scoped hit-test candidates composed from a renderer-neutral [`RenderLayer`].
///
/// Candlestick and histogram series are merged by their shared series z-order, then marker
/// candidates are composed into the same arbitration path. Nearest-hit selection uses geometry
/// distance first and renderer paint order for ties, with pane-local clipping and data mapping.
pub struct SceneHitTestCandidates {
    objects: Vec<PaneHitTestObject<SceneHitTestObject>>,
    markers: SceneSeriesMarkerHitTestCandidates,
}

impl SceneHitTestCandidates {
    /// Builds hit-test candidates from the visible candlestick and histogram render layers.
    ///
    /// Returns `None` when `tolerance` is negative or non-finite. Invalid or degenerate
    /// primitives are ignored; an otherwise valid empty layer produces an empty candidate set.
    pub fn new(layer: &RenderLayer, tolerance: f64) -> Option<Self> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return None;
        }

        let mut series_layers = layer
            .series
            .iter()
            .map(SceneSeriesLayerRef::Candlestick)
            .chain(
                layer
                    .histogram_series
                    .iter()
                    .map(SceneSeriesLayerRef::Histogram),
            )
            .collect::<Vec<_>>();
        series_layers.sort_by_key(SceneSeriesLayerRef::z_order);

        let mut objects = Vec::new();
        for series_layer in series_layers {
            match series_layer {
                SceneSeriesLayerRef::Candlestick(layer) => {
                    let series_id = HitSeriesId(layer.series_id.value());
                    for render in &layer.candles {
                        let Some(adapter) = CandleRenderHitTest::new(*render, tolerance) else {
                            continue;
                        };
                        if adapter.body_rect().is_none() && adapter.wick_rect().is_none() {
                            continue;
                        }
                        objects.push(PaneHitTestObject::new(
                            layer.pane_id,
                            SceneHitTestObject::Candlestick {
                                series_id,
                                series_z_order: layer.z_order,
                                adapter,
                            },
                        ));
                    }
                }
                SceneSeriesLayerRef::Histogram(layer) => {
                    let series_id = HitSeriesId(layer.series_id.value());
                    for render in &layer.bars {
                        let Some(adapter) =
                            HistogramRenderHitTest::new(*render, series_id, tolerance)
                        else {
                            continue;
                        };
                        if adapter.bar_rect().is_none() {
                            continue;
                        }
                        objects.push(PaneHitTestObject::new(
                            layer.pane_id,
                            SceneHitTestObject::Histogram {
                                series_id,
                                series_z_order: layer.z_order,
                                adapter,
                            },
                        ));
                    }
                }
            }
        }

        Some(Self {
            objects,
            markers: SceneSeriesMarkerHitTestCandidates::new(layer, tolerance)?,
        })
    }

    /// Returns the number of valid rendered series and marker primitives represented.
    pub fn len(&self) -> usize {
        self.objects.len() + self.markers.len()
    }

    /// Returns whether no valid rendered series or marker primitives were found.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty() && self.markers.is_empty()
    }

    /// Returns the nearest scene hit, applying marker paint-layer precedence on ties.
    pub fn hit_test(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        let series_hit = hit_test_objects_in_pane(&self.objects, ctx).map(|result| result.hit);
        let marker_hit = self.markers.hit_test(ctx);
        match (series_hit, marker_hit) {
            (None, None) => None,
            (Some(hit), None) => Some(hit),
            (None, Some(result)) => Some(result.hit),
            (Some(series), Some(marker)) => {
                let marker_order = self.marker_paint_order(marker.object_index);
                let series_order = self.series_paint_order(&series);
                if marker.hit.distance < series.distance
                    || (marker.hit.distance == series.distance && marker_order > series_order)
                {
                    Some(marker.hit)
                } else {
                    Some(series)
                }
            }
        }
    }

    /// Returns all scene hits, nearest first and paint order first on ties.
    pub fn hit_test_all(&self, ctx: &PaneHitTestContext<'_>) -> Vec<HitResult> {
        let mut hits = hit_test_all_in_pane(&self.objects, ctx)
            .into_iter()
            .map(|(_, hit)| (self.series_paint_order(&hit), hit))
            .collect::<Vec<_>>();
        hits.extend(
            self.markers
                .hit_test_all(ctx)
                .into_iter()
                .map(|(index, hit)| (self.marker_paint_order(index), hit)),
        );
        hits.sort_by(|(left_order, left), (right_order, right)| {
            left.distance
                .total_cmp(&right.distance)
                .then_with(|| right_order.cmp(left_order))
        });
        hits.into_iter().map(|(_, hit)| hit).collect()
    }

    fn series_paint_order(&self, hit: &HitResult) -> (u8, usize, u8) {
        let HitKind::Series { series_id } = hit.kind else {
            return (1, 0, 0);
        };
        let z_order = self
            .objects
            .iter()
            .find_map(|object| match object.object() {
                SceneHitTestObject::Candlestick {
                    series_id: candidate_id,
                    series_z_order,
                    ..
                }
                | SceneHitTestObject::Histogram {
                    series_id: candidate_id,
                    series_z_order,
                    ..
                } if *candidate_id == series_id => Some(*series_z_order),
                _ => None,
            })
            .unwrap_or(0);
        (1, z_order, 0)
    }

    fn marker_paint_order(&self, index: usize) -> (u8, usize, u8) {
        let marker = self.markers.objects[index].object().marker();
        let layer = match marker.z_order {
            SeriesMarkerZOrder::Normal => 1,
            SeriesMarkerZOrder::AboveSeries => 2,
            SeriesMarkerZOrder::Top => 3,
        };
        (layer, marker.series_z_order, 1)
    }
}

/// Volume-panel hit-test candidates composed from a renderer-neutral [`RenderLayer`].
///
/// Each volume bar is paired with the candle at the same vector position, matching
/// `build_geometry`'s index check and 1-pixel fallback width. Queries are restricted to the
/// dedicated volume panel and map the cursor through the configured maximum volume.
pub struct SceneVolumeHitTestCandidates {
    objects: Vec<VolumeRenderHitTest>,
}

impl SceneVolumeHitTestCandidates {
    /// Builds paired-volume hit-test candidates from a render layer.
    ///
    /// Returns `None` when the maximum volume is not positive and finite, or when the tolerance
    /// is negative or non-finite. Invalid or degenerate volume bars are ignored.
    pub fn new(
        layer: &RenderLayer,
        series_id: crate::series::SeriesId,
        max_volume: f64,
        tolerance: f64,
    ) -> Option<Self> {
        if !max_volume.is_finite() || max_volume <= 0.0 || !tolerance.is_finite() || tolerance < 0.0
        {
            return None;
        }

        let series_id = HitSeriesId(series_id.value());
        let mut objects = Vec::with_capacity(layer.volume_bars.len());
        for (position, render) in layer.volume_bars.iter().enumerate() {
            let candle_at_position = layer.candles.get(position).copied();
            let Some(adapter) = VolumeRenderHitTest::new(
                *render,
                series_id,
                candle_at_position,
                max_volume,
                tolerance,
            ) else {
                continue;
            };
            if adapter.bar_rect().is_some() {
                objects.push(adapter);
            }
        }

        Some(Self { objects })
    }

    /// Returns the number of valid rendered volume bars represented by these candidates.
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    /// Returns whether no valid volume bars were found.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// Returns the nearest volume-bar hit, preferring the front-most bar on ties.
    pub fn hit_test(&self, ctx: &HitTestContext<'_>) -> Option<HitResult> {
        hit_test_volume_objects(&self.objects, ctx).map(|result| result.hit)
    }

    /// Returns every matching volume-bar hit in front-to-back render order.
    pub fn hit_test_all(&self, ctx: &HitTestContext<'_>) -> Vec<HitResult> {
        hit_test_all_volume_objects(&self.objects, ctx)
            .into_iter()
            .map(|(_, hit)| hit)
            .collect()
    }
}

/// Hit-test adapter whose rectangle matches one rendered paired volume bar.
///
/// Pass the candle at the same slice position used by `build_geometry`; its body width is used
/// only when its logical index matches the volume bar. Otherwise the renderer's 1-pixel fallback
/// width is used.
#[derive(Debug, Clone, Copy)]
pub struct VolumeRenderHitTest {
    render: VolumeBarRender,
    series_id: HitSeriesId,
    width: f32,
    max_volume: f64,
    tolerance: f64,
}

impl VolumeRenderHitTest {
    /// Creates a volume hit-test adapter using the renderer's paired-candle width rule.
    pub fn new(
        render: VolumeBarRender,
        series_id: HitSeriesId,
        candle_at_position: Option<CandleRender>,
        max_volume: f64,
        tolerance: f64,
    ) -> Option<Self> {
        if !max_volume.is_finite() || max_volume <= 0.0 || !tolerance.is_finite() || tolerance < 0.0
        {
            return None;
        }
        let width = candle_at_position
            .filter(|candle| candle.index == render.index)
            .map(|candle| candle.body_width)
            .unwrap_or(1.0);
        Some(Self {
            render,
            series_id,
            width,
            max_volume,
            tolerance,
        })
    }

    /// Returns the rendered volume bar geometry used by this adapter.
    pub fn render(&self) -> VolumeBarRender {
        self.render
    }

    /// Returns the identity of the histogram series that owns the volume bar.
    pub fn series_id(&self) -> HitSeriesId {
        self.series_id
    }

    /// Returns the resolved width used by the renderer.
    pub fn width(&self) -> f32 {
        self.width
    }

    /// Returns the maximum volume used to map panel coordinates to values.
    pub fn max_volume(&self) -> f64 {
        self.max_volume
    }

    /// Returns the pointer tolerance in screen pixels.
    pub fn tolerance(&self) -> f64 {
        self.tolerance
    }

    fn bar_rect(&self) -> Option<HitRect> {
        if !self.render.height.is_finite()
            || self.render.height <= 0.0
            || !self.render.base_y.is_finite()
        {
            return None;
        }
        let half_width = self.width.abs() * 0.5;
        HitRect::new(
            f64::from(self.render.center_x - half_width),
            f64::from(self.render.base_y - self.render.height),
            f64::from(self.render.center_x + half_width),
            f64::from(self.render.base_y),
        )
    }
}

impl HitTestable for VolumeRenderHitTest {
    fn hit_test(&self, ctx: &HitTestContext) -> Option<HitResult> {
        if !ctx.is_inside_volume_panel() {
            return None;
        }
        let data_point = ctx.cursor_to_volume(self.max_volume)?;
        let rect = self.bar_rect()?.intersection(ctx.layout.volume_panel)?;
        let (distance, screen_point) = rect.distance_to(ctx.screen_x, ctx.screen_y);
        if distance > self.tolerance {
            return None;
        }
        Some(HitResult {
            kind: HitKind::Series {
                series_id: self.series_id,
            },
            screen_point,
            data_point: DataPoint {
                index: self.render.index as f64,
                price: data_point.price,
            },
            distance,
        })
    }
}

fn segment_distance(
    point: ScreenPoint,
    start: ScreenPoint,
    end: ScreenPoint,
) -> (f64, ScreenPoint) {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared > 0.0 {
        (((point.x - start.x) * dx + (point.y - start.y) * dy) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = ScreenPoint {
        x: start.x + t * dx,
        y: start.y + t * dy,
    };
    ((point.x - closest.x).hypot(point.y - closest.y), closest)
}
#[derive(Debug, Clone, Copy)]
struct HitRect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl HitRect {
    fn new(left: f64, top: f64, right: f64, bottom: f64) -> Option<Self> {
        if ![left, top, right, bottom]
            .iter()
            .all(|coordinate| coordinate.is_finite())
        {
            return None;
        }
        let (top, bottom) = (top.min(bottom), top.max(bottom));
        if right <= left || bottom <= top {
            return None;
        }
        Some(Self {
            left,
            top,
            right,
            bottom,
        })
    }

    fn intersection(self, clip: Rect) -> Option<Self> {
        let left = self.left.max(clip.left);
        let top = self.top.max(clip.top);
        let right = self.right.min(clip.right);
        let bottom = self.bottom.min(clip.bottom);
        if right <= left || bottom <= top {
            return None;
        }
        Self::new(left, top, right, bottom)
    }

    fn distance_to(self, x: f64, y: f64) -> (f64, ScreenPoint) {
        let closest_x = x.clamp(self.left, self.right);
        let closest_y = y.clamp(self.top, self.bottom);
        let dx = x - closest_x;
        let dy = y - closest_y;
        (
            dx.hypot(dy),
            ScreenPoint {
                x: closest_x,
                y: closest_y,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::horizontal_viewport::HorizontalViewport;
    use crate::layout::ChartLayout;
    use crate::scene::ChartViewportSnapshot;
    use crate::vertical_viewport::VerticalViewport;

    fn make_viewport() -> ChartViewportSnapshot {
        let horizontal = HorizontalViewport::new();
        let mut vertical = VerticalViewport::new();
        vertical.set_zoom_preserving_auto_scale(2.0);
        ChartViewportSnapshot::new(horizontal, vertical)
    }

    fn make_layout() -> ChartLayout {
        ChartLayout::compute(1920.0, 1080.0)
    }

    fn make_ctx<'a>(
        viewport: &'a ChartViewportSnapshot,
        layout: &'a ChartLayout,
        screen_x: f64,
        screen_y: f64,
    ) -> HitTestContext<'a> {
        HitTestContext::new(viewport, layout, screen_x, screen_y, 100)
    }

    #[test]
    fn hit_test_empty_objects_returns_none() {
        let viewport = make_viewport();
        let layout = make_layout();
        let ctx = make_ctx(&viewport, &layout, 100.0, 100.0);
        let objects: Vec<CandleHitTest> = Vec::new();
        assert!(hit_test_objects(&objects, &ctx).is_none());
    }

    #[test]
    fn hit_test_candle_inside_tolerance() {
        let viewport = make_viewport();
        let layout = make_layout();
        let ctx = make_ctx(&viewport, &layout, 500.0, 300.0);

        let candle = CandleHitTest {
            index: 3,
            center_x: 500.0,
            y_open: 290.0,
            y_close: 310.0,
            price: 50250.0,
            series_id: HitSeriesId(1),
            tolerance: 6.0,
        };
        let objects = vec![candle];

        let result = hit_test_objects(&objects, &ctx).expect("debe haber hit");
        assert_eq!(result.object_index, 0);
        match result.hit.kind {
            HitKind::Candle { index } => assert_eq!(index, 3),
            _ => panic!("esperaba HitKind::Candle"),
        }
        assert!(result.hit.distance <= 6.0);
    }

    #[test]
    fn hit_test_candle_outside_tolerance() {
        let viewport = make_viewport();
        let layout = make_layout();

        let ctx = make_ctx(&viewport, &layout, 600.0, 300.0);

        let candle = CandleHitTest {
            index: 3,
            center_x: 500.0,
            y_open: 290.0,
            y_close: 310.0,
            price: 50250.0,
            series_id: HitSeriesId(1),
            tolerance: 6.0,
        };
        let objects = vec![candle];

        assert!(hit_test_objects(&objects, &ctx).is_none());
    }

    #[test]
    fn hit_test_z_order_front_wins() {
        let viewport = make_viewport();
        let layout = make_layout();
        let ctx = make_ctx(&viewport, &layout, 500.0, 300.0);

        let back = CandleHitTest {
            index: 0,
            center_x: 500.0,
            y_open: 290.0,
            y_close: 310.0,
            price: 50200.0,
            series_id: HitSeriesId(1),
            tolerance: 10.0,
        };

        let front = CandleHitTest {
            index: 1,
            center_x: 500.0,
            y_open: 290.0,
            y_close: 310.0,
            price: 50300.0,
            series_id: HitSeriesId(2),
            tolerance: 10.0,
        };

        let objects = vec![back, front];
        let result = hit_test_objects(&objects, &ctx).expect("debe haber hit");

        assert_eq!(result.object_index, 1);
        match result.hit.kind {
            HitKind::Candle { index } => assert_eq!(index, 1),
            _ => panic!("esperaba vela del frente"),
        }
    }

    #[test]
    fn hit_test_outside_plot_returns_none() {
        let viewport = make_viewport();
        let layout = make_layout();

        let ctx = make_ctx(&viewport, &layout, -10.0, 300.0);

        let candle = CandleHitTest {
            index: 0,
            center_x: 500.0,
            y_open: 290.0,
            y_close: 310.0,
            price: 50250.0,
            series_id: HitSeriesId(1),
            tolerance: 10.0,
        };
        let objects = vec![candle];

        assert!(hit_test_objects(&objects, &ctx).is_none());
    }

    #[test]
    fn hit_test_all_returns_multiple() {
        let viewport = make_viewport();
        let layout = make_layout();
        let ctx = make_ctx(&viewport, &layout, 500.0, 300.0);

        let c1 = CandleHitTest {
            index: 1,
            center_x: 500.0,
            y_open: 290.0,
            y_close: 310.0,
            price: 50200.0,
            series_id: HitSeriesId(1),
            tolerance: 10.0,
        };
        let c2 = CandleHitTest {
            index: 2,
            center_x: 500.0,
            y_open: 290.0,
            y_close: 310.0,
            price: 50300.0,
            series_id: HitSeriesId(2),
            tolerance: 10.0,
        };

        let objects = vec![c1, c2];
        let hits = hit_test_all(&objects, &ctx);
        assert_eq!(hits.len(), 2);

        assert_eq!(hits[0].0, 1);
        assert_eq!(hits[1].0, 0);
    }
}

#[cfg(test)]
mod pane_tests {
    use super::*;
    use crate::horizontal_viewport::HorizontalViewport;
    use crate::layout::ChartLayout;
    use crate::pane::{PaneCollection, PaneId};
    use crate::scene::ChartViewportSnapshot;
    use crate::vertical_viewport::VerticalViewport;

    fn make_pane_layout() -> ChartLayout {
        let mut panes = PaneCollection::new();
        panes.add_pane(PaneId::new(7), 1.0).unwrap();
        ChartLayout::compute_with_panes(1_920.0, 1_080.0, panes.panes())
    }

    fn make_viewport() -> ChartViewportSnapshot {
        let horizontal = HorizontalViewport::new();
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(49_950.0, 50_050.0);
        ChartViewportSnapshot::new(horizontal, vertical)
    }

    fn candle(index: usize, center_x: f64, center_y: f64, tolerance: f64) -> CandleHitTest {
        CandleHitTest {
            index,
            center_x,
            y_open: center_y - 2.0,
            y_close: center_y + 2.0,
            price: 50_000.0 + index as f64,
            series_id: HitSeriesId(index as u64 + 1),
            tolerance,
        }
    }

    #[test]
    fn pane_hit_test_selects_only_objects_owned_by_the_active_pane() {
        let layout = make_pane_layout();
        let pane_id = PaneId::new(7);
        let pane = layout.pane_rect(pane_id).unwrap();
        let x = pane.left + pane.width() / 2.0;
        let y = pane.top + pane.height() / 2.0;
        let viewport = make_viewport();
        let context = HitTestContext::new_for_pane(&viewport, &layout, pane_id, x, y, 100).unwrap();
        let objects = vec![
            PaneHitTestObject::new(PaneId::PRIMARY, candle(1, x, y, 8.0)),
            PaneHitTestObject::new(pane_id, candle(2, x, y, 8.0)),
        ];

        let result = hit_test_objects_in_pane(&objects, &context).unwrap();
        assert_eq!(result.object_index, 1);
        assert!(matches!(result.hit.kind, HitKind::Candle { index: 2 }));
    }

    #[test]
    fn pane_hit_test_rejects_adjacent_pane_objects_even_when_tolerance_overlaps() {
        let layout = make_pane_layout();
        let primary = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let secondary_id = PaneId::new(7);
        let secondary = layout.pane_rect(secondary_id).unwrap();
        let x = primary.left + primary.width() / 2.0;
        let y = primary.bottom - 1.0;
        let viewport = make_viewport();
        let context =
            HitTestContext::new_for_pane(&viewport, &layout, PaneId::PRIMARY, x, y, 100).unwrap();
        let adjacent_object =
            PaneHitTestObject::new(secondary_id, candle(3, x, secondary.top + 1.0, 12.0));

        assert!(context.is_inside_plot());
        assert!(hit_test_objects_in_pane(&[adjacent_object], &context).is_none());
    }

    #[test]
    fn pane_hit_test_all_preserves_front_to_back_order_and_original_indices() {
        let layout = make_pane_layout();
        let pane_id = PaneId::new(7);
        let pane = layout.pane_rect(pane_id).unwrap();
        let x = pane.left + pane.width() / 2.0;
        let y = pane.top + pane.height() / 2.0;
        let viewport = make_viewport();
        let context = HitTestContext::new_for_pane(&viewport, &layout, pane_id, x, y, 100).unwrap();
        let objects = vec![
            PaneHitTestObject::new(PaneId::PRIMARY, candle(0, x, y, 8.0)),
            PaneHitTestObject::new(pane_id, candle(1, x, y, 8.0)),
            PaneHitTestObject::new(pane_id, candle(2, x, y, 8.0)),
            PaneHitTestObject::new(PaneId::PRIMARY, candle(3, x, y, 8.0)),
        ];

        let hits = hit_test_all_in_pane(&objects, &context);
        assert_eq!(
            hits.iter().map(|(index, _)| *index).collect::<Vec<_>>(),
            vec![2, 1]
        );
    }

    struct PaneCoordinateHit;

    impl HitTestable for PaneCoordinateHit {
        fn hit_test(&self, _ctx: &HitTestContext) -> Option<HitResult> {
            None
        }

        fn hit_test_in_pane(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
            let data_point = ctx.cursor_to_data()?;
            let legacy = ctx.hit_test_context();
            Some(HitResult {
                kind: HitKind::Series {
                    series_id: HitSeriesId(99),
                },
                screen_point: ScreenPoint {
                    x: legacy.screen_x,
                    y: legacy.screen_y,
                },
                data_point,
                distance: 0.0,
            })
        }
    }

    #[test]
    fn pane_hit_test_allows_custom_objects_to_use_pane_local_coordinates() {
        let layout = make_pane_layout();
        let pane_id = PaneId::new(7);
        let pane = layout.pane_rect(pane_id).unwrap();
        let viewport = make_viewport();
        let context = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            pane_id,
            pane.left + pane.width() / 2.0,
            pane.top + pane.height() / 2.0,
            100,
        )
        .unwrap();
        let objects = [PaneHitTestObject::new(pane_id, PaneCoordinateHit)];

        let hit = hit_test_objects_in_pane(&objects, &context).unwrap();
        assert!((hit.hit.data_point.price - 50_000.0).abs() < 1.0);
        assert!(hit.hit.data_point.index.is_finite());
    }

    #[test]
    fn pane_hit_test_empty_candidates_return_no_hits() {
        let layout = make_pane_layout();
        let pane_id = PaneId::new(7);
        let pane = layout.pane_rect(pane_id).unwrap();
        let viewport = make_viewport();
        let context = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            pane_id,
            pane.left + pane.width() / 2.0,
            pane.top + pane.height() / 2.0,
            100,
        )
        .unwrap();

        assert!(hit_test_objects_in_pane::<CandleHitTest>(&[], &context).is_none());
        assert!(hit_test_all_in_pane::<CandleHitTest>(&[], &context).is_empty());
    }
}

#[cfg(test)]
mod rendered_candle_tests {
    use super::*;
    use crate::horizontal_viewport::HorizontalViewport;
    use crate::layout::ChartLayout;
    use crate::pane::{PaneCollection, PaneId};
    use crate::scene::ChartViewportSnapshot;
    use crate::vertical_viewport::VerticalViewport;

    fn render() -> CandleRender {
        CandleRender {
            index: 7,
            open_y: 290.0,
            high_y: 270.0,
            low_y: 330.0,
            close_y: 310.0,
            center_x: 500.0,
            body_width: 8.0,
            wick_width: 1.0,
            color: crate::rendering::RenderColor::GREEN,
            volume: 500.0,
        }
    }

    fn viewport() -> ChartViewportSnapshot {
        let horizontal = HorizontalViewport::new();
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(100.0, 200.0);
        ChartViewportSnapshot::new(horizontal, vertical)
    }

    fn layout() -> ChartLayout {
        ChartLayout::compute(1_920.0, 1_080.0)
    }

    fn hit_at(render: CandleRender, x: f64, y: f64, tolerance: f64) -> Option<HitResult> {
        let viewport = viewport();
        let layout = layout();
        let context = HitTestContext::new(&viewport, &layout, x, y, 100);
        CandleRenderHitTest::new(render, tolerance)?.hit_test(&context)
    }

    #[test]
    fn rendered_candle_hit_uses_the_visible_body_width() {
        let candle = render();
        let hit = hit_at(candle, 504.75, 300.0, 1.0).unwrap();
        assert_eq!(hit.kind, HitKind::Candle { index: 7 });
        assert!((hit.distance - 0.75).abs() < f64::EPSILON);
        assert_eq!(hit.screen_point, ScreenPoint { x: 504.0, y: 300.0 });
        assert!(hit_at(candle, 505.1, 300.0, 1.0).is_none());
    }

    #[test]
    fn rendered_candle_hit_includes_wick_only_regions_and_width() {
        let candle = render();
        let hit = hit_at(candle, 500.4, 275.0, 0.0).unwrap();
        assert_eq!(hit.distance, 0.0);
        assert_eq!(hit.screen_point, ScreenPoint { x: 500.4, y: 275.0 });

        let narrow_wick = CandleRender {
            wick_width: 0.1,
            ..candle
        };
        assert!(hit_at(narrow_wick, 500.4, 275.0, 0.1).is_none());
    }

    #[test]
    fn rendered_candle_hit_matches_the_minimum_visible_body_height() {
        let candle = CandleRender {
            open_y: 300.0,
            close_y: 300.0,
            ..render()
        };
        let hit = hit_at(candle, 503.5, 300.0, 0.0).unwrap();
        assert_eq!(hit.distance, 0.0);
    }

    #[test]
    fn rendered_candle_hit_skips_invalid_or_degenerate_primitives() {
        assert!(CandleRenderHitTest::new(render(), f64::NAN).is_none());
        assert!(CandleRenderHitTest::new(render(), -0.1).is_none());

        let no_geometry = CandleRender {
            body_width: 0.0,
            high_y: 300.0,
            low_y: 300.0,
            ..render()
        };
        assert!(hit_at(no_geometry, 500.0, 300.0, 10.0).is_none());

        let wick_only = CandleRender {
            open_y: f32::NAN,
            close_y: f32::INFINITY,
            ..render()
        };
        assert!(hit_at(wick_only, 500.0, 275.0, 0.0).is_some());

        let overflowing_body = CandleRender {
            open_y: f32::MAX,
            close_y: f32::MAX,
            high_y: 300.0,
            low_y: 300.0,
            ..render()
        };
        let adapter = CandleRenderHitTest::new(overflowing_body, 1.0).unwrap();
        assert!(adapter.body_rect().is_none());
    }

    #[test]
    fn rendered_candle_hit_ignores_primitives_clipped_outside_the_chart_plot() {
        let viewport = viewport();
        let layout = layout();
        let x = layout.plot.left + 0.2;
        let y = layout.plot.top + layout.plot.height() / 2.0;
        let context = HitTestContext::new(&viewport, &layout, x, y, 100);
        let clipped = CandleRender {
            center_x: (layout.plot.left - 5.0) as f32,
            open_y: y as f32 - 4.0,
            high_y: y as f32 - 10.0,
            low_y: y as f32 + 10.0,
            close_y: y as f32 + 4.0,
            ..render()
        };

        assert!(
            CandleRenderHitTest::new(clipped, 1.5)
                .unwrap()
                .hit_test(&context)
                .is_none()
        );
    }

    #[test]
    fn rendered_candle_pane_hit_clips_geometry_to_the_selected_pane() {
        let pane_id = PaneId::new(72);
        let mut panes = PaneCollection::new();
        panes.add_pane(pane_id, 1.0).unwrap();
        let layout = ChartLayout::compute_with_panes(1_920.0, 1_080.0, panes.panes());
        let pane = layout.pane_rect(pane_id).unwrap();
        let x = pane.left + pane.width() / 2.0;
        let y = pane.top + 0.2;
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(100.0, 200.0);
        let viewport = ChartViewportSnapshot::new(HorizontalViewport::new(), vertical);
        let context = HitTestContext::new_for_pane(&viewport, &layout, pane_id, x, y, 100).unwrap();
        let clipped = CandleRender {
            center_x: x as f32,
            open_y: pane.top as f32 - 3.0,
            high_y: pane.top as f32 - 4.0,
            low_y: pane.top as f32 - 1.0,
            close_y: pane.top as f32 - 1.0,
            ..render()
        };

        assert!(
            CandleRenderHitTest::new(clipped, 1.5)
                .unwrap()
                .hit_test_in_pane(&context)
                .is_none()
        );
    }

    #[test]
    fn rendered_candle_pane_hit_uses_pane_local_price_coordinates() {
        let pane_id = PaneId::new(71);
        let mut panes = PaneCollection::new();
        panes.add_pane(pane_id, 1.0).unwrap();
        let layout = ChartLayout::compute_with_panes(1_920.0, 1_080.0, panes.panes());
        let pane = layout.pane_rect(pane_id).unwrap();
        let x = pane.left + pane.width() / 2.0;
        let y = pane.top + pane.height() / 2.0;
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(100.0, 200.0);
        let viewport = ChartViewportSnapshot::new(HorizontalViewport::new(), vertical);
        let context = HitTestContext::new_for_pane(&viewport, &layout, pane_id, x, y, 100).unwrap();
        let candle = CandleRender {
            center_x: x as f32,
            open_y: y as f32 - 4.0,
            high_y: y as f32 - 10.0,
            low_y: y as f32 + 10.0,
            close_y: y as f32 + 4.0,
            ..render()
        };
        let hit = CandleRenderHitTest::new(candle, 1.0)
            .unwrap()
            .hit_test_in_pane(&context)
            .unwrap();

        assert!((hit.data_point.price - 150.0).abs() < 1.0);
        assert_eq!(hit.data_point.index, 7.0);
    }
}

#[cfg(test)]
mod scene_price_line_tests {
    use super::*;
    use crate::horizontal_viewport::HorizontalViewport;
    use crate::layout::ChartLayout;
    use crate::pane::{PaneCollection, PaneId};
    use crate::price_scale::PriceScaleSide;
    use crate::scene::{ChartViewportSnapshot, PriceAxisRender};
    use crate::vertical_viewport::VerticalViewport;

    fn marker(price: f64, y: f32, left: f32, right: f32) -> CurrentPriceMarker {
        CurrentPriceMarker {
            price,
            y,
            line_start_x: left,
            line_end_x: right,
            axis_marker_left: 1_800.0,
            axis_marker_right: 1_900.0,
            axis_marker_top: y - 9.0,
            axis_marker_bottom: y + 9.0,
            axis_on_left: false,
            label: format!("{price}"),
            color: crate::rendering::RenderColor::GREEN,
            line_color: crate::rendering::RenderColor::GREEN,
            line_width: 2.0,
            marker_corner_radius: 2,
            label_font_size: 12.0,
            label_color: crate::rendering::RenderColor::rgba(255, 255, 255, 255),
        }
    }

    fn setup() -> (ChartLayout, ChartViewportSnapshot, PaneId) {
        let secondary_id = PaneId::new(83);
        let mut panes = PaneCollection::new();
        panes.add_pane(secondary_id, 1.0).unwrap();
        let layout = ChartLayout::compute_with_panes_and_price_axis_counts(
            1_920.0,
            1_080.0,
            1,
            1,
            panes.panes(),
        );
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(100.0, 200.0);
        let viewport = ChartViewportSnapshot::new(HorizontalViewport::new(), vertical);
        (layout, viewport, secondary_id)
    }

    fn axis(pane_id: PaneId, marker: CurrentPriceMarker) -> PriceAxisRender {
        PriceAxisRender {
            series_id: crate::series::SeriesId::new(11),
            pane_id,
            scale_id: None,
            side: PriceScaleSide::Right,
            labels: Vec::new(),
            tick_values: Vec::new(),
            tick_marks: Vec::new(),
            current_price_marker: Some(marker),
        }
    }

    #[test]
    fn price_line_hit_matches_rendered_stroke_and_returns_marker_price_and_logical_index() {
        let (layout, viewport, pane_id) = setup();
        let pane = layout.pane_rect(pane_id).unwrap();
        let x = pane.left + pane.width() * 0.6;
        let y = pane.top + pane.height() / 2.0;
        let marker = marker(123.45, y as f32, pane.left as f32, pane.right as f32);
        let ctx =
            HitTestContext::new_for_pane(&viewport, &layout, pane_id, x, y + 2.0, 100).unwrap();
        let adapter = PriceLineRenderHitTest::new(marker, 1.0).unwrap();
        let hit = adapter.hit_test_in_pane(&ctx).unwrap();
        assert_eq!(hit.kind, HitKind::PriceLine { price: 123.45 });
        assert_eq!(hit.data_point.price, 123.45);
        assert!(hit.data_point.index > 0.0 && hit.data_point.index < 99.0);
        assert_eq!(hit.distance, 1.0);
        assert!(
            adapter
                .hit_test_in_pane(
                    &HitTestContext::new_for_pane(&viewport, &layout, pane_id, x, y + 3.1, 100)
                        .unwrap()
                )
                .is_none()
        );
    }

    #[test]
    fn scene_price_lines_are_composed_per_axis_and_clipped_to_their_pane() {
        let (layout, viewport, pane_id) = setup();
        let primary = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let secondary = layout.pane_rect(pane_id).unwrap();
        let primary_y = primary.top + primary.height() / 2.0;
        let secondary_y = secondary.top + secondary.height() / 2.0;
        let layer = RenderLayer {
            price_axes: vec![
                axis(
                    PaneId::PRIMARY,
                    marker(
                        101.0,
                        primary_y as f32,
                        primary.left as f32,
                        primary.right as f32,
                    ),
                ),
                axis(
                    pane_id,
                    marker(
                        202.0,
                        secondary_y as f32,
                        secondary.left as f32,
                        secondary.right as f32,
                    ),
                ),
            ],
            current_price_marker: Some(marker(
                999.0,
                secondary_y as f32,
                secondary.left as f32,
                secondary.right as f32,
            )),
            ..RenderLayer::default()
        };
        let candidates = ScenePriceLineHitTestCandidates::new(&layer, 1.0).unwrap();
        assert_eq!(candidates.len(), 2);
        let x = secondary.left + secondary.width() / 2.0;
        let ctx =
            HitTestContext::new_for_pane(&viewport, &layout, pane_id, x, secondary_y, 100).unwrap();
        assert_eq!(
            candidates.hit_test(&ctx).unwrap().kind,
            HitKind::PriceLine { price: 202.0 }
        );
        assert_eq!(candidates.hit_test_all(&ctx).len(), 1);
    }

    #[test]
    fn scene_price_line_candidates_use_legacy_primary_marker_only_without_axis_layers() {
        let (layout, viewport, _) = setup();
        let primary = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let y = primary.top + primary.height() / 2.0;
        let layer = RenderLayer {
            current_price_marker: Some(marker(
                88.0,
                y as f32,
                primary.left as f32,
                primary.right as f32,
            )),
            ..RenderLayer::default()
        };
        let candidates = ScenePriceLineHitTestCandidates::new(&layer, 1.0).unwrap();
        assert_eq!(candidates.len(), 1);
        let ctx = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            PaneId::PRIMARY,
            primary.left + primary.width() / 2.0,
            y,
            100,
        )
        .unwrap();
        assert_eq!(
            candidates.hit_test(&ctx).unwrap().kind,
            HitKind::PriceLine { price: 88.0 }
        );
    }

    #[test]
    fn price_line_builder_rejects_invalid_tolerance_and_skips_invalid_marker_geometry() {
        let layer = RenderLayer::default();
        assert!(ScenePriceLineHitTestCandidates::new(&layer, f64::NAN).is_none());
        assert!(ScenePriceLineHitTestCandidates::new(&layer, -1.0).is_none());
        let invalid = RenderLayer {
            current_price_marker: Some(marker(f64::NAN, 100.0, 200.0, 100.0)),
            ..RenderLayer::default()
        };
        assert!(
            ScenePriceLineHitTestCandidates::new(&invalid, 1.0)
                .unwrap()
                .is_empty()
        );
    }
}

#[cfg(test)]
mod scene_volume_candidate_tests {
    use super::*;
    use crate::horizontal_viewport::HorizontalViewport;
    use crate::layout::ChartLayout;
    use crate::scene::ChartViewportSnapshot;
    use crate::vertical_viewport::VerticalViewport;

    fn candle(index: usize, center_x: f32, body_width: f32) -> CandleRender {
        CandleRender {
            index,
            center_x,
            body_width,
            open_y: 100.0,
            high_y: 90.0,
            low_y: 110.0,
            close_y: 105.0,
            wick_width: 1.0,
            color: crate::rendering::RenderColor::GREEN,
            volume: 100.0,
        }
    }

    fn volume(index: usize, center_x: f32, base_y: f32, height: f32) -> VolumeBarRender {
        VolumeBarRender {
            index,
            center_x,
            height,
            base_y,
            color: crate::rendering::RenderColor::GREEN,
        }
    }

    fn setup() -> (ChartLayout, ChartViewportSnapshot) {
        let layout = ChartLayout::compute(1_920.0, 1_080.0);
        let viewport =
            ChartViewportSnapshot::new(HorizontalViewport::new(), VerticalViewport::new());
        (layout, viewport)
    }

    #[test]
    fn scene_volume_candidates_use_positional_matching_and_renderer_fallback_width() {
        let (layout, viewport) = setup();
        let panel = layout.volume_panel;
        let y = panel.top + panel.height() / 2.0;
        let layer = RenderLayer {
            candles: vec![candle(7, 500.0, 8.0), candle(8, 520.0, 12.0)],
            volume_bars: vec![
                volume(7, 500.0, panel.bottom as f32, (panel.height() / 2.0) as f32),
                volume(9, 520.0, panel.bottom as f32, (panel.height() / 2.0) as f32),
            ],
            ..RenderLayer::default()
        };
        let candidates = SceneVolumeHitTestCandidates::new(
            &layer,
            crate::series::SeriesId::new(77),
            200.0,
            0.25,
        )
        .unwrap();
        assert_eq!(candidates.len(), 2);

        let matched = HitTestContext::new(&viewport, &layout, 503.5, y, 100);
        assert_eq!(
            candidates.hit_test(&matched).unwrap().kind,
            HitKind::Series {
                series_id: HitSeriesId(77)
            }
        );

        // The second bar's position contains a candle, but its logical index differs, so the
        // adapter must use the renderer's 1-pixel fallback rather than that candle's 12px width.
        let outside_fallback = HitTestContext::new(&viewport, &layout, 524.0, y, 100);
        assert!(candidates.hit_test(&outside_fallback).is_none());
        let inside_fallback = HitTestContext::new(&viewport, &layout, 520.4, y, 100);
        assert!(candidates.hit_test(&inside_fallback).is_some());
    }

    #[test]
    fn scene_volume_candidates_map_values_clip_to_panel_and_return_front_to_back() {
        let (layout, viewport) = setup();
        let panel = layout.volume_panel;
        let x = 500.0;
        let y = panel.top + panel.height() / 2.0;
        let bar = volume(
            12,
            x as f32,
            panel.bottom as f32,
            (panel.height() / 2.0) as f32,
        );
        let layer = RenderLayer {
            volume_bars: vec![bar, bar],
            ..RenderLayer::default()
        };
        let candidates =
            SceneVolumeHitTestCandidates::new(&layer, crate::series::SeriesId::new(77), 200.0, 1.0)
                .unwrap();
        let ctx = HitTestContext::new(&viewport, &layout, x, y, 100);
        let hit = candidates.hit_test(&ctx).unwrap();
        assert_eq!(hit.data_point.index, 12.0);
        assert!((hit.data_point.price - 100.0).abs() < 0.001);
        assert_eq!(
            hit.kind,
            HitKind::Series {
                series_id: HitSeriesId(77)
            }
        );
        assert_eq!(candidates.hit_test_all(&ctx).len(), 2);

        let outside = HitTestContext::new(&viewport, &layout, x, panel.top - 0.5, 100);
        assert!(candidates.hit_test(&outside).is_none());
    }

    #[test]
    fn scene_volume_candidate_builder_rejects_invalid_inputs_and_skips_bad_bars() {
        let (layout, _) = setup();
        let layer = RenderLayer::default();
        let id = crate::series::SeriesId::new(77);
        assert!(SceneVolumeHitTestCandidates::new(&layer, id, 0.0, 1.0).is_none());
        assert!(SceneVolumeHitTestCandidates::new(&layer, id, 100.0, f64::NAN).is_none());
        assert!(SceneVolumeHitTestCandidates::new(&layer, id, 100.0, -1.0).is_none());
        let bad = RenderLayer {
            volume_bars: vec![
                volume(1, 500.0, layout.volume_panel.bottom as f32, 0.0),
                volume(2, f32::NAN, layout.volume_panel.bottom as f32, 10.0),
                volume(3, 500.0, f32::INFINITY, 10.0),
            ],
            ..RenderLayer::default()
        };
        let candidates = SceneVolumeHitTestCandidates::new(&bad, id, 100.0, 1.0).unwrap();
        assert!(candidates.is_empty());
        assert!(
            SceneVolumeHitTestCandidates::new(&layer, id, 100.0, 1.0)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn scene_volume_candidate_geometry_matches_build_geometry_for_pair_and_fallback() {
        use crate::rendering::build_geometry;

        let (layout, _) = setup();
        let bar = volume(7, 500.0, layout.volume_panel.bottom as f32, 20.0);
        let candle = candle(7, 500.0, 8.0);
        let layer = RenderLayer {
            candles: vec![candle],
            volume_bars: vec![bar],
            ..RenderLayer::default()
        };
        let candidates =
            SceneVolumeHitTestCandidates::new(&layer, crate::series::SeriesId::new(77), 100.0, 1.0)
                .unwrap();
        let geometry = build_geometry(&layer.candles, &layer.volume_bars);
        let adapter = &candidates.objects[0];
        let rect = adapter.bar_rect().unwrap();
        assert_eq!(rect.left, f64::from(geometry.vertices[12].position[0]));
        assert_eq!(rect.top, f64::from(geometry.vertices[12].position[1]));
        assert_eq!(rect.right, f64::from(geometry.vertices[14].position[0]));
        assert_eq!(rect.bottom, f64::from(geometry.vertices[14].position[1]));
    }
}

#[cfg(test)]
mod scene_candidate_tests {
    use super::*;
    use crate::horizontal_viewport::HorizontalViewport;
    use crate::layout::ChartLayout;
    use crate::pane::{PaneCollection, PaneId};
    use crate::scene::ChartViewportSnapshot;
    use crate::vertical_viewport::VerticalViewport;

    fn candle(index: usize, x: f32, y: f32) -> CandleRender {
        CandleRender {
            index,
            open_y: y - 3.0,
            high_y: y - 10.0,
            low_y: y + 10.0,
            close_y: y + 3.0,
            center_x: x,
            body_width: 8.0,
            wick_width: 2.0,
            color: crate::rendering::RenderColor::GREEN,
            volume: 100.0,
        }
    }

    fn histogram(index: usize, x: f32, y: f32) -> HistogramBarRender {
        HistogramBarRender {
            index,
            center_x: x,
            top_y: y - 5.0,
            bottom_y: y + 5.0,
            width: 8.0,
            color: crate::rendering::RenderColor::RED,
        }
    }

    fn setup() -> (ChartLayout, ChartViewportSnapshot, PaneId) {
        let secondary_id = PaneId::new(72);
        let mut panes = PaneCollection::new();
        panes.add_pane(secondary_id, 1.0).unwrap();
        let layout = ChartLayout::compute_with_panes(1_920.0, 1_080.0, panes.panes());
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(100.0, 200.0);
        let viewport = ChartViewportSnapshot::new(HorizontalViewport::new(), vertical);
        (layout, viewport, secondary_id)
    }

    #[test]
    fn scene_candidates_merge_candles_and_histograms_by_shared_z_order() {
        let (layout, viewport, pane_id) = setup();
        let pane = layout.pane_rect(pane_id).unwrap();
        let x = pane.left + pane.width() / 2.0;
        let y = pane.top + pane.height() / 2.0;
        let ctx = HitTestContext::new_for_pane(&viewport, &layout, pane_id, x, y, 100).unwrap();
        let layer = RenderLayer {
            series: vec![SeriesRenderLayer {
                series_id: crate::series::SeriesId::new(10),
                pane_id,
                price_scale_id: None,
                z_order: 0,
                candles: vec![candle(12, x as f32, y as f32)],
            }],
            histogram_series: vec![HistogramRenderLayer {
                series_id: crate::series::SeriesId::new(20),
                pane_id,
                price_scale_id: None,
                z_order: 1,
                bars: vec![histogram(12, x as f32, y as f32)],
            }],
            ..RenderLayer::default()
        };
        let candidates = SceneHitTestCandidates::new(&layer, 1.0).unwrap();
        assert_eq!(candidates.len(), 2);
        let hit = candidates.hit_test(&ctx).unwrap();
        assert_eq!(
            hit.kind,
            HitKind::Series {
                series_id: HitSeriesId(20)
            }
        );
        let all = candidates.hit_test_all(&ctx);
        assert_eq!(all.len(), 2);
        assert_eq!(
            all[0].kind,
            HitKind::Series {
                series_id: HitSeriesId(20)
            }
        );
        assert_eq!(
            all[1].kind,
            HitKind::Series {
                series_id: HitSeriesId(10)
            }
        );

        let mut reordered = layer.clone();
        reordered.histogram_series[0].z_order = 0;
        reordered.series[0].z_order = 1;
        let candidates = SceneHitTestCandidates::new(&reordered, 1.0).unwrap();
        assert_eq!(
            candidates.hit_test(&ctx).unwrap().kind,
            HitKind::Series {
                series_id: HitSeriesId(10)
            }
        );
    }

    #[test]
    fn scene_candidates_restrict_hits_to_their_owning_pane() {
        let (layout, viewport, pane_id) = setup();
        let primary = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let secondary = layout.pane_rect(pane_id).unwrap();
        let x = secondary.left + secondary.width() / 2.0;
        let y = secondary.top + secondary.height() / 2.0;
        let ctx = HitTestContext::new_for_pane(&viewport, &layout, pane_id, x, y, 100).unwrap();
        let layer = RenderLayer {
            series: vec![SeriesRenderLayer {
                series_id: crate::series::SeriesId::new(10),
                pane_id: PaneId::PRIMARY,
                price_scale_id: None,
                z_order: 0,
                candles: vec![candle(
                    12,
                    x as f32,
                    (primary.top + primary.height() / 2.0) as f32,
                )],
            }],
            ..RenderLayer::default()
        };
        let candidates = SceneHitTestCandidates::new(&layer, 20.0).unwrap();
        assert!(candidates.hit_test(&ctx).is_none());
        assert!(candidates.hit_test_all(&ctx).is_empty());
    }

    #[test]
    fn scene_candidate_builder_rejects_invalid_tolerance_and_skips_invalid_primitives() {
        let empty = RenderLayer::default();
        assert!(SceneHitTestCandidates::new(&empty, f64::NAN).is_none());
        assert!(SceneHitTestCandidates::new(&empty, -1.0).is_none());
        let (layout, _, pane_id) = setup();
        let y = layout.pane_rect(pane_id).unwrap().top as f32;
        let layer = RenderLayer {
            series: vec![SeriesRenderLayer {
                series_id: crate::series::SeriesId::new(10),
                pane_id,
                price_scale_id: None,
                z_order: 0,
                candles: vec![candle(12, f32::NAN, y)],
            }],
            histogram_series: vec![HistogramRenderLayer {
                series_id: crate::series::SeriesId::new(20),
                pane_id,
                price_scale_id: None,
                z_order: 1,
                bars: vec![HistogramBarRender {
                    width: 0.0,
                    ..histogram(12, 500.0, y)
                }],
            }],
            ..RenderLayer::default()
        };
        let candidates = SceneHitTestCandidates::new(&layer, 1.0).unwrap();
        assert!(candidates.is_empty());
    }
}

#[cfg(test)]
mod rendered_volume_tests {
    use super::*;
    use crate::horizontal_viewport::HorizontalViewport;
    use crate::layout::ChartLayout;
    use crate::scene::ChartViewportSnapshot;
    use crate::vertical_viewport::VerticalViewport;

    fn volume() -> VolumeBarRender {
        VolumeBarRender {
            index: 12,
            center_x: 500.0,
            height: 20.0,
            base_y: 1000.0,
            color: crate::rendering::RenderColor::GREEN,
        }
    }

    fn candle(index: usize, body_width: f32) -> CandleRender {
        CandleRender {
            index,
            body_width,
            center_x: 500.0,
            open_y: 100.0,
            high_y: 90.0,
            low_y: 110.0,
            close_y: 105.0,
            wick_width: 1.0,
            color: crate::rendering::RenderColor::GREEN,
            volume: 100.0,
        }
    }

    #[test]
    fn volume_adapter_uses_matching_candle_width_and_preserves_series_and_index() {
        let layout = ChartLayout::compute(1_920.0, 1_080.0);
        let viewport =
            ChartViewportSnapshot::new(HorizontalViewport::new(), VerticalViewport::new());
        let x = 500.0;
        let y = layout.volume_panel.top + layout.volume_panel.height() / 2.0;
        let ctx = HitTestContext::new(&viewport, &layout, x, y, 100);
        let bar = VolumeBarRender {
            base_y: layout.volume_panel.bottom as f32,
            height: (layout.volume_panel.height() / 2.0) as f32,
            ..volume()
        };
        let adapter =
            VolumeRenderHitTest::new(bar, HitSeriesId(41), Some(candle(12, 8.0)), 100.0, 1.0)
                .unwrap();
        assert_eq!(adapter.width(), 8.0);
        let hit = adapter.hit_test(&ctx).unwrap();
        assert_eq!(
            hit.kind,
            HitKind::Series {
                series_id: HitSeriesId(41)
            }
        );
        assert_eq!(hit.data_point.index, 12.0);
        assert!((hit.data_point.price - 50.0).abs() < 0.001);
        assert_eq!(hit.screen_point, ScreenPoint { x: 500.0, y });
    }

    #[test]
    fn volume_hit_rectangle_matches_renderer_vertices_for_matched_and_fallback_widths() {
        use crate::rendering::build_geometry;

        let bar = volume();
        let matching_candle = candle(bar.index, 7.5);
        let matching =
            VolumeRenderHitTest::new(bar, HitSeriesId(41), Some(matching_candle), 100.0, 1.0)
                .unwrap();
        let rendered = build_geometry(&[matching_candle], &[bar]);
        let rect = matching.bar_rect().unwrap();
        assert_eq!(rendered.vertices.len(), 18);
        assert_eq!(rect.left, f64::from(rendered.vertices[12].position[0]));
        assert_eq!(rect.top, f64::from(rendered.vertices[12].position[1]));
        assert_eq!(rect.right, f64::from(rendered.vertices[14].position[0]));
        assert_eq!(rect.bottom, f64::from(rendered.vertices[14].position[1]));

        let fallback = VolumeRenderHitTest::new(bar, HitSeriesId(41), None, 100.0, 1.0).unwrap();
        let rendered = build_geometry(&[], &[bar]);
        let rect = fallback.bar_rect().unwrap();
        assert_eq!(rendered.vertices.len(), 6);
        assert_eq!(rect.left, f64::from(rendered.vertices[0].position[0]));
        assert_eq!(rect.right, f64::from(rendered.vertices[2].position[0]));
    }

    #[test]
    fn volume_adapter_uses_renderer_fallback_for_missing_or_mismatched_candles() {
        let missing =
            VolumeRenderHitTest::new(volume(), HitSeriesId(41), None, 100.0, 0.0).unwrap();
        let mismatched = VolumeRenderHitTest::new(
            volume(),
            HitSeriesId(41),
            Some(candle(11, 12.0)),
            100.0,
            0.0,
        )
        .unwrap();
        assert_eq!(missing.width(), 1.0);
        assert_eq!(mismatched.width(), 1.0);
    }

    #[test]
    fn volume_adapter_rejects_invalid_scales_tolerances_and_render_geometry() {
        assert!(VolumeRenderHitTest::new(volume(), HitSeriesId(41), None, 0.0, 1.0).is_none());
        assert!(
            VolumeRenderHitTest::new(volume(), HitSeriesId(41), None, f64::INFINITY, 1.0).is_none()
        );
        assert!(
            VolumeRenderHitTest::new(volume(), HitSeriesId(41), None, 100.0, f64::NAN).is_none()
        );
        assert!(VolumeRenderHitTest::new(volume(), HitSeriesId(41), None, 100.0, -1.0).is_none());
        let layout = ChartLayout::compute(1_920.0, 1_080.0);
        let viewport =
            ChartViewportSnapshot::new(HorizontalViewport::new(), VerticalViewport::new());
        let y = layout.volume_panel.top + layout.volume_panel.height() / 2.0;
        let ctx = HitTestContext::new(&viewport, &layout, 500.0, y, 100);
        for invalid in [
            VolumeBarRender {
                height: 0.0,
                ..volume()
            },
            VolumeBarRender {
                height: f32::NAN,
                ..volume()
            },
            VolumeBarRender {
                base_y: f32::INFINITY,
                ..volume()
            },
            VolumeBarRender {
                center_x: f32::NAN,
                ..volume()
            },
        ] {
            assert!(
                VolumeRenderHitTest::new(invalid, HitSeriesId(41), None, 100.0, 2.0)
                    .unwrap()
                    .hit_test(&ctx)
                    .is_none()
            );
        }
        assert!(
            VolumeRenderHitTest::new(
                volume(),
                HitSeriesId(41),
                Some(candle(12, f32::NAN)),
                100.0,
                2.0
            )
            .unwrap()
            .hit_test(&ctx)
            .is_none()
        );
    }

    #[test]
    fn volume_hits_are_clipped_to_the_volume_panel_and_tolerance() {
        let layout = ChartLayout::compute(1_920.0, 1_080.0);
        let viewport =
            ChartViewportSnapshot::new(HorizontalViewport::new(), VerticalViewport::new());
        let x = layout.plot.left + 0.2;
        let y = layout.volume_panel.top + 0.2;
        let ctx = HitTestContext::new(&viewport, &layout, x, y, 100);
        let outside = VolumeBarRender {
            center_x: (layout.volume_panel.left - 5.0) as f32,
            base_y: y as f32 + 5.0,
            height: 10.0,
            ..volume()
        };
        assert!(
            VolumeRenderHitTest::new(outside, HitSeriesId(41), None, 100.0, 1.0)
                .unwrap()
                .hit_test(&ctx)
                .is_none()
        );
        let far = HitTestContext::new(&viewport, &layout, layout.volume_panel.right - 20.0, y, 100);
        assert!(
            VolumeRenderHitTest::new(volume(), HitSeriesId(41), None, 100.0, 1.0)
                .unwrap()
                .hit_test(&far)
                .is_none()
        );
        let plot = HitTestContext::new(&viewport, &layout, 500.0, layout.plot.bottom - 1.0, 100);
        assert!(
            VolumeRenderHitTest::new(volume(), HitSeriesId(41), None, 100.0, 1.0)
                .unwrap()
                .hit_test(&plot)
                .is_none()
        );
    }

    #[test]
    fn volume_object_selection_uses_volume_panel_bounds() {
        let layout = ChartLayout::compute(1_920.0, 1_080.0);
        let viewport =
            ChartViewportSnapshot::new(HorizontalViewport::new(), VerticalViewport::new());
        let y = layout.volume_panel.top + layout.volume_panel.height() / 2.0;
        let ctx = HitTestContext::new(&viewport, &layout, 500.0, y, 100);
        let bar = VolumeBarRender {
            base_y: layout.volume_panel.bottom as f32,
            height: (layout.volume_panel.height() / 2.0) as f32,
            ..volume()
        };
        let objects = [VolumeRenderHitTest::new(bar, HitSeriesId(41), None, 100.0, 1.0).unwrap()];
        let hit = hit_test_volume_objects(&objects, &ctx).unwrap();
        assert_eq!(hit.object_index, 0);
        assert!(hit_test_objects(&objects, &ctx).is_none());
    }
}

#[cfg(test)]
mod rendered_histogram_tests {
    use super::*;
    use crate::horizontal_viewport::HorizontalViewport;
    use crate::layout::ChartLayout;
    use crate::pane::{PaneCollection, PaneId};
    use crate::scene::ChartViewportSnapshot;
    use crate::vertical_viewport::VerticalViewport;

    fn render() -> HistogramBarRender {
        HistogramBarRender {
            index: 12,
            center_x: 500.0,
            top_y: 290.0,
            bottom_y: 310.0,
            width: 8.0,
            color: crate::rendering::RenderColor::GREEN,
        }
    }

    fn viewport() -> ChartViewportSnapshot {
        let horizontal = HorizontalViewport::new();
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(100.0, 200.0);
        ChartViewportSnapshot::new(horizontal, vertical)
    }

    fn layout() -> ChartLayout {
        ChartLayout::compute(1_920.0, 1_080.0)
    }

    fn hit_at(render: HistogramBarRender, x: f64, y: f64, tolerance: f64) -> Option<HitResult> {
        let viewport = viewport();
        let layout = layout();
        let context = HitTestContext::new(&viewport, &layout, x, y, 100);
        HistogramRenderHitTest::new(render, HitSeriesId(23), tolerance)?.hit_test(&context)
    }

    #[test]
    fn histogram_hit_matches_rendered_rectangle_and_preserves_series_identity() {
        let bar = render();
        let hit = hit_at(bar, 504.75, 300.0, 1.0).unwrap();
        assert_eq!(
            hit.kind,
            HitKind::Series {
                series_id: HitSeriesId(23)
            }
        );
        assert_eq!(hit.data_point.index, 12.0);
        assert!((hit.distance - 0.75).abs() < f64::EPSILON);
        assert_eq!(hit.screen_point, ScreenPoint { x: 504.0, y: 300.0 });
        assert!(hit_at(bar, 505.1, 300.0, 1.0).is_none());
    }

    #[test]
    fn histogram_hit_rejects_invalid_tolerance_and_degenerate_geometry() {
        assert!(HistogramRenderHitTest::new(render(), HitSeriesId(23), f64::NAN).is_none());
        assert!(HistogramRenderHitTest::new(render(), HitSeriesId(23), -0.1).is_none());
        for invalid in [
            HistogramBarRender {
                width: 0.0,
                ..render()
            },
            HistogramBarRender {
                width: f32::NAN,
                ..render()
            },
            HistogramBarRender {
                bottom_y: 290.0,
                ..render()
            },
            HistogramBarRender {
                center_x: f32::INFINITY,
                ..render()
            },
            HistogramBarRender {
                center_x: f32::MAX,
                ..render()
            },
            HistogramBarRender {
                center_x: f32::MAX,
                width: f32::MAX,
                ..render()
            },
            HistogramBarRender {
                top_y: f32::NAN,
                ..render()
            },
        ] {
            assert!(hit_at(invalid, 500.0, 300.0, 5.0).is_none());
        }
    }

    #[test]
    fn histogram_hit_ignores_bars_clipped_outside_the_chart_plot() {
        let viewport = viewport();
        let layout = layout();
        let x = layout.plot.left + 0.2;
        let y = layout.plot.top + layout.plot.height() / 2.0;
        let context = HitTestContext::new(&viewport, &layout, x, y, 100);
        let clipped = HistogramBarRender {
            center_x: (layout.plot.left - 5.0) as f32,
            top_y: y as f32 - 4.0,
            bottom_y: y as f32 + 4.0,
            ..render()
        };

        assert!(
            HistogramRenderHitTest::new(clipped, HitSeriesId(23), 1.5)
                .unwrap()
                .hit_test(&context)
                .is_none()
        );
    }

    #[test]
    fn histogram_pane_hit_clips_to_the_selected_pane_and_uses_local_price() {
        let pane_id = PaneId::new(81);
        let mut panes = PaneCollection::new();
        panes.add_pane(pane_id, 1.0).unwrap();
        let layout = ChartLayout::compute_with_panes(1_920.0, 1_080.0, panes.panes());
        let pane = layout.pane_rect(pane_id).unwrap();
        let x = pane.left + pane.width() / 2.0;
        let y = pane.top + pane.height() / 2.0;
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(100.0, 200.0);
        let viewport = ChartViewportSnapshot::new(HorizontalViewport::new(), vertical);
        let context = HitTestContext::new_for_pane(&viewport, &layout, pane_id, x, y, 100).unwrap();
        let bar = HistogramBarRender {
            center_x: x as f32,
            top_y: y as f32 - 4.0,
            bottom_y: y as f32 + 4.0,
            ..render()
        };
        let hit = HistogramRenderHitTest::new(bar, HitSeriesId(23), 1.0)
            .unwrap()
            .hit_test_in_pane(&context)
            .unwrap();
        assert_eq!(hit.data_point.index, 12.0);
        assert!((hit.data_point.price - 150.0).abs() < 1.0);

        let clipped = HistogramBarRender {
            top_y: pane.top as f32 - 3.0,
            bottom_y: pane.top as f32 - 1.0,
            ..bar
        };
        assert!(
            HistogramRenderHitTest::new(clipped, HitSeriesId(23), 1.5)
                .unwrap()
                .hit_test_in_pane(&context)
                .is_none()
        );
    }
}

#[cfg(test)]
mod scene_price_axis_marker_tests {
    use super::*;
    use crate::horizontal_viewport::HorizontalViewport;
    use crate::layout::ChartLayout;
    use crate::pane::PaneCollection;
    use crate::scene::{ChartViewportSnapshot, PriceAxisRender};
    use crate::vertical_viewport::VerticalViewport;

    fn setup() -> (ChartLayout, ChartViewportSnapshot) {
        let panes = PaneCollection::new();
        let layout = ChartLayout::compute_with_panes_and_price_axis_counts(
            1_920.0,
            1_080.0,
            1,
            1,
            panes.panes(),
        );
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(100.0, 200.0);
        (
            layout,
            ChartViewportSnapshot::new(HorizontalViewport::new(), vertical),
        )
    }

    fn marker(price: f64, rect: Rect, label: &str, left: bool) -> CurrentPriceMarker {
        let y = rect.top + rect.height() / 2.0;
        CurrentPriceMarker {
            price,
            y: y as f32,
            line_start_x: 0.0,
            line_end_x: 1.0,
            axis_marker_left: (rect.left + 3.0) as f32,
            axis_marker_right: (rect.right - 3.0) as f32,
            axis_marker_top: (y - 9.0) as f32,
            axis_marker_bottom: (y + 9.0) as f32,
            axis_on_left: left,
            label: label.to_owned(),
            color: crate::rendering::RenderColor::GREEN,
            line_color: crate::rendering::RenderColor::GREEN,
            line_width: 1.0,
            marker_corner_radius: 2,
            label_font_size: 12.0,
            label_color: crate::rendering::RenderColor::rgba(255, 255, 255, 255),
        }
    }

    fn axis(side: PriceScaleSide, marker: CurrentPriceMarker) -> PriceAxisRender {
        PriceAxisRender {
            series_id: crate::series::SeriesId::new(1),
            pane_id: PaneId::PRIMARY,
            scale_id: None,
            side,
            labels: Vec::new(),
            tick_values: Vec::new(),
            tick_marks: Vec::new(),
            current_price_marker: Some(marker),
        }
    }

    #[test]
    fn scene_axis_badges_hit_in_their_gutters_and_clamp_logical_index_to_plot_edge() {
        let (layout, viewport) = setup();
        let pane = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let left_axis = layout.left_price_axes[0];
        let right_axis = layout.right_price_axes[0];
        let layer = RenderLayer {
            price_axes: vec![
                axis(
                    PriceScaleSide::Left,
                    marker(101.0, left_axis, "101.00", true),
                ),
                axis(
                    PriceScaleSide::Right,
                    marker(202.0, right_axis, "202.00", false),
                ),
            ],
            ..RenderLayer::default()
        };
        let candidates = ScenePriceAxisMarkerHitTestCandidates::new(&layer, 1.0).unwrap();
        assert_eq!(candidates.len(), 2);

        let left_x = (left_axis.left + left_axis.right) / 2.0;
        let right_x = (right_axis.left + right_axis.right) / 2.0;
        let y = pane.top + pane.height() / 2.0;
        let left_ctx =
            HitTestContext::new_for_pane(&viewport, &layout, PaneId::PRIMARY, left_x, y, 100)
                .unwrap();
        let left_hit = candidates.hit_test(&left_ctx).unwrap();
        assert_eq!(
            left_hit.kind,
            HitKind::AxisLabel {
                axis: super::super::HitAxis::Price,
                label: "101.00".to_owned(),
            }
        );
        assert_eq!(left_hit.data_point.price, 101.0);
        let expected_left = viewport
            .screen_to_logical(0.0, Some(99), pane.width())
            .round()
            .clamp(0.0, 99.0);
        assert_eq!(left_hit.data_point.index, expected_left);

        let right_ctx =
            HitTestContext::new_for_pane(&viewport, &layout, PaneId::PRIMARY, right_x, y, 100)
                .unwrap();
        let right_hit = candidates.hit_test(&right_ctx).unwrap();
        assert_eq!(
            right_hit.kind,
            HitKind::AxisLabel {
                axis: super::super::HitAxis::Price,
                label: "202.00".to_owned(),
            }
        );
        assert_eq!(right_hit.data_point.price, 202.0);
        let expected_right = viewport
            .screen_to_logical(pane.width(), Some(99), pane.width())
            .round()
            .clamp(0.0, 99.0);
        assert_eq!(right_hit.data_point.index, expected_right);
        assert_eq!(candidates.hit_test_all(&right_ctx).len(), 1);
    }

    #[test]
    fn scene_axis_badges_reject_plot_points_and_pane_vertical_overflow() {
        let (layout, viewport) = setup();
        let pane = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let right_axis = layout.right_price_axes[0];
        let layer = RenderLayer {
            price_axes: vec![axis(
                PriceScaleSide::Right,
                marker(50.0, right_axis, "50.00", false),
            )],
            ..RenderLayer::default()
        };
        let candidates = ScenePriceAxisMarkerHitTestCandidates::new(&layer, 0.0).unwrap();
        let y = pane.top + pane.height() / 2.0;
        let plot_ctx = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            PaneId::PRIMARY,
            pane.right - 1.0,
            y,
            100,
        )
        .unwrap();
        assert!(candidates.hit_test(&plot_ctx).is_none());
        let outside_y = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            PaneId::PRIMARY,
            right_axis.left + 5.0,
            pane.top - 2.0,
            100,
        );
        let outside_y = outside_y.unwrap();
        assert!(candidates.hit_test(&outside_y).is_none());
    }

    #[test]
    fn scene_axis_badges_skip_overlay_and_invalid_geometry() {
        let (layout, _) = setup();
        let right = layout.right_price_axes[0];
        let invalid = marker(1.0, right, "bad", false);
        let mut invalid = invalid;
        invalid.axis_marker_right = f32::NAN;
        let layer = RenderLayer {
            price_axes: vec![
                axis(
                    PriceScaleSide::Overlay,
                    marker(2.0, right, "overlay", false),
                ),
                axis(PriceScaleSide::Right, invalid),
            ],
            ..RenderLayer::default()
        };
        let candidates = ScenePriceAxisMarkerHitTestCandidates::new(&layer, 1.0).unwrap();
        assert!(candidates.is_empty());
        assert!(ScenePriceAxisMarkerHitTestCandidates::new(&layer, f64::NAN).is_none());
        assert!(ScenePriceAxisMarkerHitTestCandidates::new(&layer, -1.0).is_none());
    }

    #[test]
    fn scene_axis_badges_are_scoped_to_their_owning_pane() {
        let secondary_id = PaneId::new(88);
        let mut panes = PaneCollection::new();
        panes.add_pane(secondary_id, 1.0).unwrap();
        let layout = ChartLayout::compute_with_panes_and_price_axis_counts(
            1_920.0,
            1_080.0,
            0,
            1,
            panes.panes(),
        );
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(100.0, 200.0);
        let viewport = ChartViewportSnapshot::new(HorizontalViewport::new(), vertical);
        let secondary = layout.pane_rect(secondary_id).unwrap();
        let right_axis = layout.right_price_axes[0];
        let y = secondary.top + secondary.height() / 2.0;
        let layer = RenderLayer {
            price_axes: vec![PriceAxisRender {
                series_id: crate::series::SeriesId::new(1),
                pane_id: secondary_id,
                scale_id: None,
                side: PriceScaleSide::Right,
                labels: Vec::new(),
                tick_values: Vec::new(),
                tick_marks: Vec::new(),
                current_price_marker: Some({
                    let mut badge = marker(77.0, right_axis, "77.00", false);
                    badge.y = y as f32;
                    badge.axis_marker_top = (y - 9.0) as f32;
                    badge.axis_marker_bottom = (y + 9.0) as f32;
                    badge
                }),
            }],
            ..RenderLayer::default()
        };
        let candidates = ScenePriceAxisMarkerHitTestCandidates::new(&layer, 1.0).unwrap();
        let x = (right_axis.left + right_axis.right) / 2.0;
        let primary_ctx =
            HitTestContext::new_for_pane(&viewport, &layout, PaneId::PRIMARY, x, y, 100).unwrap();
        assert!(candidates.hit_test(&primary_ctx).is_none());
        let secondary_ctx =
            HitTestContext::new_for_pane(&viewport, &layout, secondary_id, x, y, 100).unwrap();
        assert_eq!(
            candidates
                .hit_test(&secondary_ctx)
                .unwrap()
                .data_point
                .price,
            77.0
        );
    }

    #[test]
    fn scene_axis_badges_keep_legacy_primary_marker_compatibility() {
        let (layout, viewport) = setup();
        let pane = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let right_axis = layout.right_price_axes[0];
        let layer = RenderLayer {
            current_price_marker: Some(marker(88.0, right_axis, "88.00", false)),
            ..RenderLayer::default()
        };
        let candidates = ScenePriceAxisMarkerHitTestCandidates::new(&layer, 1.0).unwrap();
        assert_eq!(candidates.len(), 1);
        let ctx = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            PaneId::PRIMARY,
            (right_axis.left + right_axis.right) / 2.0,
            pane.top + pane.height() / 2.0,
            100,
        )
        .unwrap();
        assert_eq!(candidates.hit_test(&ctx).unwrap().data_point.price, 88.0);
    }
}

#[cfg(test)]
mod scene_crosshair_label_tests {
    use super::*;
    use crate::horizontal_viewport::HorizontalViewport;
    use crate::layout::ChartLayout;
    use crate::pane::PaneCollection;
    use crate::scene::{ChartViewportSnapshot, CrosshairPriceLabel, CrosshairRender};
    use crate::vertical_viewport::VerticalViewport;

    fn setup() -> (ChartLayout, ChartViewportSnapshot) {
        let panes = PaneCollection::new();
        let layout = ChartLayout::compute_with_panes_and_price_axis_counts(
            1_920.0,
            1_080.0,
            1,
            1,
            panes.panes(),
        );
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(100.0, 200.0);
        (
            layout,
            ChartViewportSnapshot::new(HorizontalViewport::new(), vertical),
        )
    }

    fn crosshair(layout: &ChartLayout) -> CrosshairRender {
        let pane = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let right = layout.right_price_axes[0];
        let left = layout.left_price_axes.first().copied().unwrap_or(right);
        let y = pane.top + pane.height() / 2.0;
        let time_x = (layout.time_axis.left + layout.time_axis.right) / 2.0;
        CrosshairRender {
            pane_id: PaneId::PRIMARY,
            x: layout.plot.left as f32 + layout.plot.width() as f32 * 0.4,
            y: y as f32,
            plot_left: layout.plot.left as f32,
            plot_right: layout.plot.right as f32,
            plot_top: layout.plot.top as f32,
            plot_bottom: layout.plot.bottom as f32,
            vertical_line_top: layout.plot.top as f32,
            vertical_line_bottom: layout.plot.bottom as f32,
            horizontal_line_left: pane.left as f32,
            horizontal_line_right: pane.right as f32,
            price_marker_left: (right.left + 1.0) as f32,
            price_marker_right: (right.right - 1.0) as f32,
            price_marker_top: (y - 9.0) as f32,
            price_marker_bottom: (y + 9.0) as f32,
            time_marker_left: (time_x - 55.0) as f32,
            time_marker_right: (time_x + 55.0) as f32,
            time_marker_top: (layout.time_axis.top + 3.0) as f32,
            time_marker_bottom: (layout.time_axis.bottom - 3.0) as f32,
            price: 123.0,
            index: 42,
            price_label: "123.00".to_owned(),
            price_labels: vec![
                CrosshairPriceLabel {
                    series_id: crate::series::SeriesId::new(1),
                    scale_id: None,
                    price: 101.0,
                    label: "101.00".to_owned(),
                    marker_left: (left.left + 1.0) as f32,
                    marker_right: (left.right - 1.0) as f32,
                    marker_top: (y - 9.0) as f32,
                    marker_bottom: (y + 9.0) as f32,
                    color: crate::rendering::RenderColor::GREEN,
                },
                CrosshairPriceLabel {
                    series_id: crate::series::SeriesId::new(2),
                    scale_id: None,
                    price: 202.0,
                    label: "202.00".to_owned(),
                    marker_left: (right.left + 1.0) as f32,
                    marker_right: (right.right - 1.0) as f32,
                    marker_top: (y - 9.0) as f32,
                    marker_bottom: (y + 9.0) as f32,
                    color: crate::rendering::RenderColor::GREEN,
                },
            ],
            time_label: "10:30".to_owned(),
            color: crate::rendering::RenderColor::GREEN,
            line_width: 1.0,
            marker_corner_radius: 2,
            label_font_size: 11.0,
            label_color: crate::rendering::RenderColor::rgba(255, 255, 255, 255),
        }
    }

    #[test]
    fn crosshair_price_and_time_badges_use_rendered_rectangles_and_semantics() {
        let (layout, viewport) = setup();
        let pane = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let right = layout.right_price_axes[0];
        let left = layout.left_price_axes.first().copied().unwrap_or(right);
        let time = layout.time_axis;
        let render = crosshair(&layout);
        let y = pane.top + pane.height() / 2.0;
        let layer = RenderLayer {
            crosshair: Some(render),
            ..RenderLayer::default()
        };
        let candidates = SceneCrosshairLabelHitTestCandidates::new(&layer, 0.0).unwrap();
        assert_eq!(candidates.len(), 3);

        let left_ctx = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            PaneId::PRIMARY,
            (left.left + left.right) / 2.0,
            y,
            100,
        )
        .unwrap();
        let left_hit = candidates.hit_test(&left_ctx).unwrap();
        assert_eq!(
            left_hit.kind,
            HitKind::AxisLabel {
                axis: super::super::HitAxis::Price,
                label: "101.00".to_owned(),
            }
        );
        assert_eq!(left_hit.data_point.price, 101.0);
        assert_eq!(left_hit.data_point.index, 42.0);

        let right_ctx = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            PaneId::PRIMARY,
            (right.left + right.right) / 2.0,
            y,
            100,
        )
        .unwrap();
        let right_hit = candidates.hit_test(&right_ctx).unwrap();
        assert_eq!(
            right_hit.kind,
            HitKind::AxisLabel {
                axis: super::super::HitAxis::Price,
                label: "202.00".to_owned(),
            }
        );
        assert_eq!(right_hit.data_point.price, 202.0);

        let time_ctx = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            PaneId::PRIMARY,
            (time.left + time.right) / 2.0,
            (time.top + time.bottom) / 2.0,
            100,
        )
        .unwrap();
        let time_hit = candidates.hit_test(&time_ctx).unwrap();
        assert_eq!(
            time_hit.kind,
            HitKind::AxisLabel {
                axis: super::super::HitAxis::Time,
                label: "10:30".to_owned(),
            }
        );
        assert_eq!(time_hit.data_point.price, 123.0);
        assert_eq!(candidates.hit_test_all(&time_ctx).len(), 1);
        assert_eq!(time_hit.distance, 0.0);
        let outside_tolerance = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            PaneId::PRIMARY,
            (left.left + left.right) / 2.0,
            y + 12.0,
            100,
        )
        .unwrap();
        assert!(candidates.hit_test(&outside_tolerance).is_none());
    }

    #[test]
    fn crosshair_price_badge_uses_legacy_primary_marker_when_per_scale_labels_are_empty() {
        let (layout, viewport) = setup();
        let pane = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let right = layout.right_price_axes[0];
        let mut render = crosshair(&layout);
        render.price_labels.clear();
        let layer = RenderLayer {
            crosshair: Some(render),
            ..RenderLayer::default()
        };
        let candidates = SceneCrosshairLabelHitTestCandidates::new(&layer, 1.0).unwrap();
        assert_eq!(candidates.len(), 2);
        let ctx = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            PaneId::PRIMARY,
            (right.left + right.right) / 2.0,
            pane.top + pane.height() / 2.0,
            100,
        )
        .unwrap();
        let hit = candidates.hit_test(&ctx).unwrap();
        assert_eq!(
            hit.kind,
            HitKind::AxisLabel {
                axis: super::super::HitAxis::Price,
                label: "123.00".to_owned(),
            }
        );
        assert_eq!(hit.data_point.price, 123.0);
    }

    #[test]
    fn crosshair_badges_are_scoped_to_the_active_pane() {
        let secondary_id = PaneId::new(89);
        let mut panes = PaneCollection::new();
        panes.add_pane(secondary_id, 1.0).unwrap();
        let layout = ChartLayout::compute_with_panes_and_price_axis_counts(
            1_920.0,
            1_080.0,
            0,
            1,
            panes.panes(),
        );
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(100.0, 200.0);
        let viewport = ChartViewportSnapshot::new(HorizontalViewport::new(), vertical);
        let secondary = layout.pane_rect(secondary_id).unwrap();
        let right = layout.right_price_axes[0];
        let mut render = crosshair(&layout);
        render.pane_id = secondary_id;
        render.y = (secondary.top + secondary.height() / 2.0) as f32;
        for label in &mut render.price_labels {
            label.marker_top = render.y - 9.0;
            label.marker_bottom = render.y + 9.0;
        }
        render.price_labels.truncate(1);
        let layer = RenderLayer {
            crosshair: Some(render),
            ..RenderLayer::default()
        };
        let candidates = SceneCrosshairLabelHitTestCandidates::new(&layer, 1.0).unwrap();
        let x = (right.left + right.right) / 2.0;
        let y = secondary.top + secondary.height() / 2.0;
        let primary_ctx =
            HitTestContext::new_for_pane(&viewport, &layout, PaneId::PRIMARY, x, y, 100).unwrap();
        assert!(candidates.hit_test(&primary_ctx).is_none());
        let secondary_ctx =
            HitTestContext::new_for_pane(&viewport, &layout, secondary_id, x, y, 100).unwrap();
        assert_eq!(
            candidates
                .hit_test(&secondary_ctx)
                .unwrap()
                .data_point
                .price,
            101.0
        );
    }

    #[test]
    fn time_label_candidate_is_skipped_when_crosshair_price_is_non_finite() {
        let (layout, _) = setup();
        let mut render = crosshair(&layout);
        render.price = f64::NAN;
        render.price_labels.clear();
        let layer = RenderLayer {
            crosshair: Some(render),
            ..RenderLayer::default()
        };
        let candidates = SceneCrosshairLabelHitTestCandidates::new(&layer, 1.0).unwrap();
        assert!(candidates.is_empty());
    }
    #[test]
    fn crosshair_candidate_builder_rejects_invalid_tolerance_and_skips_invalid_badges() {
        let (layout, _) = setup();
        let mut render = crosshair(&layout);
        render.time_marker_right = f32::NAN;
        render.price_labels[0].marker_bottom = render.price_labels[0].marker_top;
        let layer = RenderLayer {
            crosshair: Some(render),
            ..RenderLayer::default()
        };
        let candidates = SceneCrosshairLabelHitTestCandidates::new(&layer, 1.0).unwrap();
        assert_eq!(candidates.len(), 1);
        assert!(SceneCrosshairLabelHitTestCandidates::new(&layer, f64::NAN).is_none());
        assert!(SceneCrosshairLabelHitTestCandidates::new(&layer, -1.0).is_none());
        assert!(
            SceneCrosshairLabelHitTestCandidates::new(&RenderLayer::default(), 1.0)
                .unwrap()
                .is_empty()
        );
    }
}

#[cfg(test)]
mod scene_crosshair_line_tests {
    use super::*;
    use crate::horizontal_viewport::HorizontalViewport;
    use crate::layout::ChartLayout;
    use crate::pane::PaneCollection;
    use crate::scene::{ChartViewportSnapshot, CrosshairRender};
    use crate::vertical_viewport::VerticalViewport;

    fn setup(with_secondary: bool) -> (ChartLayout, ChartViewportSnapshot, Option<PaneId>) {
        let mut panes = PaneCollection::new();
        let secondary = with_secondary.then(|| {
            let id = PaneId::new(90);
            panes.add_pane(id, 1.0).unwrap();
            id
        });
        let layout = ChartLayout::compute_with_panes_and_price_axis_counts(
            1_920.0,
            1_080.0,
            0,
            1,
            panes.panes(),
        );
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(100.0, 200.0);
        (
            layout,
            ChartViewportSnapshot::new(HorizontalViewport::new(), vertical),
            secondary,
        )
    }

    fn crosshair(layout: &ChartLayout, pane_id: PaneId) -> CrosshairRender {
        let pane = layout.pane_rect(pane_id).unwrap();
        let y = pane.top + pane.height() / 2.0;
        let x = layout.plot.left + layout.plot.width() * 0.4;
        CrosshairRender {
            pane_id,
            x: x as f32,
            y: y as f32,
            plot_left: layout.plot.left as f32,
            plot_right: layout.plot.right as f32,
            plot_top: layout.plot.top as f32,
            plot_bottom: layout.plot.bottom as f32,
            vertical_line_top: layout.plot.top as f32,
            vertical_line_bottom: layout.plot.bottom as f32,
            horizontal_line_left: pane.left as f32,
            horizontal_line_right: pane.right as f32,
            price_marker_left: 0.0,
            price_marker_right: 0.0,
            price_marker_top: 0.0,
            price_marker_bottom: 0.0,
            time_marker_left: 0.0,
            time_marker_right: 0.0,
            time_marker_top: 0.0,
            time_marker_bottom: 0.0,
            price: 150.0,
            index: 42,
            price_label: String::new(),
            price_labels: Vec::new(),
            time_label: String::new(),
            color: crate::rendering::RenderColor::GREEN,
            line_width: 2.0,
            marker_corner_radius: 2,
            label_font_size: 11.0,
            label_color: crate::rendering::RenderColor::rgba(255, 255, 255, 255),
        }
    }

    #[test]
    fn crosshair_lines_return_axis_semantics_and_axis_specific_data_coordinates() {
        let (layout, viewport, _) = setup(false);
        let pane = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let render = crosshair(&layout, PaneId::PRIMARY);
        let x = f64::from(render.x);
        let y = f64::from(render.y);
        let layer = RenderLayer {
            crosshair: Some(render),
            ..RenderLayer::default()
        };
        let candidates = SceneCrosshairLineHitTestCandidates::new(&layer, 1.0).unwrap();
        assert_eq!(candidates.len(), 2);

        let vertical_ctx = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            PaneId::PRIMARY,
            x + 0.5,
            pane.top + pane.height() * 0.25,
            100,
        )
        .unwrap();
        let vertical_hit = candidates.hit_test(&vertical_ctx).unwrap();
        assert_eq!(
            vertical_hit.kind,
            HitKind::Crosshair {
                axis: super::super::HitAxis::Time,
            }
        );
        assert_eq!(vertical_hit.data_point.index, 42.0);
        assert_eq!(
            vertical_hit.data_point.price,
            vertical_ctx.cursor_to_data().unwrap().price,
        );

        let horizontal_ctx = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            PaneId::PRIMARY,
            pane.left + pane.width() * 0.75,
            y + 0.5,
            100,
        )
        .unwrap();
        let horizontal_hit = candidates.hit_test(&horizontal_ctx).unwrap();
        assert_eq!(
            horizontal_hit.kind,
            HitKind::Crosshair {
                axis: super::super::HitAxis::Price,
            }
        );
        assert_eq!(horizontal_hit.data_point.price, 150.0);
        assert_eq!(
            horizontal_hit.data_point.index,
            horizontal_ctx.cursor_to_data().unwrap().index,
        );

        let crossing_ctx =
            HitTestContext::new_for_pane(&viewport, &layout, PaneId::PRIMARY, x, y, 100).unwrap();
        assert_eq!(candidates.hit_test_all(&crossing_ctx).len(), 2);
    }

    #[test]
    fn vertical_crosshair_line_spans_the_pane_stack_but_horizontal_line_is_pane_local() {
        let (layout, viewport, secondary_id) = setup(true);
        let secondary_id = secondary_id.unwrap();
        let secondary = layout.pane_rect(secondary_id).unwrap();
        let render = crosshair(&layout, PaneId::PRIMARY);
        let x = f64::from(render.x);
        let layer = RenderLayer {
            crosshair: Some(render),
            ..RenderLayer::default()
        };
        let candidates = SceneCrosshairLineHitTestCandidates::new(&layer, 1.0).unwrap();

        let secondary_ctx = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            secondary_id,
            x,
            secondary.top + secondary.height() / 2.0,
            100,
        )
        .unwrap();
        let vertical_hit = candidates.hit_test(&secondary_ctx).unwrap();
        assert_eq!(
            vertical_hit.kind,
            HitKind::Crosshair {
                axis: super::super::HitAxis::Time,
            }
        );

        let secondary_horizontal_ctx = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            secondary_id,
            secondary.left + secondary.width() / 2.0,
            secondary.top + secondary.height() / 2.0,
            100,
        )
        .unwrap();
        assert!(candidates.hit_test(&secondary_horizontal_ctx).is_none());

        let secondary_crosshair = crosshair(&layout, secondary_id);
        let secondary_layer = RenderLayer {
            crosshair: Some(secondary_crosshair),
            ..RenderLayer::default()
        };
        let secondary_candidates =
            SceneCrosshairLineHitTestCandidates::new(&secondary_layer, 1.0).unwrap();
        let secondary_horizontal_hit = secondary_candidates
            .hit_test(&secondary_horizontal_ctx)
            .unwrap();
        assert_eq!(
            secondary_horizontal_hit.kind,
            HitKind::Crosshair {
                axis: super::super::HitAxis::Price,
            }
        );
        assert_eq!(secondary_horizontal_hit.data_point.price, 150.0);
    }

    #[test]
    fn legacy_hit_testing_routes_crosshair_lines_to_the_pointer_pane() {
        let (layout, base_viewport, secondary_id) = setup(true);
        let secondary_id = secondary_id.unwrap();
        let secondary = layout.pane_rect(secondary_id).unwrap();

        let mut secondary_vertical = VerticalViewport::new();
        assert!(secondary_vertical.set_reference(10.0, 30.0));
        let viewport = base_viewport
            .clone()
            .with_pane_vertical_viewports([(secondary_id, secondary_vertical)]);

        let primary_render = crosshair(&layout, PaneId::PRIMARY);
        let primary_x = f64::from(primary_render.x);
        let primary_layer = RenderLayer {
            crosshair: Some(primary_render),
            ..RenderLayer::default()
        };
        let primary_candidates =
            SceneCrosshairLineHitTestCandidates::new(&primary_layer, 1.0).unwrap();
        let secondary_y = secondary.top + secondary.height() / 2.0;
        let secondary_pointer =
            HitTestContext::new(&viewport, &layout, primary_x, secondary_y, 100);
        let vertical_hit = hit_test_objects(&primary_candidates.objects, &secondary_pointer)
            .expect("vertical time line should be selectable in a secondary pane");
        assert_eq!(
            vertical_hit.hit.kind,
            HitKind::Crosshair {
                axis: super::super::HitAxis::Time,
            },
        );
        assert_eq!(
            hit_test_all(&primary_candidates.objects, &secondary_pointer).len(),
            1,
        );

        let secondary_scale_value = secondary_vertical
            .coordinate_to_value(secondary_y - secondary.top, 0.0, secondary.height())
            .unwrap();
        let expected_secondary_price = secondary_vertical
            .scale_type()
            .from_scale_value(secondary_scale_value, secondary_vertical.percentage_base())
            .unwrap();
        assert!((vertical_hit.hit.data_point.price - expected_secondary_price).abs() < 1e-9);

        let primary_scale_value = base_viewport
            .price_at_coordinate(secondary_y - layout.plot.top, 0.0, layout.plot.height())
            .unwrap();
        let primary_price = base_viewport
            .scale_value_to_price(primary_scale_value)
            .unwrap();
        assert_ne!(vertical_hit.hit.data_point.price, primary_price);

        let bottom_pointer =
            HitTestContext::new(&viewport, &layout, primary_x, layout.plot.bottom, 100);
        let bottom_hit = hit_test_objects(&primary_candidates.objects, &bottom_pointer)
            .expect("the final pane bottom edge should route to the final pane");
        assert_eq!(
            bottom_hit.hit.kind,
            HitKind::Crosshair {
                axis: super::super::HitAxis::Time,
            },
        );

        let secondary_render = crosshair(&layout, secondary_id);
        let secondary_x = f64::from(secondary_render.x);
        let secondary_y = f64::from(secondary_render.y);
        let secondary_layer = RenderLayer {
            crosshair: Some(secondary_render),
            ..RenderLayer::default()
        };
        let secondary_candidates =
            SceneCrosshairLineHitTestCandidates::new(&secondary_layer, 1.0).unwrap();
        let secondary_pointer =
            HitTestContext::new(&viewport, &layout, secondary_x, secondary_y, 100);
        let hits = hit_test_all(&secondary_candidates.objects, &secondary_pointer);
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().any(|(_, hit)| {
            hit.kind
                == HitKind::Crosshair {
                    axis: super::super::HitAxis::Time,
                }
        }));
        assert!(hits.iter().any(|(_, hit)| {
            hit.kind
                == HitKind::Crosshair {
                    axis: super::super::HitAxis::Price,
                }
        }));
    }

    #[test]
    fn crosshair_time_label_rejects_non_finite_prices() {
        let rect = Rect::new(10.0, 10.0, 30.0, 30.0);
        for price in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(
                CrosshairLabelRenderHitTest::new(
                    rect,
                    PaneId::PRIMARY,
                    super::super::HitAxis::Time,
                    "10:30".to_owned(),
                    price,
                    42.0,
                    1.0,
                )
                .is_none()
            );
        }
    }
    #[test]
    fn pane_crosshair_time_hits_return_market_prices_for_percentage_and_log_scales() {
        let (layout, base_viewport, secondary_id) = setup(true);
        let secondary = layout.pane_rect(secondary_id.unwrap()).unwrap();
        let render = crosshair(&layout, PaneId::PRIMARY);
        let x = f64::from(render.x);
        let layer = RenderLayer {
            crosshair: Some(render),
            ..RenderLayer::default()
        };
        let candidates = SceneCrosshairLineHitTestCandidates::new(&layer, 1.0).unwrap();

        for (scale_type, percentage_base, min_price, max_price, target_price) in [
            (
                crate::price_scale::PriceScaleType::Percentage,
                Some(100.0),
                90.0,
                110.0,
                110.0,
            ),
            (
                crate::price_scale::PriceScaleType::Logarithmic,
                None,
                10.0,
                100.0,
                20.0,
            ),
        ] {
            let mut pane_viewport = VerticalViewport::new();
            if let Some(base) = percentage_base {
                pane_viewport.set_percentage_base(base).unwrap();
            }
            pane_viewport.set_scale_type(scale_type).unwrap();
            assert!(pane_viewport.update_auto_range(min_price, max_price));
            let y = secondary.top
                + pane_viewport
                    .value_to_coordinate(target_price, 0.0, secondary.height())
                    .unwrap();
            let viewport = base_viewport
                .clone()
                .with_pane_vertical_viewports([(secondary_id.unwrap(), pane_viewport)]);
            let ctx = HitTestContext::new(&viewport, &layout, x, y, 100);
            let hit = hit_test_objects(&candidates.objects, &ctx)
                .expect("vertical crosshair should hit in the pane-local scale");
            assert!(
                (hit.hit.data_point.price - target_price).abs() < target_price.abs() * 1e-9,
                "expected market price {target_price}, got {} for {scale_type:?}",
                hit.hit.data_point.price,
            );
        }
    }
    #[test]
    fn crosshair_line_candidates_reject_invalid_tolerance_and_geometry() {
        let (layout, _, _) = setup(false);
        let mut render = crosshair(&layout, PaneId::PRIMARY);
        let layer = RenderLayer {
            crosshair: Some(render.clone()),
            ..RenderLayer::default()
        };
        assert!(SceneCrosshairLineHitTestCandidates::new(&layer, f64::NAN).is_none());
        assert!(SceneCrosshairLineHitTestCandidates::new(&layer, -1.0).is_none());

        render.line_width = f32::NAN;
        let invalid_width = RenderLayer {
            crosshair: Some(render.clone()),
            ..RenderLayer::default()
        };
        assert!(
            SceneCrosshairLineHitTestCandidates::new(&invalid_width, 1.0)
                .unwrap()
                .is_empty()
        );

        let mut invalid_vertical = crosshair(&layout, PaneId::PRIMARY);
        invalid_vertical.x = f32::NAN;
        let invalid_vertical_layer = RenderLayer {
            crosshair: Some(invalid_vertical),
            ..RenderLayer::default()
        };
        assert_eq!(
            SceneCrosshairLineHitTestCandidates::new(&invalid_vertical_layer, 1.0)
                .unwrap()
                .len(),
            1,
        );

        let mut invalid_horizontal = crosshair(&layout, PaneId::PRIMARY);
        invalid_horizontal.y = f32::NAN;
        let invalid_horizontal_layer = RenderLayer {
            crosshair: Some(invalid_horizontal),
            ..RenderLayer::default()
        };
        assert_eq!(
            SceneCrosshairLineHitTestCandidates::new(&invalid_horizontal_layer, 1.0)
                .unwrap()
                .len(),
            1,
        );
        render.vertical_line_bottom = render.vertical_line_top;
        render.horizontal_line_right = render.horizontal_line_left;
        let invalid_segments = RenderLayer {
            crosshair: Some(render),
            ..RenderLayer::default()
        };
        assert!(
            SceneCrosshairLineHitTestCandidates::new(&invalid_segments, 1.0)
                .unwrap()
                .is_empty()
        );
        assert!(
            SceneCrosshairLineHitTestCandidates::new(&RenderLayer::default(), 1.0)
                .unwrap()
                .is_empty()
        );
    }
}

#[cfg(test)]
mod series_specific_viewport_hit_tests {
    use super::*;
    use crate::horizontal_viewport::HorizontalViewport;
    use crate::layout::ChartLayout;
    use crate::pane::PaneCollection;
    use crate::rendering::RenderColor;
    use crate::scene::{ChartViewportSnapshot, HistogramRenderLayer, SeriesRenderLayer};
    use crate::series::SeriesId;
    use crate::vertical_viewport::VerticalViewport;

    #[test]
    fn candlestick_and_histogram_hits_use_their_own_assigned_price_scales() {
        let pane_id = PaneId::new(77);
        let candle_id = SeriesId::new(701);
        let histogram_id = SeriesId::new(702);

        let mut panes = PaneCollection::new();
        panes.add_pane(pane_id, 1.0).unwrap();
        let layout = ChartLayout::compute_with_panes_and_price_axis_counts(
            800.0,
            600.0,
            0,
            1,
            panes.panes(),
        );
        let pane = layout.pane_rect(pane_id).unwrap();
        let x = pane.left + pane.width() / 2.0;
        let y = pane.top + pane.height() / 2.0;

        let mut primary_viewport = VerticalViewport::new();
        primary_viewport.update_auto_range(100.0, 200.0);
        let mut active_pane_viewport = VerticalViewport::new();
        active_pane_viewport.update_auto_range(40.0, 60.0);
        let mut candle_viewport = VerticalViewport::new();
        assert!(candle_viewport.set_reference(10.0, 20.0));
        let mut histogram_viewport = VerticalViewport::new();
        assert!(histogram_viewport.set_reference(100.0, 200.0));

        let viewport = ChartViewportSnapshot::new(HorizontalViewport::new(), primary_viewport)
            .with_pane_vertical_viewports([(pane_id, active_pane_viewport)])
            .with_series_vertical_viewports([
                (candle_id, candle_viewport),
                (histogram_id, histogram_viewport),
            ]);

        let candle = CandleRender {
            index: 42,
            open_y: (y - 2.0) as f32,
            high_y: (y - 8.0) as f32,
            low_y: (y + 8.0) as f32,
            close_y: (y + 2.0) as f32,
            center_x: x as f32,
            body_width: 8.0,
            wick_width: 2.0,
            color: RenderColor::GREEN,
            volume: 0.0,
        };
        let histogram = HistogramBarRender {
            index: 42,
            center_x: x as f32,
            top_y: (y - 8.0) as f32,
            bottom_y: (y + 8.0) as f32,
            width: 8.0,
            color: RenderColor::RED,
        };
        let layer = RenderLayer {
            series: vec![SeriesRenderLayer {
                series_id: candle_id,
                pane_id,
                price_scale_id: None,
                z_order: 0,
                candles: vec![candle],
            }],
            histogram_series: vec![HistogramRenderLayer {
                series_id: histogram_id,
                pane_id,
                price_scale_id: None,
                z_order: 1,
                bars: vec![histogram],
            }],
            ..RenderLayer::default()
        };
        let candidates = SceneHitTestCandidates::new(&layer, 1.0).unwrap();

        let pane_context =
            HitTestContext::new_for_pane(&viewport, &layout, pane_id, x, y, 100).unwrap();
        let pane_hits = candidates.hit_test_all(&pane_context);
        assert_eq!(pane_hits.len(), 2);
        let candle_hit = pane_hits
            .iter()
            .find(|hit| {
                hit.kind
                    == HitKind::Series {
                        series_id: HitSeriesId(candle_id.value()),
                    }
            })
            .unwrap();
        let histogram_hit = pane_hits
            .iter()
            .find(|hit| {
                hit.kind
                    == HitKind::Series {
                        series_id: HitSeriesId(histogram_id.value()),
                    }
            })
            .unwrap();
        let expected_candle_price = candle_viewport
            .coordinate_to_value(y - pane.top, 0.0, pane.height())
            .unwrap();
        let expected_histogram_price = histogram_viewport
            .coordinate_to_value(y - pane.top, 0.0, pane.height())
            .unwrap();
        assert!((candle_hit.data_point.price - expected_candle_price).abs() < 1e-9);
        assert!((histogram_hit.data_point.price - expected_histogram_price).abs() < 1e-9);
        assert_ne!(candle_hit.data_point.price, histogram_hit.data_point.price);

        let legacy_context = HitTestContext::new(&viewport, &layout, x, y, 100);
        let legacy_hits = candidates
            .objects
            .iter()
            .filter_map(|object| object.object().hit_test(&legacy_context))
            .collect::<Vec<_>>();
        assert_eq!(legacy_hits.len(), 2);
        let legacy_candle = legacy_hits
            .iter()
            .find(|hit| {
                hit.kind
                    == HitKind::Series {
                        series_id: HitSeriesId(candle_id.value()),
                    }
            })
            .unwrap();
        let legacy_histogram = legacy_hits
            .iter()
            .find(|hit| {
                hit.kind
                    == HitKind::Series {
                        series_id: HitSeriesId(histogram_id.value()),
                    }
            })
            .unwrap();
        assert!((legacy_candle.data_point.price - expected_candle_price).abs() < 1e-9);
        assert!((legacy_histogram.data_point.price - expected_histogram_price).abs() < 1e-9);
    }
}

#[cfg(test)]
mod series_marker_hit_tests {
    use super::*;
    use crate::horizontal_viewport::HorizontalViewport;
    use crate::layout::ChartLayout;
    use crate::scene::{ChartViewportSnapshot, SeriesMarkerTextRender};
    use crate::series::SeriesId;
    use crate::series_markers::{SeriesMarkerPosition, SeriesMarkerShape, SeriesMarkerZOrder};
    use crate::vertical_viewport::VerticalViewport;

    fn marker(shape: SeriesMarkerShape) -> SeriesMarkerRender {
        SeriesMarkerRender {
            series_id: SeriesId::new(7),
            pane_id: PaneId::PRIMARY,
            price_scale_id: None,
            series_z_order: 1,
            z_order: SeriesMarkerZOrder::Normal,
            timestamp_ms: 1_700_000_000_000,
            logical_index: 4,
            marker_id: Some("entry-7".to_owned()),
            text: None,
            shape,
            position: SeriesMarkerPosition::InBar,
            color: crate::RenderColor::GREEN,
            size: 1.0,
            price: 42.5,
            x: 100.0,
            y: 60.0,
            glyph_size: 10.0,
            shape_size: 9.0,
            arrow_base_width: matches!(
                shape,
                SeriesMarkerShape::ArrowUp | SeriesMarkerShape::ArrowDown
            )
            .then_some(3.0),
            shape_margin: 3.0,
            glyph_y: 60.0,
            text_layout: None,
            collection_index: 2,
        }
    }

    fn pane_context<'a>(
        viewport: &'a ChartViewportSnapshot,
        layout: &'a ChartLayout,
        x: f64,
        y: f64,
    ) -> PaneHitTestContext<'a> {
        HitTestContext::new_for_pane(viewport, layout, PaneId::PRIMARY, x, y, 10).unwrap()
    }

    fn viewport() -> ChartViewportSnapshot {
        let horizontal = HorizontalViewport::new();
        let mut vertical = VerticalViewport::new();
        vertical.update_auto_range(0.0, 100.0);
        ChartViewportSnapshot::new(horizontal, vertical)
    }

    #[test]
    fn all_marker_shapes_hit_their_rendered_centers() {
        for shape in [
            SeriesMarkerShape::Circle,
            SeriesMarkerShape::Square,
            SeriesMarkerShape::ArrowUp,
            SeriesMarkerShape::ArrowDown,
        ] {
            let adapter = SeriesMarkerRenderHitTest::new(marker(shape), 0.0).unwrap();
            let layout = ChartLayout::compute(640.0, 480.0);
            let viewport = viewport();
            let ctx = pane_context(&viewport, &layout, 100.0, 60.0);
            let hit = adapter.hit_test_in_pane(&ctx).unwrap();
            assert_eq!(hit.distance, 0.0, "{shape:?}");
            assert_eq!(hit.data_point.index, 4.0);
            assert_eq!(hit.data_point.price, 42.5);
            assert!(matches!(hit.kind, HitKind::SeriesMarker { .. }));
        }
    }

    #[test]
    fn arrow_head_and_shaft_are_independently_hit_testable() {
        let layout = ChartLayout::compute(640.0, 480.0);
        let viewport = viewport();
        let up = SeriesMarkerRenderHitTest::new(marker(SeriesMarkerShape::ArrowUp), 0.0).unwrap();
        let head = pane_context(&viewport, &layout, 100.0, 56.0);
        let shaft = pane_context(&viewport, &layout, 100.0, 63.0);
        assert!(up.hit_test_in_pane(&head).is_some());
        assert!(up.hit_test_in_pane(&shaft).is_some());

        let down =
            SeriesMarkerRenderHitTest::new(marker(SeriesMarkerShape::ArrowDown), 0.0).unwrap();
        let down_head = pane_context(&viewport, &layout, 100.0, 64.0);
        let down_shaft = pane_context(&viewport, &layout, 100.0, 57.0);
        assert!(down.hit_test_in_pane(&down_head).is_some());
        assert!(down.hit_test_in_pane(&down_shaft).is_some());
    }

    #[test]
    fn one_pixel_arrow_shaft_remains_hit_testable() {
        let mut render = marker(SeriesMarkerShape::ArrowUp);
        render.arrow_base_width = Some(1.0);
        let adapter = SeriesMarkerRenderHitTest::new(render, 0.0).unwrap();
        let layout = ChartLayout::compute(640.0, 480.0);
        let viewport = viewport();
        let center = pane_context(&viewport, &layout, 100.0, 63.0);
        assert_eq!(adapter.hit_test_in_pane(&center).unwrap().distance, 0.0);
        let outside = pane_context(&viewport, &layout, 100.0, 66.01);
        assert!(adapter.hit_test_in_pane(&outside).is_none());
    }
    #[test]
    fn measured_label_can_be_hit_without_a_glyph() {
        let mut render = marker(SeriesMarkerShape::Circle);
        render.glyph_size = 0.0;
        render.shape_size = 0.0;
        render.text = Some("BUY".to_owned());
        render.text_layout = Some(SeriesMarkerTextRender {
            content: "BUY".to_owned(),
            x: 120.0,
            y: 80.0,
            width: 24.0,
            height: 12.0,
        });
        let adapter = SeriesMarkerRenderHitTest::new(render, 0.0).unwrap();
        let layout = ChartLayout::compute(640.0, 480.0);
        let viewport = viewport();
        let ctx = pane_context(&viewport, &layout, 130.0, 80.0);
        let hit = adapter.hit_test_in_pane(&ctx).unwrap();
        assert_eq!(hit.distance, 0.0);
        assert_eq!(hit.data_point.price, 42.5);
    }

    #[test]
    fn text_and_glyph_overlap_remains_a_single_marker_hit() {
        let mut render = marker(SeriesMarkerShape::Square);
        render.text = Some("X".to_owned());
        render.text_layout = Some(SeriesMarkerTextRender {
            content: "X".to_owned(),
            x: 96.0,
            y: 60.0,
            width: 8.0,
            height: 8.0,
        });
        let adapter = SeriesMarkerRenderHitTest::new(render, 0.0).unwrap();
        let layout = ChartLayout::compute(640.0, 480.0);
        let viewport = viewport();
        let ctx = pane_context(&viewport, &layout, 100.0, 60.0);
        let hit = adapter.hit_test_in_pane(&ctx).unwrap();
        assert!(matches!(hit.kind, HitKind::SeriesMarker { .. }));
        assert_eq!(hit.distance, 0.0);
    }

    #[test]
    fn configured_tolerance_is_the_maximum_miss_distance_for_circle_and_arrows() {
        let layout = ChartLayout::compute(640.0, 480.0);
        let viewport = viewport();

        let circle =
            SeriesMarkerRenderHitTest::new(marker(SeriesMarkerShape::Circle), 0.0).unwrap();
        assert!(
            circle
                .hit_test_in_pane(&pane_context(&viewport, &layout, 104.0, 60.0))
                .is_some()
        );
        assert!(
            circle
                .hit_test_in_pane(&pane_context(&viewport, &layout, 105.01, 60.0))
                .is_none()
        );

        let arrow =
            SeriesMarkerRenderHitTest::new(marker(SeriesMarkerShape::ArrowUp), 0.0).unwrap();
        assert!(
            arrow
                .hit_test_in_pane(&pane_context(&viewport, &layout, 100.0, 56.0))
                .is_some()
        );
        assert!(
            arrow
                .hit_test_in_pane(&pane_context(&viewport, &layout, 100.0, 54.99))
                .is_none()
        );
        assert!(
            arrow
                .hit_test_in_pane(&pane_context(&viewport, &layout, 100.0, 63.0))
                .is_some()
        );
        assert!(
            arrow
                .hit_test_in_pane(&pane_context(&viewport, &layout, 102.01, 63.0))
                .is_none()
        );
    }

    #[test]
    fn tolerance_boundary_uses_distance_to_square_geometry() {
        let adapter =
            SeriesMarkerRenderHitTest::new(marker(SeriesMarkerShape::Square), 1.0).unwrap();
        let layout = ChartLayout::compute(640.0, 480.0);
        let viewport = viewport();
        let boundary = pane_context(&viewport, &layout, 106.0, 60.0);
        assert_eq!(adapter.hit_test_in_pane(&boundary).unwrap().distance, 1.0);
        let outside = pane_context(&viewport, &layout, 106.01, 60.0);
        assert!(adapter.hit_test_in_pane(&outside).is_none());
    }

    #[test]
    fn invalid_geometry_and_tolerance_are_rejected_without_panics() {
        let render = marker(SeriesMarkerShape::Circle);
        assert!(SeriesMarkerRenderHitTest::new(render.clone(), f64::NAN).is_none());
        assert!(SeriesMarkerRenderHitTest::new(render.clone(), -1.0).is_none());
        let mut invalid = render.clone();
        invalid.price = f64::INFINITY;
        assert!(SeriesMarkerRenderHitTest::new(invalid, 1.0).is_none());
        let mut invalid_arrow = marker(SeriesMarkerShape::ArrowUp);
        invalid_arrow.arrow_base_width = None;
        assert!(SeriesMarkerRenderHitTest::new(invalid_arrow, 1.0).is_none());
        let mut invalid_text = render;
        invalid_text.glyph_size = 0.0;
        invalid_text.shape_size = 0.0;
        invalid_text.text_layout = Some(SeriesMarkerTextRender {
            content: "bad".to_owned(),
            x: f32::NAN,
            y: 10.0,
            width: 20.0,
            height: 10.0,
        });
        assert!(SeriesMarkerRenderHitTest::new(invalid_text, 1.0).is_none());

        let mut orphan_text = marker(SeriesMarkerShape::Circle);
        orphan_text.glyph_size = 0.0;
        orphan_text.shape_size = 0.0;
        orphan_text.text_layout = Some(SeriesMarkerTextRender {
            content: "orphan".to_owned(),
            x: 90.0,
            y: 60.0,
            width: 20.0,
            height: 10.0,
        });
        assert!(SeriesMarkerRenderHitTest::new(orphan_text, 1.0).is_none());
    }

    #[test]
    fn pane_scoping_rejects_hits_outside_the_owning_pane() {
        use crate::pane::{PaneCollection, PaneId};
        let mut panes = PaneCollection::new();
        let other = PaneId::new(9);
        panes.add_pane(other, 1.0).unwrap();
        let layout = ChartLayout::compute_with_panes(640.0, 480.0, panes.panes());
        let viewport = viewport();
        let primary = layout.pane_rect(PaneId::PRIMARY).unwrap();
        let secondary = layout.pane_rect(other).unwrap();
        let mut render = marker(SeriesMarkerShape::Circle);
        render.pane_id = PaneId::PRIMARY;
        render.x = (primary.left + primary.width() / 2.0) as f32;
        render.glyph_y = (primary.bottom - 1.0) as f32;
        let adapter = SeriesMarkerRenderHitTest::new(render, 20.0).unwrap();
        let adjacent_context = HitTestContext::new_for_pane(
            &viewport,
            &layout,
            other,
            secondary.left + secondary.width() / 2.0,
            secondary.top + 1.0,
            10,
        )
        .unwrap();
        assert!(adapter.hit_test_in_pane(&adjacent_context).is_none());
    }

    #[test]
    fn scene_candidates_follow_marker_layer_series_and_collection_paint_order() {
        let layout = ChartLayout::compute(640.0, 480.0);
        let viewport = viewport();
        let x = layout.plot.left + 100.0;
        let y = layout.plot.top + 100.0;
        let mut normal_back = marker(SeriesMarkerShape::Square);
        normal_back.series_z_order = 0;
        normal_back.collection_index = 0;
        normal_back.x = x as f32;
        normal_back.glyph_y = y as f32;
        let mut same_series_back = normal_back.clone();
        same_series_back.collection_index = 1;
        same_series_back.marker_id = Some("same-series-back".to_owned());
        let mut same_series_front = normal_back.clone();
        same_series_front.collection_index = 3;
        same_series_front.marker_id = Some("same-series-front".to_owned());
        let mut normal_front = normal_back.clone();
        normal_front.series_z_order = 1;
        normal_front.marker_id = Some("normal-front".to_owned());
        let mut above = normal_back.clone();
        above.z_order = SeriesMarkerZOrder::AboveSeries;
        above.marker_id = Some("above".to_owned());
        let mut top = normal_back.clone();
        top.z_order = SeriesMarkerZOrder::Top;
        top.marker_id = Some("top".to_owned());
        let layer = RenderLayer {
            series_markers: vec![
                top,
                normal_front,
                above,
                same_series_front,
                same_series_back,
                normal_back,
            ],
            ..RenderLayer::default()
        };
        let candidates = SceneSeriesMarkerHitTestCandidates::new(&layer, 0.0).unwrap();
        let ctx = pane_context(&viewport, &layout, x, y);
        let hits = candidates.hit_test_all(&ctx);
        let ids = hits
            .iter()
            .map(|(_, hit)| match &hit.kind {
                HitKind::SeriesMarker { marker_id, .. } => marker_id.as_deref().unwrap(),
                _ => panic!("unexpected hit kind"),
            })
            .collect::<Vec<_>>();
        assert_eq!(
            ids,
            vec![
                "top",
                "above",
                "normal-front",
                "same-series-front",
                "same-series-back",
                "entry-7"
            ]
        );
        let nearest = candidates.hit_test(&ctx).unwrap();
        assert!(
            matches!(nearest.hit.kind, HitKind::SeriesMarker { marker_id: Some(ref id), .. } if id == "top")
        );
    }

    #[test]
    fn combined_scene_selection_routes_marker_hits_and_preserves_identity() {
        let layout = ChartLayout::compute(640.0, 480.0);
        let viewport = viewport();
        let x = layout.plot.left + 100.0;
        let y = layout.plot.top + 100.0;
        let mut rendered = marker(SeriesMarkerShape::Circle);
        rendered.x = x as f32;
        rendered.glyph_y = y as f32;
        rendered.collection_index = 12;
        rendered.logical_index = 44;
        rendered.marker_id = Some("combined-marker".to_owned());
        rendered.z_order = SeriesMarkerZOrder::Top;
        let layer = RenderLayer {
            series_markers: vec![rendered],
            ..RenderLayer::default()
        };

        let candidates = SceneHitTestCandidates::new(&layer, 0.0).unwrap();
        let context = pane_context(&viewport, &layout, x, y);
        assert_eq!(candidates.len(), 1);
        assert!(!candidates.is_empty());
        let hit = candidates.hit_test(&context).unwrap();
        assert!(matches!(
            hit.kind,
            HitKind::SeriesMarker {
                marker_id: Some(ref id),
                collection_index: 12,
                logical_index: 44,
                ..
            } if id == "combined-marker"
        ));
        assert_eq!(candidates.hit_test_all(&context).len(), 1);
    }

    #[test]
    fn combined_scene_selection_arbitrates_marker_layers_against_series_hits() {
        let layout = ChartLayout::compute(640.0, 480.0);
        let viewport = viewport();
        let x = layout.plot.left + 100.0;
        let y = layout.plot.top + 100.0;
        let candle = CandleRender {
            index: 0,
            open_y: y as f32 - 5.0,
            high_y: y as f32 - 8.0,
            low_y: y as f32 + 8.0,
            close_y: y as f32 + 5.0,
            center_x: x as f32,
            body_width: 8.0,
            wick_width: 2.0,
            color: crate::rendering::RenderColor::GREEN,
            volume: 100.0,
        };

        for (z_order, series_z_order, expected_marker) in [
            (SeriesMarkerZOrder::Normal, 0, true),
            (SeriesMarkerZOrder::Normal, 1, false),
            (SeriesMarkerZOrder::AboveSeries, 1, true),
            (SeriesMarkerZOrder::Top, 1, true),
        ] {
            let mut rendered = marker(SeriesMarkerShape::Circle);
            rendered.x = x as f32;
            rendered.glyph_y = y as f32;
            rendered.z_order = z_order;
            rendered.series_z_order = 0;
            let layer = RenderLayer {
                series: vec![SeriesRenderLayer {
                    series_id: SeriesId::new(7),
                    pane_id: crate::pane::PaneId::PRIMARY,
                    price_scale_id: None,
                    z_order: series_z_order,
                    candles: vec![candle],
                }],
                series_markers: vec![rendered],
                ..RenderLayer::default()
            };
            let candidates = SceneHitTestCandidates::new(&layer, 0.0).unwrap();
            let context = pane_context(&viewport, &layout, x, y);
            let hit = candidates.hit_test(&context).unwrap();
            assert_eq!(
                matches!(hit.kind, HitKind::SeriesMarker { .. }),
                expected_marker,
                "unexpected arbitration for marker layer {z_order:?}"
            );
            let all = candidates.hit_test_all(&context);
            assert_eq!(all.len(), 2);
            assert_eq!(
                matches!(all[0].kind, HitKind::SeriesMarker { .. }),
                expected_marker
            );
        }
    }

    #[test]
    fn combined_scene_selection_rejects_invalid_tolerance() {
        let layer = RenderLayer::default();
        assert!(SceneHitTestCandidates::new(&layer, f64::NAN).is_none());
        assert!(SceneHitTestCandidates::new(&layer, -1.0).is_none());
        let candidates = SceneHitTestCandidates::new(&layer, 0.0).unwrap();
        assert!(candidates.is_empty());
        assert_eq!(candidates.len(), 0);
    }

    #[test]
    fn scene_candidates_preserve_marker_identity_and_skip_invalid_entries() {
        let mut good = marker(SeriesMarkerShape::Circle);
        good.collection_index = 8;
        good.logical_index = 42;
        let mut bad = marker(SeriesMarkerShape::Circle);
        bad.shape_size = f32::NAN;
        let layer = RenderLayer {
            series_markers: vec![good, bad],
            ..RenderLayer::default()
        };
        assert!(SceneSeriesMarkerHitTestCandidates::new(&layer, f64::NAN).is_none());
        assert!(SceneSeriesMarkerHitTestCandidates::new(&layer, -1.0).is_none());
        let candidates = SceneSeriesMarkerHitTestCandidates::new(&layer, 1.0).unwrap();
        assert_eq!(candidates.len(), 1);
        let layout = ChartLayout::compute(640.0, 480.0);
        let viewport = viewport();
        let ctx = pane_context(&viewport, &layout, 100.0, 60.0);
        let hit = candidates.hit_test(&ctx).unwrap().hit;
        match hit.kind {
            HitKind::SeriesMarker {
                series_id,
                marker_id,
                collection_index,
                timestamp_ms,
                logical_index,
            } => {
                assert_eq!(series_id, SeriesId::new(7));
                assert_eq!(marker_id.as_deref(), Some("entry-7"));
                assert_eq!(collection_index, 8);
                assert_eq!(timestamp_ms, 1_700_000_000_000);
                assert_eq!(logical_index, 42);
            }
            _ => panic!("expected series marker hit"),
        }
        assert_eq!(hit.data_point.index, 42.0);
        assert_eq!(hit.data_point.price, 42.5);
    }

    #[test]
    fn one_pixel_arrow_shaft_is_clipped_to_the_pane_before_hit_testing() {
        let pane = Rect::new(0.0, 0.0, 10.0, 10.0);
        let clipped = clip_segment_to_rect(
            ScreenPoint { x: 5.0, y: -5.0 },
            ScreenPoint { x: 5.0, y: 15.0 },
            pane,
        )
        .unwrap();
        assert_eq!(clipped.0, ScreenPoint { x: 5.0, y: 0.0 });
        assert_eq!(clipped.1, ScreenPoint { x: 5.0, y: 10.0 });

        assert!(
            clip_segment_to_rect(
                ScreenPoint { x: -5.0, y: -5.0 },
                ScreenPoint { x: -5.0, y: 15.0 },
                pane,
            )
            .is_none()
        );
    }

    #[test]
    fn clipped_circle_and_arrow_head_use_visible_pane_geometry() {
        let clip = Rect::new(0.0, 0.0, 10.0, 10.0);
        let (circle_distance, circle_point) =
            clipped_circle_distance(-2.0, 5.0, 4.0, 0.1, 0.5, clip).unwrap();
        assert!(circle_point.x >= clip.left && circle_point.x <= clip.right);
        assert!(circle_point.y >= clip.top && circle_point.y <= clip.bottom);
        assert!((circle_distance - 1.039).abs() < 0.01);

        let triangle = [
            ScreenPoint { x: -5.0, y: 5.0 },
            ScreenPoint { x: 5.0, y: 0.0 },
            ScreenPoint { x: 5.0, y: 10.0 },
        ];
        let (clipped, clipped_len) = clip_triangle_to_rect(&triangle, clip);
        assert!(clipped_len >= 3);
        assert!(clipped[..clipped_len].iter().all(|point| {
            point.x >= clip.left
                && point.x <= clip.right
                && point.y >= clip.top
                && point.y <= clip.bottom
        }));
        let (inside_distance, _) = polygon_distance(&clipped[..clipped_len], 0.1, 5.0);
        assert_eq!(inside_distance, 0.0);
        let (outside_distance, closest) = polygon_distance(&clipped[..clipped_len], -1.0, 5.0);
        assert!((outside_distance - 1.0).abs() < 1e-9);
        assert_eq!(closest.x, 0.0);
    }
}
