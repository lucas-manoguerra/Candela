//! Geometric hit testing for chart render objects.

use super::r#trait::HitTestable;
use super::{HitKind, HitResult, HitSeriesId};
use super::{HitTestContext, PaneHitTestContext, PaneHitTestObject};
use crate::coordinates::{DataPoint, ScreenPoint};
use crate::layout::Rect;
use crate::rendering::{CandleRender, HistogramBarRender};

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
