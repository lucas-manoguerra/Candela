//! Framework-neutral controller that applies chart interaction events to model state.

use super::options::InteractionOptions;
use super::{
    AxisDoubleClickEvent, AxisPointerDownEvent, InteractionEvent, InteractionResult, PointerButton,
    PointerDownEvent, PointerDragEvent, PointerMoveEvent, PointerUpEvent, ScaleAxis, ScrollEvent,
};
use crate::chart_model::ChartModel;
use crate::horizontal_viewport::DEFAULT_BAR_SPACING;
use crate::pane::PaneId;
use crate::price_scale::PriceScaleSide;

#[derive(Debug, Clone, Copy)]
enum GestureState {
    Idle,
    Pan {
        button: PointerButton,
        pane_id: PaneId,
        anchor_offset_x: f64,
        anchor_offset_y: f64,
        anchor_zoom_y: f64,
        pane_height: f64,
        anchor_scale_locked: bool,
        anchor_scale_inverted: bool,
        anchor_pointer_x: f64,
        anchor_pointer_y: f64,
    },
    Zoom {
        button: PointerButton,
        pane_id: PaneId,
        pane_top: f64,
        pane_height: f64,
        anchor_scale_locked: bool,
        anchor_zoom_x: f64,
        anchor_zoom_y: f64,
        anchor_offset_x: f64,
        anchor_offset_y: f64,
        anchor_pointer_x: f64,
        anchor_pointer_y: f64,
    },
    AxisScale {
        button: PointerButton,
        axis: ScaleAxis,
        anchor_zoom_x: f64,
        anchor_zoom_y: f64,
        anchor_offset_x: f64,
        anchor_offset_y: f64,
        anchor_pointer_x: f64,
        anchor_pointer_y: f64,
    },
}

/// Applies framework-neutral pointer, wheel, and axis events to chart model state.
#[allow(missing_docs)]
pub struct InteractionController {
    state: GestureState,
    screen_width: f64,
    screen_height: f64,
    options: InteractionOptions,
}

impl InteractionController {
    /// Creates an interaction controller with the supplied gesture policies.
    pub fn new(screen_width: f64, screen_height: f64) -> Self {
        Self::with_options(screen_width, screen_height, InteractionOptions::default())
    }

    /// Creates a controller with explicit gesture and navigation policies.
    pub fn with_options(
        screen_width: f64,
        screen_height: f64,
        options: InteractionOptions,
    ) -> Self {
        Self {
            state: GestureState::Idle,
            screen_width: valid_dimension(screen_width),
            screen_height: valid_dimension(screen_height),
            options,
        }
    }

    /// Returns the gesture and navigation policies used by this controller.
    pub fn options(&self) -> InteractionOptions {
        self.options
    }

    /// Replaces the gesture and navigation policies.
    pub fn set_options(&mut self, options: InteractionOptions) {
        if self.options != options {
            self.options = options;
            self.state = GestureState::Idle;
        }
    }

    /// Updates the chart dimensions and cancels any gesture tied to the previous layout.
    pub fn set_screen_size(&mut self, width: f64, height: f64) {
        let width = valid_dimension(width);
        let height = valid_dimension(height);
        if width != self.screen_width || height != self.screen_height {
            self.state = GestureState::Idle;
        }
        self.screen_width = width;
        self.screen_height = height;
    }

    /// Returns whether the controller is tracking an active pointer gesture.
    pub fn is_gesture_active(&self) -> bool {
        !matches!(self.state, GestureState::Idle)
    }

    /// Applies an input event to the chart model and returns the resulting interaction effects.
    pub fn on_event(
        &mut self,
        viewport: &mut ChartModel,
        candle_count: usize,
        event: &InteractionEvent,
    ) -> InteractionResult {
        self.on_event_in_pane(viewport, candle_count, event, PaneId::PRIMARY)
    }

    /// Applies an input event associated with a pane.
    ///
    /// Pointer gestures capture the pane supplied on pointer-down, so subsequent drag
    /// events continue to affect that pane even if the pointer crosses another pane.
    /// This compatibility helper assumes a zero pane top; use with_geometry for
    /// secondary-pane zoom so the vertical anchor uses the actual pane rectangle.
    /// The legacy on_event entry point continues to target the primary pane.
    pub fn on_event_in_pane(
        &mut self,
        viewport: &mut ChartModel,
        candle_count: usize,
        event: &InteractionEvent,
        pane_id: PaneId,
    ) -> InteractionResult {
        self.on_event_in_pane_with_height(
            viewport,
            candle_count,
            event,
            pane_id,
            self.screen_height,
        )
    }

    /// Applies an input event associated with a pane using that pane's plot height in pixels.
    ///
    /// The height is captured on pointer-down and used for the full vertical-pan gesture,
    /// so each pane's drag displacement is normalized against its own plot rectangle.
    /// This compatibility helper assumes a zero pane top; use with_geometry for
    /// secondary-pane secondary-drag or plot-wheel zoom to provide the actual rectangle.
    /// Non-finite or non-positive pane heights prevent a pan gesture from starting.
    pub fn on_event_in_pane_with_height(
        &mut self,
        viewport: &mut ChartModel,
        candle_count: usize,
        event: &InteractionEvent,
        pane_id: PaneId,
        pane_height: f64,
    ) -> InteractionResult {
        self.on_event_in_pane_with_geometry(
            viewport,
            candle_count,
            event,
            pane_id,
            0.0,
            pane_height,
        )
    }

    /// Applies an input event using the active pane's screen-space plot rectangle.
    ///
    /// Secondary-button zoom captures this rectangle on pointer-down so its vertical
    /// anchor remains pane-local even when the pointer later crosses another pane.
    /// Unqualified plot-wheel zoom uses the same rectangle for its vertical anchor.
    /// Horizontal zoom continues to affect the chart-wide shared time scale.
    pub fn on_event_in_pane_with_geometry(
        &mut self,
        viewport: &mut ChartModel,
        candle_count: usize,
        event: &InteractionEvent,
        pane_id: PaneId,
        pane_top: f64,
        pane_height: f64,
    ) -> InteractionResult {
        let pane_height = valid_dimension(pane_height);
        if matches!(event, InteractionEvent::PointerDown(_))
            && (!pane_top.is_finite()
                || pane_height <= 0.0
                || !(pane_top + pane_height).is_finite())
        {
            return InteractionResult::default();
        }
        let pane_top_is_valid = pane_top.is_finite();
        let pane_top = if pane_top_is_valid { pane_top } else { 0.0 };
        let pane_height = if pane_top_is_valid { pane_height } else { 0.0 };
        match event {
            InteractionEvent::PointerMove(ev) => self.on_pointer_move(ev),
            InteractionEvent::PointerDown(ev) => {
                self.on_pointer_down(viewport, ev, pane_id, pane_top, pane_height)
            }
            InteractionEvent::AxisPointerDown(ev) => self.on_axis_pointer_down(viewport, ev),
            InteractionEvent::AxisDoubleClick(ev) => {
                self.on_axis_double_click(viewport, candle_count, ev, pane_id)
            }
            InteractionEvent::PointerUp(ev) => self.on_pointer_up(ev),
            InteractionEvent::PointerDrag(ev) => self.on_pointer_drag(viewport, candle_count, ev),
            InteractionEvent::Scroll(ev) => {
                self.on_scroll(viewport, candle_count, ev, pane_id, pane_top, pane_height)
            }
        }
    }

    fn on_pointer_move(&self, ev: &PointerMoveEvent) -> InteractionResult {
        InteractionResult {
            viewport_changed: false,
            crosshair_changed: true,
            crosshair_pos: Some((ev.x, ev.y)),
        }
    }

    fn on_pointer_down(
        &mut self,
        viewport: &ChartModel,
        ev: &PointerDownEvent,
        pane_id: PaneId,
        pane_top: f64,
        pane_height: f64,
    ) -> InteractionResult {
        if !ev.x.is_finite() || !ev.y.is_finite() {
            return InteractionResult::default();
        }

        match ev.button {
            PointerButton::Primary if self.options.scroll.primary_mouse_drag => {
                if pane_height <= 0.0 {
                    return InteractionResult::default();
                }
                let Some(scale) = viewport.pane_vertical_viewport(pane_id, PriceScaleSide::Right)
                else {
                    return InteractionResult::default();
                };
                self.state = GestureState::Pan {
                    button: ev.button,
                    pane_id,
                    anchor_offset_x: viewport.right_offset(),
                    anchor_offset_y: scale.offset(),
                    anchor_zoom_y: scale.zoom(),
                    pane_height,
                    anchor_scale_locked: scale.is_locked(),
                    anchor_scale_inverted: scale.is_inverted(),
                    anchor_pointer_x: ev.x,
                    anchor_pointer_y: ev.y,
                };
            }
            PointerButton::Secondary if self.options.scale.secondary_mouse_drag => {
                let pane_bottom = pane_top + pane_height;
                if pane_height <= 0.0
                    || !pane_bottom.is_finite()
                    || ev.y < pane_top
                    || ev.y > pane_bottom
                {
                    return InteractionResult::default();
                }
                let Some(scale) = viewport.pane_vertical_viewport(pane_id, PriceScaleSide::Right)
                else {
                    return InteractionResult::default();
                };
                self.state = GestureState::Zoom {
                    button: ev.button,
                    pane_id,
                    pane_top,
                    pane_height,
                    anchor_scale_locked: scale.is_locked(),
                    anchor_zoom_x: viewport.zoom_x(),
                    anchor_zoom_y: scale.zoom(),
                    anchor_offset_x: viewport.right_offset(),
                    anchor_offset_y: scale.offset(),
                    anchor_pointer_x: ev.x,
                    anchor_pointer_y: ev.y,
                };
            }
            PointerButton::Primary
            | PointerButton::Secondary
            | PointerButton::Middle
            | PointerButton::Other(_) => {
                return InteractionResult::default();
            }
        }

        InteractionResult::default()
    }

    fn on_axis_pointer_down(
        &mut self,
        viewport: &ChartModel,
        ev: &AxisPointerDownEvent,
    ) -> InteractionResult {
        if !ev.x.is_finite() || !ev.y.is_finite() {
            return InteractionResult::default();
        }

        let enabled = match ev.axis {
            ScaleAxis::Time => self.options.scale.axis_pressed_mouse_move.time,
            ScaleAxis::Price | ScaleAxis::PriceForSeries(_) => {
                let locked = ev.axis.target_series().map_or_else(
                    || viewport.price_scale_locked(),
                    |series_id| viewport.vertical_viewport_for_series(series_id).is_locked(),
                );
                self.options.scale.axis_pressed_mouse_move.price && !locked
            }
        };
        if !enabled {
            return InteractionResult::default();
        }

        self.state = GestureState::AxisScale {
            button: PointerButton::Primary,
            axis: ev.axis,
            anchor_zoom_x: viewport.zoom_x(),
            anchor_zoom_y: viewport.zoom_y(),
            anchor_offset_x: viewport.right_offset(),
            anchor_offset_y: viewport.offset_y(),
            anchor_pointer_x: ev.x,
            anchor_pointer_y: ev.y,
        };
        InteractionResult::default()
    }

    fn on_axis_double_click(
        &self,
        viewport: &mut ChartModel,
        candle_count: usize,
        ev: &AxisDoubleClickEvent,
        pane_id: PaneId,
    ) -> InteractionResult {
        let enabled = match ev.axis {
            ScaleAxis::Time => self.options.scale.axis_double_click_reset.time,
            ScaleAxis::Price | ScaleAxis::PriceForSeries(_) => {
                self.options.scale.axis_double_click_reset.price
            }
        };
        if !enabled
            || self.screen_width <= 0.0
            || self.screen_height <= 0.0
            || match ev.axis {
                ScaleAxis::Time => false,
                ScaleAxis::Price => viewport
                    .pane_vertical_viewport(pane_id, PriceScaleSide::Right)
                    .is_none_or(|scale| scale.is_locked()),
                ScaleAxis::PriceForSeries(series_id) => {
                    viewport.vertical_viewport_for_series(series_id).is_locked()
                }
            }
        {
            return InteractionResult::default();
        }

        let mut next = viewport.clone();
        match ev.axis {
            ScaleAxis::Time => {
                next.fit_content(candle_count, self.screen_width);
            }
            ScaleAxis::Price => {
                let Some(scale) = next.pane_vertical_viewport_mut(pane_id, PriceScaleSide::Right)
                else {
                    return InteractionResult::default();
                };
                scale.set_auto_scale(true);
                let (top_margin, bottom_margin) = scale.margins();
                let _ = scale.set_margins(top_margin, bottom_margin);
            }
            ScaleAxis::PriceForSeries(series_id) => {
                next.set_series_price_scale_auto(series_id, true);
            }
        }

        let changed = next != *viewport;
        if changed {
            *viewport = next;
        }
        InteractionResult {
            viewport_changed: changed,
            crosshair_changed: false,
            crosshair_pos: None,
        }
    }

    fn on_pointer_up(&mut self, ev: &PointerUpEvent) -> InteractionResult {
        let active_button = match self.state {
            GestureState::Idle => None,
            GestureState::Pan { button, .. }
            | GestureState::Zoom { button, .. }
            | GestureState::AxisScale { button, .. } => Some(button),
        };

        if active_button == Some(ev.button) {
            self.state = GestureState::Idle;
        }
        InteractionResult::default()
    }

    fn on_pointer_drag(
        &mut self,
        viewport: &mut ChartModel,
        candle_count: usize,
        ev: &PointerDragEvent,
    ) -> InteractionResult {
        if !ev.x.is_finite() || !ev.y.is_finite() {
            return InteractionResult::default();
        }

        match self.state {
            GestureState::Idle => InteractionResult::default(),
            GestureState::Pan {
                pane_id,
                anchor_offset_x,
                anchor_offset_y,
                anchor_zoom_y,
                pane_height,
                anchor_scale_locked,
                anchor_scale_inverted,
                anchor_pointer_x,
                anchor_pointer_y,
                ..
            } => {
                if self.screen_width <= 0.0 || pane_height <= 0.0 {
                    return InteractionResult::default();
                }

                let mut next = viewport.clone();
                let spacing = next.candle_spacing();
                if spacing <= 0.0 || !spacing.is_finite() || anchor_zoom_y <= 0.0 {
                    return InteractionResult::default();
                }

                let delta_x = ev.x - anchor_pointer_x;
                let delta_y = ev.y - anchor_pointer_y;
                let vertical_direction = if self.options.scroll.invert_vertical_pan {
                    1.0
                } else {
                    -1.0
                };
                let scale_direction = if anchor_scale_inverted { -1.0 } else { 1.0 };
                next.set_right_offset(anchor_offset_x - delta_x / spacing);
                if !anchor_scale_locked && delta_y != 0.0 {
                    let Some(scale) =
                        next.pane_vertical_viewport_mut(pane_id, PriceScaleSide::Right)
                    else {
                        return InteractionResult::default();
                    };
                    scale.set_auto_scale(false);
                    scale.set_offset(
                        anchor_offset_y
                            + vertical_direction * scale_direction * delta_y
                                / (pane_height * anchor_zoom_y),
                    );
                }
                next.clamp_pan_to_candles(candle_count.checked_sub(1), self.screen_width);

                let changed = next != *viewport;
                if changed {
                    *viewport = next;
                }

                InteractionResult {
                    viewport_changed: changed,
                    crosshair_changed: true,
                    crosshair_pos: Some((ev.x, ev.y)),
                }
            }
            GestureState::Zoom {
                pane_id,
                pane_top,
                pane_height,
                anchor_scale_locked,
                anchor_zoom_x,
                anchor_zoom_y,
                anchor_offset_x,
                anchor_offset_y,
                anchor_pointer_x,
                anchor_pointer_y,
                ..
            } => {
                if self.screen_width <= 0.0
                    || pane_height <= 0.0
                    || anchor_zoom_x <= 0.0
                    || anchor_zoom_y <= 0.0
                {
                    return InteractionResult::default();
                }

                let step = viewport.zoom_step();
                let base = 1.0 + step;
                if !base.is_finite() || base <= 0.0 {
                    return InteractionResult::default();
                }

                let delta_y = ev.y - anchor_pointer_y;
                let factor = base.powf(-delta_y / 40.0);
                if !factor.is_finite() || factor <= 0.0 {
                    return InteractionResult::default();
                }

                let mut next = viewport.clone();
                next.set_zoom_x(anchor_zoom_x);
                next.set_right_offset(anchor_offset_x);
                next.horizontal_viewport_mut().zoom_to_at(
                    anchor_zoom_x * DEFAULT_BAR_SPACING * factor,
                    anchor_pointer_x,
                    candle_count.checked_sub(1),
                    self.screen_width,
                );

                let Some(scale) = next.pane_vertical_viewport_mut(pane_id, PriceScaleSide::Right)
                else {
                    return InteractionResult::default();
                };
                if !anchor_scale_locked && !scale.is_locked() {
                    scale.set_zoom_preserving_auto_scale(anchor_zoom_y);
                    scale.set_offset_preserving_auto_scale(anchor_offset_y);
                    if delta_y != 0.0 {
                        scale.set_auto_scale(false);
                        scale.zoom_to_at(
                            anchor_zoom_y * factor,
                            ((anchor_pointer_y - pane_top) / pane_height).clamp(0.0, 1.0),
                        );
                    }
                }

                next.clamp_zoom_to_candles(candle_count, self.screen_width);
                next.clamp_pan_to_candles(candle_count.checked_sub(1), self.screen_width);
                let changed = next != *viewport;
                if changed {
                    *viewport = next;
                }

                InteractionResult {
                    viewport_changed: changed,
                    crosshair_changed: true,
                    crosshair_pos: Some((ev.x, ev.y)),
                }
            }
            GestureState::AxisScale {
                axis,
                anchor_zoom_x,
                anchor_zoom_y,
                anchor_offset_x,
                anchor_offset_y,
                anchor_pointer_x,
                anchor_pointer_y,
                ..
            } => {
                if self.screen_width <= 0.0
                    || self.screen_height <= 0.0
                    || anchor_zoom_x <= 0.0
                    || anchor_zoom_y <= 0.0
                {
                    return InteractionResult::default();
                }

                if let ScaleAxis::PriceForSeries(series_id) = axis {
                    let direction = if anchor_pointer_x < 0.0 { -1.0 } else { 1.0 };
                    let delta = (ev.x - anchor_pointer_x) * direction;
                    let base = 1.0 + viewport.zoom_step();
                    let factor = base.powf(-delta / 40.0);
                    if !base.is_finite() || base <= 0.0 || !factor.is_finite() || factor <= 0.0 {
                        return InteractionResult::default();
                    }
                    let scale = viewport.vertical_viewport_for_series_mut(series_id);
                    if scale.is_locked() {
                        return InteractionResult::default();
                    }
                    scale.set_auto_scale(false);
                    let changed = scale.zoom_to_at(
                        anchor_zoom_y * factor,
                        anchor_pointer_y / self.screen_height,
                    );
                    return InteractionResult {
                        viewport_changed: changed,
                        crosshair_changed: true,
                        crosshair_pos: Some((ev.x, ev.y)),
                    };
                }

                let (delta, center_x, center_y) = match axis {
                    ScaleAxis::Time => (
                        ev.y - anchor_pointer_y,
                        anchor_pointer_x / self.screen_width,
                        0.5,
                    ),
                    ScaleAxis::Price => {
                        let direction = if anchor_pointer_x < 0.0 { -1.0 } else { 1.0 };
                        (
                            (ev.x - anchor_pointer_x) * direction,
                            0.5,
                            anchor_pointer_y / self.screen_height,
                        )
                    }
                    ScaleAxis::PriceForSeries(_) => unreachable!(),
                };
                let base = 1.0 + viewport.zoom_step();
                let factor = base.powf(-delta / 40.0);
                if !base.is_finite() || base <= 0.0 || !factor.is_finite() || factor <= 0.0 {
                    return InteractionResult::default();
                }

                let mut next = viewport.clone();
                if matches!(axis, ScaleAxis::Price) {
                    if next.price_scale_locked() {
                        return InteractionResult::default();
                    }
                    next.set_price_scale_auto(false);
                }

                let (zoom_x, zoom_y) = match axis {
                    ScaleAxis::Time => (anchor_zoom_x * factor, anchor_zoom_y),
                    ScaleAxis::Price => (anchor_zoom_x, anchor_zoom_y * factor),
                    ScaleAxis::PriceForSeries(_) => unreachable!(),
                };

                next.set_zoom(anchor_zoom_x, anchor_zoom_y);
                next.set_right_offset(anchor_offset_x);
                next.set_offset_y(anchor_offset_y);
                next.zoom_to_at_normalized(
                    zoom_x,
                    zoom_y,
                    center_x,
                    center_y,
                    self.screen_width,
                    self.screen_height,
                    candle_count.checked_sub(1),
                );

                if matches!(axis, ScaleAxis::Time) {
                    next.clamp_zoom_to_candles(candle_count, self.screen_width);
                    next.clamp_pan_to_candles(candle_count.checked_sub(1), self.screen_width);
                }

                let changed = next != *viewport;
                if changed {
                    *viewport = next;
                }
                InteractionResult {
                    viewport_changed: changed,
                    crosshair_changed: true,
                    crosshair_pos: Some((ev.x, ev.y)),
                }
            }
        }
    }

    fn on_scroll(
        &mut self,
        viewport: &mut ChartModel,
        candle_count: usize,
        ev: &ScrollEvent,
        pane_id: PaneId,
        pane_top: f64,
        pane_height: f64,
    ) -> InteractionResult {
        if !ev.delta_x.is_finite()
            || !ev.delta_y.is_finite()
            || !ev.x.is_finite()
            || !ev.y.is_finite()
            || self.screen_width <= 0.0
            || self.screen_height <= 0.0
        {
            return InteractionResult::default();
        }

        if let Some(axis) = ev.axis {
            if !self.options.scale.vertical_mouse_wheel || ev.delta_y == 0.0 {
                return InteractionResult::default();
            }
            let base = 1.0 + viewport.zoom_step();
            let factor = base.powf(ev.delta_y / 40.0);
            if !base.is_finite() || base <= 0.0 || !factor.is_finite() || factor <= 0.0 {
                return InteractionResult::default();
            }

            if let ScaleAxis::PriceForSeries(series_id) = axis {
                let scale = viewport.vertical_viewport_for_series_mut(series_id);
                if scale.is_locked() {
                    scale.set_locked(false);
                }
                scale.set_auto_scale(false);
                let changed = scale.zoom_to_at(scale.zoom() * factor, ev.y / self.screen_height);
                return InteractionResult {
                    viewport_changed: changed,
                    crosshair_changed: true,
                    crosshair_pos: Some((ev.x, ev.y)),
                };
            }

            let mut next = viewport.clone();
            match axis {
                ScaleAxis::Time => {
                    next.zoom_to_at_normalized(
                        next.zoom_x() * factor,
                        next.zoom_y(),
                        ev.x / self.screen_width,
                        0.5,
                        self.screen_width,
                        self.screen_height,
                        candle_count.checked_sub(1),
                    );
                    next.clamp_zoom_to_candles(candle_count, self.screen_width);
                    next.clamp_pan_to_candles(candle_count.checked_sub(1), self.screen_width);
                }
                ScaleAxis::Price => {
                    if next.price_scale_locked() {
                        next.set_price_scale_locked(false);
                    }
                    next.set_price_scale_auto(false);
                    next.zoom_to_at_normalized(
                        next.zoom_x(),
                        next.zoom_y() * factor,
                        0.5,
                        ev.y / self.screen_height,
                        self.screen_width,
                        self.screen_height,
                        candle_count.checked_sub(1),
                    );
                }
                ScaleAxis::PriceForSeries(_) => unreachable!(),
            }

            let changed = next != *viewport;
            if changed {
                *viewport = next;
            }
            return InteractionResult {
                viewport_changed: changed,
                crosshair_changed: true,
                crosshair_pos: Some((ev.x, ev.y)),
            };
        }

        let horizontal_delta = if self.options.scroll.horizontal_mouse_wheel {
            ev.delta_x
        } else {
            0.0
        };
        let vertical_delta = if self.options.scale.vertical_mouse_wheel {
            ev.delta_y
        } else {
            0.0
        };
        if horizontal_delta == 0.0 && vertical_delta == 0.0 {
            return InteractionResult::default();
        }

        let mut next = viewport.clone();

        if vertical_delta != 0.0 {
            let base = 1.0 + viewport.zoom_step();
            if base.is_finite() && base > 0.0 {
                let factor = base.powf(vertical_delta / 100.0);
                if factor.is_finite() && factor > 0.0 {
                    let next_zoom_x = next.zoom_x() * factor;
                    next.horizontal_viewport_mut().zoom_to_at(
                        next_zoom_x * DEFAULT_BAR_SPACING,
                        ev.x,
                        candle_count.checked_sub(1),
                        self.screen_width,
                    );
                    let local_y = (pane_height > 0.0 && (pane_top + pane_height).is_finite())
                        .then(|| ((ev.y - pane_top) / pane_height).clamp(0.0, 1.0));
                    if let Some((scale, local_y)) = local_y
                        .and_then(|local_y| {
                            next.pane_vertical_viewport_mut(pane_id, PriceScaleSide::Right)
                                .map(|scale| (scale, local_y))
                        })
                        .filter(|(scale, _)| !scale.is_locked())
                    {
                        scale.zoom_to_at(scale.zoom() * factor, local_y);
                    }
                }
            }
        }
        if horizontal_delta != 0.0 {
            next.pan_by_chart_pixels(-horizontal_delta, 0.0, self.screen_height);
        }

        next.clamp_zoom_to_candles(candle_count, self.screen_width);
        next.clamp_pan_to_candles(candle_count.checked_sub(1), self.screen_width);

        let changed = next != *viewport;
        if changed {
            *viewport = next;
        }

        InteractionResult {
            viewport_changed: changed,
            crosshair_changed: true,
            crosshair_pos: Some((ev.x, ev.y)),
        }
    }
}

fn valid_dimension(value: f64) -> f64 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}
#[cfg(test)]
mod native_parity_tests {
    use super::*;
    use crate::chart_model::ChartModel;

    fn pointer_down(button: PointerButton, x: f64, y: f64) -> InteractionEvent {
        InteractionEvent::PointerDown(PointerDownEvent {
            button,
            x,
            y,
            modifiers: Default::default(),
        })
    }

    fn pointer_drag(x: f64, y: f64) -> InteractionEvent {
        InteractionEvent::PointerDrag(PointerDragEvent { x, y })
    }

    fn plot_scroll(delta_x: f64, delta_y: f64, x: f64, y: f64) -> InteractionEvent {
        InteractionEvent::Scroll(ScrollEvent {
            delta_x,
            delta_y,
            axis: None,
            x,
            y,
            modifiers: Default::default(),
        })
    }

    #[test]
    fn secondary_drag_zoom_targets_the_captured_pane_and_shared_time_scale() {
        use crate::pane::PaneId;
        use crate::price_scale::PriceScaleSide;

        let secondary = PaneId::new(8_001);
        let other = PaneId::new(8_002);
        let mut model = ChartModel::new();
        model.add_pane(secondary, 1.0).unwrap();
        model.add_pane(other, 1.0).unwrap();

        let primary_before = *model.right_vertical_viewport();
        let other_before = *model
            .pane_vertical_viewport(other, PriceScaleSide::Right)
            .unwrap();
        let secondary_before = *model
            .pane_vertical_viewport(secondary, PriceScaleSide::Right)
            .unwrap();
        let anchor_value = secondary_before
            .coordinate_to_value(250.0, 200.0, 400.0)
            .unwrap();
        let mut controller = InteractionController::new(1_000.0, 600.0);

        controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &pointer_down(PointerButton::Secondary, 300.0, 250.0),
            secondary,
            200.0,
            200.0,
        );
        let result = controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &pointer_drag(300.0, 210.0),
            PaneId::PRIMARY,
            0.0,
            600.0,
        );

        assert!(result.viewport_changed);
        assert!(model.zoom_x() > 1.0);
        assert_eq!(*model.right_vertical_viewport(), primary_before);
        assert_eq!(
            model
                .pane_vertical_viewport(other, PriceScaleSide::Right)
                .unwrap(),
            &other_before
        );
        let secondary_after = model
            .pane_vertical_viewport(secondary, PriceScaleSide::Right)
            .unwrap();
        assert!(secondary_after.zoom() > secondary_before.zoom());
        let anchor_value_after = secondary_after
            .coordinate_to_value(250.0, 200.0, 400.0)
            .unwrap();
        assert!((anchor_value_after - anchor_value).abs() < 1e-9);

        let reset = controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &pointer_drag(300.0, 250.0),
            PaneId::PRIMARY,
            0.0,
            600.0,
        );
        assert!(reset.viewport_changed);
        assert!((model.zoom_x() - 1.0).abs() < 1e-9);
        assert!(
            (model
                .pane_vertical_viewport(secondary, PriceScaleSide::Right)
                .unwrap()
                .zoom()
                - secondary_before.zoom())
            .abs()
                < 1e-9
        );
    }

    #[test]
    fn secondary_drag_zoom_keeps_locked_pane_vertical_scale_unchanged() {
        use crate::pane::PaneId;
        use crate::price_scale::PriceScaleSide;

        let pane_id = PaneId::new(8_003);
        let mut model = ChartModel::new();
        model.add_pane(pane_id, 1.0).unwrap();
        model
            .pane_vertical_viewport_mut(pane_id, PriceScaleSide::Right)
            .unwrap()
            .set_locked(true);
        let before = *model
            .pane_vertical_viewport(pane_id, PriceScaleSide::Right)
            .unwrap();
        let mut controller = InteractionController::new(1_000.0, 600.0);

        controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &pointer_down(PointerButton::Secondary, 300.0, 300.0),
            pane_id,
            200.0,
            200.0,
        );
        let result = controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &pointer_drag(300.0, 260.0),
            pane_id,
            200.0,
            200.0,
        );

        assert!(result.viewport_changed);
        assert!(model.zoom_x() > 1.0);
        assert_eq!(
            model
                .pane_vertical_viewport(pane_id, PriceScaleSide::Right)
                .unwrap(),
            &before
        );
    }

    #[test]
    fn secondary_drag_zoom_rejects_invalid_or_unknown_pane_geometry() {
        use crate::pane::PaneId;

        let mut model = ChartModel::new();
        let mut controller = InteractionController::new(1_000.0, 600.0);
        controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &pointer_down(PointerButton::Secondary, 300.0, 300.0),
            PaneId::new(8_004),
            200.0,
            200.0,
        );
        assert!(!controller.is_gesture_active());

        controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &pointer_down(PointerButton::Secondary, 300.0, 300.0),
            PaneId::PRIMARY,
            0.0,
            600.0,
        );
        assert!(controller.is_gesture_active());
        controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &InteractionEvent::PointerUp(PointerUpEvent {
                button: PointerButton::Secondary,
            }),
            PaneId::PRIMARY,
            f64::NAN,
            600.0,
        );
        assert!(!controller.is_gesture_active());

        controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &pointer_down(PointerButton::Secondary, 300.0, 300.0),
            PaneId::PRIMARY,
            200.0,
            0.0,
        );
        assert!(!controller.is_gesture_active());
    }
    #[test]
    fn plot_wheel_zoom_targets_active_pane_and_shared_time_scale() {
        use crate::pane::PaneId;
        use crate::price_scale::PriceScaleSide;

        let secondary = PaneId::new(8_101);
        let other = PaneId::new(8_102);
        let mut model = ChartModel::new();
        model.add_pane(secondary, 1.0).unwrap();
        model.add_pane(other, 1.0).unwrap();

        let primary_before = *model.right_vertical_viewport();
        let other_before = *model
            .pane_vertical_viewport(other, PriceScaleSide::Right)
            .unwrap();
        let secondary_before = *model
            .pane_vertical_viewport(secondary, PriceScaleSide::Right)
            .unwrap();
        let anchor_value = secondary_before
            .coordinate_to_value(250.0, 200.0, 400.0)
            .unwrap();
        let logical_under_cursor = model
            .horizontal_viewport()
            .coordinate_to_logical(300.0, Some(99), 1_000.0)
            .unwrap();
        let mut controller = InteractionController::new(1_000.0, 600.0);
        let result = controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &plot_scroll(0.0, 100.0, 300.0, 250.0),
            secondary,
            200.0,
            200.0,
        );

        assert!(result.viewport_changed);
        assert!(model.zoom_x() > 1.0);
        assert!(
            (model
                .horizontal_viewport()
                .coordinate_to_logical(300.0, Some(99), 1_000.0)
                .unwrap()
                - logical_under_cursor)
                .abs()
                < 1e-9
        );
        assert_eq!(*model.right_vertical_viewport(), primary_before);
        assert_eq!(
            model
                .pane_vertical_viewport(other, PriceScaleSide::Right)
                .unwrap(),
            &other_before
        );
        let secondary_after = model
            .pane_vertical_viewport(secondary, PriceScaleSide::Right)
            .unwrap();
        assert!(secondary_after.zoom() > secondary_before.zoom());
        let anchor_value_after = secondary_after
            .coordinate_to_value(250.0, 200.0, 400.0)
            .unwrap();
        assert!((anchor_value_after - anchor_value).abs() < 1e-9);
    }

    #[test]
    fn plot_wheel_zoom_keeps_locked_pane_vertical_scale_unchanged() {
        use crate::pane::PaneId;
        use crate::price_scale::PriceScaleSide;

        let pane_id = PaneId::new(8_103);
        let mut model = ChartModel::new();
        model.add_pane(pane_id, 1.0).unwrap();
        model
            .pane_vertical_viewport_mut(pane_id, PriceScaleSide::Right)
            .unwrap()
            .set_locked(true);
        let before = *model
            .pane_vertical_viewport(pane_id, PriceScaleSide::Right)
            .unwrap();
        let mut controller = InteractionController::new(1_000.0, 600.0);
        let result = controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &plot_scroll(0.0, 100.0, 300.0, 300.0),
            pane_id,
            200.0,
            200.0,
        );

        assert!(result.viewport_changed);
        assert!(model.zoom_x() > 1.0);
        assert_eq!(
            model
                .pane_vertical_viewport(pane_id, PriceScaleSide::Right)
                .unwrap(),
            &before
        );
    }

    #[test]
    fn plot_wheel_zoom_skips_vertical_component_for_invalid_pane_geometry() {
        use crate::pane::PaneId;
        use crate::price_scale::PriceScaleSide;

        let pane_id = PaneId::new(8_104);
        let mut model = ChartModel::new();
        model.add_pane(pane_id, 1.0).unwrap();
        let before = *model
            .pane_vertical_viewport(pane_id, PriceScaleSide::Right)
            .unwrap();
        let mut controller = InteractionController::new(1_000.0, 600.0);
        let result = controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &plot_scroll(0.0, 100.0, 300.0, 250.0),
            pane_id,
            200.0,
            0.0,
        );

        assert!(result.viewport_changed);
        assert!(model.zoom_x() > 1.0);
        assert_eq!(
            model
                .pane_vertical_viewport(pane_id, PriceScaleSide::Right)
                .unwrap(),
            &before
        );
    }
    #[test]
    fn price_axis_double_click_auto_fits_only_the_active_pane() {
        use crate::pane::PaneId;
        use crate::price_scale::PriceScaleSide;

        let secondary = PaneId::new(8_201);
        let other = PaneId::new(8_202);
        let mut model = ChartModel::new();
        model.add_pane(secondary, 1.0).unwrap();
        model.add_pane(other, 1.0).unwrap();

        model.right_vertical_viewport_mut().set_auto_scale(false);
        model
            .right_vertical_viewport_mut()
            .set_zoom_preserving_auto_scale(2.5);
        model
            .right_vertical_viewport_mut()
            .set_offset_preserving_auto_scale(0.5);
        model
            .pane_vertical_viewport_mut(other, PriceScaleSide::Right)
            .unwrap()
            .set_auto_scale(false);
        model
            .pane_vertical_viewport_mut(other, PriceScaleSide::Right)
            .unwrap()
            .set_zoom_preserving_auto_scale(3.0);
        model
            .pane_vertical_viewport_mut(other, PriceScaleSide::Right)
            .unwrap()
            .set_offset_preserving_auto_scale(0.75);
        model
            .pane_vertical_viewport_mut(secondary, PriceScaleSide::Right)
            .unwrap()
            .set_auto_scale(false);
        model
            .pane_vertical_viewport_mut(secondary, PriceScaleSide::Right)
            .unwrap()
            .set_zoom_preserving_auto_scale(4.0);
        model
            .pane_vertical_viewport_mut(secondary, PriceScaleSide::Right)
            .unwrap()
            .set_offset_preserving_auto_scale(0.9);

        let primary_before = *model.right_vertical_viewport();
        let other_before = *model
            .pane_vertical_viewport(other, PriceScaleSide::Right)
            .unwrap();
        let zoom_x_before = model.zoom_x();
        let right_offset_before = model.right_offset();
        let mut controller = InteractionController::new(1_000.0, 600.0);
        let result = controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &InteractionEvent::AxisDoubleClick(AxisDoubleClickEvent {
                axis: ScaleAxis::Price,
            }),
            secondary,
            200.0,
            200.0,
        );

        assert!(result.viewport_changed);
        assert_eq!(*model.right_vertical_viewport(), primary_before);
        assert_eq!(
            model
                .pane_vertical_viewport(other, PriceScaleSide::Right)
                .unwrap(),
            &other_before
        );
        let fitted = model
            .pane_vertical_viewport(secondary, PriceScaleSide::Right)
            .unwrap();
        assert!(fitted.is_auto_scaled());
        assert!((fitted.zoom() - 0.9).abs() < f64::EPSILON);
        assert_eq!(fitted.offset(), 0.0);
        assert_eq!(model.zoom_x(), zoom_x_before);
        assert_eq!(model.right_offset(), right_offset_before);
    }

    #[test]
    fn price_axis_double_click_preserves_locked_and_unknown_pane_scales() {
        use crate::pane::PaneId;
        use crate::price_scale::PriceScaleSide;

        let pane_id = PaneId::new(8_203);
        let mut model = ChartModel::new();
        model.add_pane(pane_id, 1.0).unwrap();
        let scale = model
            .pane_vertical_viewport_mut(pane_id, PriceScaleSide::Right)
            .unwrap();
        scale.set_auto_scale(false);
        scale.set_zoom_preserving_auto_scale(2.5);
        scale.set_offset_preserving_auto_scale(0.5);
        scale.set_locked(true);
        let before = *model
            .pane_vertical_viewport(pane_id, PriceScaleSide::Right)
            .unwrap();
        let initial = model.clone();
        let mut controller = InteractionController::new(1_000.0, 600.0);

        let locked_result = controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &InteractionEvent::AxisDoubleClick(AxisDoubleClickEvent {
                axis: ScaleAxis::Price,
            }),
            pane_id,
            200.0,
            200.0,
        );
        assert!(!locked_result.viewport_changed);
        assert_eq!(
            model
                .pane_vertical_viewport(pane_id, PriceScaleSide::Right)
                .unwrap(),
            &before
        );

        let unknown_result = controller.on_event_in_pane_with_geometry(
            &mut model,
            100,
            &InteractionEvent::AxisDoubleClick(AxisDoubleClickEvent {
                axis: ScaleAxis::Price,
            }),
            PaneId::new(8_204),
            400.0,
            200.0,
        );
        assert!(!unknown_result.viewport_changed);
        assert_eq!(model, initial);
    }
    #[test]
    fn native_controller_pans_chart_model_from_pointer_gestures() {
        let mut model = ChartModel::new();
        let mut controller = InteractionController::new(1_000.0, 600.0);
        controller.on_event(
            &mut model,
            100,
            &InteractionEvent::PointerDown(PointerDownEvent {
                button: PointerButton::Primary,
                x: 100.0,
                y: 200.0,
                modifiers: Default::default(),
            }),
        );
        let result = controller.on_event(
            &mut model,
            100,
            &InteractionEvent::PointerDrag(PointerDragEvent { x: 150.0, y: 200.0 }),
        );
        assert!(result.viewport_changed);
        assert!(model.right_offset() < 0.0);
    }

    #[test]
    fn vertical_pan_uses_the_captured_pane_height_for_normalization() {
        use crate::pane::PaneId;

        let pane_id = PaneId::new(4_001);
        let mut model = ChartModel::new();
        model.add_pane(pane_id, 1.0).unwrap();
        let primary_before = *model.right_vertical_viewport();
        let mut controller = InteractionController::new(1_000.0, 600.0);

        controller.on_event_in_pane_with_height(
            &mut model,
            100,
            &InteractionEvent::PointerDown(PointerDownEvent {
                button: PointerButton::Primary,
                x: 100.0,
                y: 200.0,
                modifiers: Default::default(),
            }),
            pane_id,
            200.0,
        );

        // The drag is routed over the primary pane and supplies a different height;
        // the active gesture must keep the 200px height captured on pointer-down.
        let result = controller.on_event_in_pane_with_height(
            &mut model,
            100,
            &InteractionEvent::PointerDrag(PointerDragEvent { x: 100.0, y: 320.0 }),
            PaneId::PRIMARY,
            400.0,
        );

        assert!(result.viewport_changed);
        let secondary = model
            .pane_vertical_viewport(pane_id, PriceScaleSide::Right)
            .unwrap();
        assert!(!secondary.is_auto_scaled());
        assert!((secondary.offset() - 0.6).abs() < 1e-12);
        assert_eq!(model.right_vertical_viewport(), &primary_before);
    }

    #[test]
    fn legacy_pane_pan_uses_chart_height_for_single_pane_compatibility() {
        let mut model = ChartModel::new();
        let mut controller = InteractionController::new(1_000.0, 600.0);
        controller.on_event(
            &mut model,
            100,
            &InteractionEvent::PointerDown(PointerDownEvent {
                button: PointerButton::Primary,
                x: 100.0,
                y: 200.0,
                modifiers: Default::default(),
            }),
        );
        controller.on_event(
            &mut model,
            100,
            &InteractionEvent::PointerDrag(PointerDragEvent { x: 100.0, y: 320.0 }),
        );
        assert!((model.right_vertical_viewport().offset() - 0.2).abs() < 1e-12);
    }

    #[test]
    fn vertical_pan_rejects_unknown_pane_without_starting_a_gesture() {
        use crate::pane::PaneId;

        let mut model = ChartModel::new();
        let mut controller = InteractionController::new(1_000.0, 600.0);
        let result = controller.on_event_in_pane(
            &mut model,
            100,
            &InteractionEvent::PointerDown(PointerDownEvent {
                button: PointerButton::Primary,
                x: 100.0,
                y: 200.0,
                modifiers: Default::default(),
            }),
            PaneId::new(9_999),
        );

        assert!(!result.viewport_changed);
        assert!(!controller.is_gesture_active());
    }

    #[test]
    fn price_axis_events_target_the_viewport_assigned_to_the_series() {
        use crate::series::{CandlestickSeries, SeriesId};

        let left_id = SeriesId::new(701);
        let overlay_id = SeriesId::new(702);
        let overlay_scale = crate::price_scale::PriceScaleId::new(9702);
        let mut model = ChartModel::new();
        model.add_series(CandlestickSeries::new(left_id)).unwrap();
        model
            .add_series(CandlestickSeries::new(overlay_id))
            .unwrap();
        model
            .assign_series_to_default_scale(left_id, crate::price_scale::PriceScaleSide::Left)
            .unwrap();
        model
            .add_price_scale(crate::price_scale::PriceScale::new(overlay_scale))
            .unwrap();
        model
            .assign_series_to_scale(overlay_id, overlay_scale)
            .unwrap();

        let right_before = *model.right_vertical_viewport();
        let overlay_before = *model.overlay_vertical_viewport(overlay_scale).unwrap();
        let mut controller = InteractionController::new(1_000.0, 600.0);

        let result = controller.on_event(
            &mut model,
            100,
            &InteractionEvent::Scroll(ScrollEvent {
                delta_x: 0.0,
                delta_y: 100.0,
                axis: Some(ScaleAxis::PriceForSeries(left_id)),
                x: 10.0,
                y: 300.0,
                modifiers: Default::default(),
            }),
        );
        assert!(result.viewport_changed);
        assert_ne!(
            model.left_vertical_viewport().zoom(),
            crate::vertical_viewport::VerticalViewport::default().zoom(),
        );
        assert_eq!(model.right_vertical_viewport(), &right_before);
        assert_eq!(
            model.overlay_vertical_viewport(overlay_scale).unwrap(),
            &overlay_before
        );

        let result = controller.on_event(
            &mut model,
            100,
            &InteractionEvent::Scroll(ScrollEvent {
                delta_x: 0.0,
                delta_y: 100.0,
                axis: Some(ScaleAxis::PriceForSeries(overlay_id)),
                x: 990.0,
                y: 300.0,
                modifiers: Default::default(),
            }),
        );
        assert!(result.viewport_changed);
        assert_eq!(model.right_vertical_viewport(), &right_before);
        assert_ne!(
            model.overlay_vertical_viewport(overlay_scale).unwrap(),
            &overlay_before
        );
    }

    #[test]
    fn price_axis_drag_and_double_click_target_the_assigned_series_scale() {
        use crate::series::{CandlestickSeries, SeriesId};

        let left_id = SeriesId::new(711);
        let right_id = SeriesId::new(712);
        let mut model = ChartModel::new();
        model.add_series(CandlestickSeries::new(left_id)).unwrap();
        model.add_series(CandlestickSeries::new(right_id)).unwrap();
        model
            .assign_series_to_default_scale(left_id, crate::price_scale::PriceScaleSide::Left)
            .unwrap();
        let right_before = *model.right_vertical_viewport();
        let mut controller = InteractionController::new(1_000.0, 600.0);

        controller.on_event(
            &mut model,
            100,
            &InteractionEvent::AxisPointerDown(AxisPointerDownEvent {
                axis: ScaleAxis::PriceForSeries(left_id),
                x: 10.0,
                y: 300.0,
            }),
        );
        let result = controller.on_event(
            &mut model,
            100,
            &InteractionEvent::PointerDrag(PointerDragEvent { x: 50.0, y: 300.0 }),
        );
        assert!(result.viewport_changed);
        assert_ne!(
            model.left_vertical_viewport().zoom(),
            crate::vertical_viewport::VerticalViewport::default().zoom(),
        );
        assert_eq!(model.right_vertical_viewport(), &right_before);

        let result = controller.on_event(
            &mut model,
            100,
            &InteractionEvent::AxisDoubleClick(AxisDoubleClickEvent {
                axis: ScaleAxis::PriceForSeries(left_id),
            }),
        );
        assert!(result.viewport_changed);
        assert!(model.left_vertical_viewport().is_auto_scaled());
        assert_eq!(model.right_vertical_viewport(), &right_before);
    }

    #[test]
    fn native_controller_scroll_zoom_uses_independent_model_axis_limits() {
        let mut model = ChartModel::new();
        let mut controller = InteractionController::new(1_000.0, 600.0);
        let result = controller.on_event(
            &mut model,
            100,
            &InteractionEvent::Scroll(ScrollEvent {
                delta_x: 0.0,
                delta_y: 100.0,
                axis: Some(ScaleAxis::Time),
                x: 500.0,
                y: 300.0,
                modifiers: Default::default(),
            }),
        );
        assert!(result.viewport_changed);
        assert!(model.zoom_x() > 1.0);
        assert_eq!(model.zoom_y(), 1.0);
    }
}

#[cfg(test)]
mod legacy_parity_tests {
    use super::InteractionController;
    use super::*;
    use crate::chart_model::ChartModel;
    use crate::scene::ChartViewportSnapshot;
    use std::ops::{Deref, DerefMut};

    #[derive(Debug, Clone, PartialEq)]
    struct TestViewport(ChartModel);

    impl TestViewport {
        fn new() -> Self {
            Self(ChartModel::new())
        }

        fn update_auto_price_scale(&mut self, min: f64, max: f64) -> bool {
            self.0.vertical_viewport_mut().update_auto_range(min, max)
        }

        fn price_scale_reference(&self) -> (f64, f64) {
            self.0.vertical_viewport().reference()
        }

        fn snapshot(&self) -> ChartViewportSnapshot {
            ChartViewportSnapshot::new(*self.0.horizontal_viewport(), *self.0.vertical_viewport())
        }

        fn screen_to_logical(&self, x: f64, last: Option<usize>, width: f64) -> f64 {
            self.snapshot().screen_to_logical(x, last, width)
        }

        fn logical_to_screen(&self, logical: f64, last: Option<usize>, width: f64) -> f64 {
            self.snapshot().logical_to_screen(logical, last, width)
        }
    }

    impl Deref for TestViewport {
        type Target = ChartModel;

        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }

    impl DerefMut for TestViewport {
        fn deref_mut(&mut self) -> &mut Self::Target {
            &mut self.0
        }
    }
    use crate::coordinates as transforms;
    use crate::interaction::events::Modifiers;

    fn make_viewport() -> TestViewport {
        let mut viewport = TestViewport::new();
        viewport.set_zoom(2.0, 2.0);
        viewport
    }

    fn pointer_down(button: PointerButton, x: f64, y: f64) -> InteractionEvent {
        InteractionEvent::PointerDown(PointerDownEvent {
            button,
            x,
            y,
            modifiers: Modifiers::default(),
        })
    }

    fn pointer_drag(x: f64, y: f64) -> InteractionEvent {
        InteractionEvent::PointerDrag(PointerDragEvent { x, y })
    }

    #[test]
    fn vertical_pan_switches_auto_price_scale_to_manual() {
        let mut viewport = make_viewport();
        viewport.update_auto_price_scale(90.0, 110.0);
        let mut controller = InteractionController::new(1920.0, 1080.0);

        controller.on_event(
            &mut viewport,
            100,
            &pointer_down(PointerButton::Primary, 700.0, 300.0),
        );
        controller.on_event(&mut viewport, 100, &pointer_drag(700.0, 380.0));

        assert!(!viewport.price_scale_auto());
        assert_ne!(viewport.offset_y(), 0.0);
        assert_eq!(viewport.price_scale_reference(), (20.0, 100.0));
    }

    #[test]
    fn locked_price_scale_ignores_vertical_pan_but_keeps_time_pan() {
        let mut viewport = make_viewport();
        viewport.update_auto_price_scale(90.0, 110.0);
        viewport.set_price_scale_locked(true);
        let initial_offset_y = viewport.offset_y();
        let initial_offset_x = viewport.right_offset();
        let mut controller = InteractionController::new(1920.0, 1080.0);

        controller.on_event(
            &mut viewport,
            100,
            &pointer_down(PointerButton::Primary, 700.0, 300.0),
        );
        controller.on_event(&mut viewport, 100, &pointer_drag(760.0, 380.0));

        assert_ne!(viewport.right_offset(), initial_offset_x);
        assert_eq!(viewport.offset_y(), initial_offset_y);
        assert!(viewport.price_scale_auto());
    }

    #[test]
    fn locked_price_scale_keeps_vertical_zoom_unchanged_during_secondary_drag() {
        let mut viewport = make_viewport();
        viewport.set_price_scale_locked(true);
        let initial_zoom_y = viewport.zoom_y();
        let initial_zoom_x = viewport.zoom_x();
        let mut controller = InteractionController::new(1920.0, 1080.0);

        controller.on_event(
            &mut viewport,
            100,
            &pointer_down(PointerButton::Secondary, 700.0, 300.0),
        );
        controller.on_event(&mut viewport, 100, &pointer_drag(700.0, 380.0));

        assert_ne!(viewport.zoom_x(), initial_zoom_x);
        assert_eq!(viewport.zoom_y(), initial_zoom_y);
        assert!(viewport.price_scale_auto());
    }

    #[test]
    fn price_axis_double_click_restores_auto_scale() {
        let mut viewport = make_viewport();
        viewport.update_auto_price_scale(90.0, 110.0);
        viewport.set_price_scale_auto(false);
        viewport.set_offset_y(0.5);
        let mut controller = InteractionController::new(1920.0, 1080.0);

        controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::AxisDoubleClick(AxisDoubleClickEvent {
                axis: ScaleAxis::Price,
            }),
        );

        assert!(viewport.price_scale_auto());
        assert_eq!(viewport.offset_y(), 0.0);
    }

    #[test]
    fn price_axis_double_click_does_not_change_a_locked_scale() {
        let mut viewport = make_viewport();
        viewport.set_price_scale_locked(true);
        viewport.set_price_scale_auto(false);
        let initial = viewport.clone();
        let mut controller = InteractionController::new(1920.0, 1080.0);

        controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::AxisDoubleClick(AxisDoubleClickEvent {
                axis: ScaleAxis::Price,
            }),
        );

        assert_eq!(viewport, initial);
    }

    #[test]
    fn price_axis_wheel_zooms_only_price_scale_around_price_cursor() {
        let mut viewport = make_viewport();
        viewport.update_auto_price_scale(90.0, 110.0);
        let mut controller = InteractionController::new(1920.0, 1080.0);
        let zoom_x_before = viewport.zoom_x();
        let zoom_y_before = viewport.zoom_y();
        let anchor_y = 324.0;
        let (range, center) = viewport.price_scale_reference();
        let price_under_cursor = transforms::screen_y_to_price(
            anchor_y,
            1080.0,
            range,
            viewport.zoom_y(),
            viewport.offset_y(),
            center,
        );

        let result = controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::Scroll(ScrollEvent {
                axis: Some(ScaleAxis::Price),
                delta_x: 0.0,
                delta_y: 100.0,
                x: 0.0,
                y: anchor_y,
                modifiers: Modifiers::default(),
            }),
        );

        let (next_range, next_center) = viewport.price_scale_reference();
        let next_price_under_cursor = transforms::screen_y_to_price(
            anchor_y,
            1080.0,
            next_range,
            viewport.zoom_y(),
            viewport.offset_y(),
            next_center,
        );
        assert!(result.viewport_changed);
        let expected_factor = (1.0 + viewport.zoom_step()).powf(100.0 / 40.0);
        assert_eq!(viewport.zoom_x(), zoom_x_before);
        assert!((viewport.zoom_y() / zoom_y_before - expected_factor).abs() < 1e-12);
        assert!(!viewport.price_scale_auto());
        assert!((price_under_cursor - next_price_under_cursor).abs() < 1e-8);
    }

    #[test]
    fn time_axis_wheel_zooms_only_time_scale_around_cursor() {
        let mut viewport = make_viewport();
        let mut controller = InteractionController::new(1920.0, 1080.0);
        let zoom_x_before = viewport.zoom_x();
        let zoom_y_before = viewport.zoom_y();
        let anchor_x = 720.0;
        let offset_x_before = viewport.right_offset();

        let result = controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::Scroll(ScrollEvent {
                axis: Some(ScaleAxis::Time),
                delta_x: 0.0,
                delta_y: 100.0,
                x: anchor_x,
                y: 0.0,
                modifiers: Modifiers::default(),
            }),
        );

        let expected_factor = (1.0 + viewport.zoom_step()).powf(100.0 / 40.0);
        assert!(result.viewport_changed);
        assert!((viewport.zoom_x() / zoom_x_before - expected_factor).abs() < 1e-12);
        assert_eq!(viewport.zoom_y(), zoom_y_before);
        assert_ne!(viewport.right_offset(), offset_x_before);
    }

    #[test]
    fn price_axis_wheel_unlocks_and_zooms_price_scale() {
        let mut viewport = make_viewport();
        viewport.set_price_scale_locked(true);
        let zoom_x_before = viewport.zoom_x();
        let zoom_y_before = viewport.zoom_y();
        let mut controller = InteractionController::new(1920.0, 1080.0);

        let result = controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::Scroll(ScrollEvent {
                axis: Some(ScaleAxis::Price),
                delta_x: 0.0,
                delta_y: 100.0,
                x: 0.0,
                y: 324.0,
                modifiers: Modifiers::default(),
            }),
        );

        assert!(result.viewport_changed);
        assert_eq!(viewport.zoom_x(), zoom_x_before);
        assert!(viewport.zoom_y() > zoom_y_before);
        assert!(!viewport.price_scale_locked());
        assert!(!viewport.price_scale_auto());
    }

    #[test]
    fn wheel_zoom_step_controls_zoom_strength() {
        let mut gentle_viewport = make_viewport();
        let mut strong_viewport = make_viewport();
        assert!(gentle_viewport.set_zoom_step(0.02));
        assert!(strong_viewport.set_zoom_step(0.16));
        let mut gentle_controller = InteractionController::new(1920.0, 1080.0);
        let mut strong_controller = InteractionController::new(1920.0, 1080.0);
        let event = InteractionEvent::Scroll(ScrollEvent {
            axis: Some(ScaleAxis::Time),
            delta_x: 0.0,
            delta_y: 20.0,
            x: 720.0,
            y: 0.0,
            modifiers: Modifiers::default(),
        });

        gentle_controller.on_event(&mut gentle_viewport, 100, &event);
        strong_controller.on_event(&mut strong_viewport, 100, &event);

        let gentle_factor = gentle_viewport.zoom_x() / 2.0;
        let strong_factor = strong_viewport.zoom_x() / 2.0;
        assert!(strong_factor > gentle_factor);
        assert!((gentle_factor - 1.02_f64.powf(20.0 / 40.0)).abs() < 1e-12);
        assert!((strong_factor - 1.16_f64.powf(20.0 / 40.0)).abs() < 1e-12);
    }

    #[test]
    fn price_axis_wheel_respects_vertical_mouse_wheel_option() {
        let mut viewport = make_viewport();
        let initial = viewport.clone();
        let mut options = InteractionOptions::default();
        options.scale.vertical_mouse_wheel = false;
        let mut controller = InteractionController::with_options(1920.0, 1080.0, options);

        controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::Scroll(ScrollEvent {
                axis: Some(ScaleAxis::Price),
                delta_x: 0.0,
                delta_y: 100.0,
                x: 0.0,
                y: 324.0,
                modifiers: Modifiers::default(),
            }),
        );

        assert_eq!(viewport, initial);
    }

    #[test]
    fn vertical_scroll_zooms_time_axis_around_the_pointer() {
        let mut viewport = make_viewport();
        let mut controller = InteractionController::new(1920.0, 1080.0);
        let zoom_x_before = viewport.zoom_x();
        let zoom_y_before = viewport.zoom_y();
        let anchor_x = 700.0;
        let anchor_y = 324.0;
        let logical_under_cursor = viewport.screen_to_logical(anchor_x, Some(99), 1920.0);
        let (price_range, price_center) = viewport.price_scale_reference();
        let price_under_cursor = transforms::screen_y_to_price(
            anchor_y,
            1080.0,
            price_range,
            viewport.zoom_y(),
            viewport.offset_y(),
            price_center,
        );

        controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::Scroll(ScrollEvent {
                delta_x: 0.0,
                delta_y: 100.0,
                axis: None,
                x: anchor_x,
                y: anchor_y,
                modifiers: Modifiers::default(),
            }),
        );

        assert!(viewport.zoom_x() > zoom_x_before);
        assert!(viewport.zoom_y() > zoom_y_before);
        assert!(
            (viewport.screen_to_logical(anchor_x, Some(99), 1920.0) - logical_under_cursor).abs()
                < 1e-9,
            "time zoom must preserve the logical coordinate under the cursor"
        );
        let (next_price_range, next_price_center) = viewport.price_scale_reference();
        let next_price_under_cursor = transforms::screen_y_to_price(
            anchor_y,
            1080.0,
            next_price_range,
            viewport.zoom_y(),
            viewport.offset_y(),
            next_price_center,
        );
        assert!((price_under_cursor - next_price_under_cursor).abs() < 1e-8);
    }

    #[test]
    fn horizontal_scroll_pans_history_without_changing_zoom() {
        let mut viewport = make_viewport();
        let mut controller = InteractionController::new(1920.0, 1080.0);
        let initial_offset = viewport.right_offset();
        let initial_zoom_x = viewport.zoom_x();
        let initial_zoom_y = viewport.zoom_y();

        let result = controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::Scroll(ScrollEvent {
                delta_x: 120.0,
                delta_y: 0.0,
                axis: None,
                x: 960.0,
                y: 324.0,
                modifiers: Modifiers::default(),
            }),
        );

        assert!(result.viewport_changed);
        assert!(viewport.right_offset() > initial_offset);
        assert_eq!(viewport.zoom_x(), initial_zoom_x);
        assert_eq!(viewport.zoom_y(), initial_zoom_y);
    }

    #[test]
    fn diagonal_scroll_combines_time_zoom_and_horizontal_pan() {
        let mut viewport = make_viewport();
        let mut controller = InteractionController::new(1920.0, 1080.0);
        let initial_offset = viewport.right_offset();
        let initial_zoom_x = viewport.zoom_x();
        let initial_zoom_y = viewport.zoom_y();

        controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::Scroll(ScrollEvent {
                delta_x: 80.0,
                delta_y: 100.0,
                axis: None,
                x: 700.0,
                y: 324.0,
                modifiers: Modifiers::default(),
            }),
        );

        assert!(viewport.zoom_x() > initial_zoom_x);
        assert!(viewport.zoom_y() > initial_zoom_y);
        assert!(viewport.right_offset() < initial_offset);
    }

    #[test]
    fn scroll_and_scale_wheel_options_are_independent() {
        let mut viewport = make_viewport();
        let initial = viewport.clone();
        let mut options = InteractionOptions::default();
        options.scroll.horizontal_mouse_wheel = false;
        let mut controller = InteractionController::with_options(1920.0, 1080.0, options);

        let mut zoom_only = initial.clone();
        let mut zoom_only_controller = InteractionController::with_options(
            1920.0,
            1080.0,
            InteractionOptions {
                scroll: crate::interaction::options::ScrollOptions {
                    horizontal_mouse_wheel: false,
                    primary_mouse_drag: true,
                    ..crate::interaction::options::ScrollOptions::default()
                },
                scale: crate::interaction::options::ScaleOptions {
                    vertical_mouse_wheel: true,
                    secondary_mouse_drag: true,
                    ..crate::interaction::options::ScaleOptions::default()
                },
            },
        );
        zoom_only_controller.on_event(
            &mut zoom_only,
            100,
            &InteractionEvent::Scroll(ScrollEvent {
                delta_x: 0.0,
                delta_y: 100.0,
                axis: None,
                x: 700.0,
                y: 324.0,
                modifiers: Modifiers::default(),
            }),
        );
        let zoom_before = initial.zoom_x();

        controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::Scroll(ScrollEvent {
                delta_x: 120.0,
                delta_y: 100.0,
                axis: None,
                x: 700.0,
                y: 324.0,
                modifiers: Modifiers::default(),
            }),
        );

        assert_eq!(viewport, zoom_only, "disabled option must not add pan");
        assert!(viewport.zoom_x() > zoom_before);

        options.scroll.horizontal_mouse_wheel = true;
        options.scale.vertical_mouse_wheel = false;
        controller.set_options(options);
        let offset_before = viewport.right_offset();
        let zoom_before = viewport.zoom_x();

        controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::Scroll(ScrollEvent {
                delta_x: 120.0,
                delta_y: 100.0,
                axis: None,
                x: 700.0,
                y: 324.0,
                modifiers: Modifiers::default(),
            }),
        );

        assert!(viewport.right_offset() > offset_before);
        assert_eq!(viewport.zoom_x(), zoom_before);
    }

    #[test]
    fn primary_pan_and_secondary_scale_drags_can_be_disabled_independently() {
        let mut viewport = make_viewport();
        let initial = viewport.clone();
        let mut options = InteractionOptions::default();
        options.scroll.primary_mouse_drag = false;
        let mut controller = InteractionController::with_options(1920.0, 1080.0, options);

        controller.on_event(
            &mut viewport,
            100,
            &pointer_down(PointerButton::Primary, 100.0, 100.0),
        );
        assert!(!controller.is_gesture_active());
        controller.on_event(&mut viewport, 100, &pointer_drag(150.0, 100.0));
        assert_eq!(viewport, initial);

        options.scroll.primary_mouse_drag = true;
        options.scale.secondary_mouse_drag = false;
        controller.set_options(options);
        controller.on_event(
            &mut viewport,
            100,
            &pointer_down(PointerButton::Secondary, 800.0, 420.0),
        );
        assert!(!controller.is_gesture_active());
        controller.on_event(&mut viewport, 100, &pointer_drag(800.0, 380.0));
        assert_eq!(viewport, initial);
    }

    #[test]
    fn changing_options_cancels_an_active_gesture() {
        let mut viewport = make_viewport();
        let mut controller = InteractionController::new(1920.0, 1080.0);
        controller.on_event(
            &mut viewport,
            100,
            &pointer_down(PointerButton::Primary, 100.0, 100.0),
        );
        assert!(controller.is_gesture_active());

        let mut options = controller.options();
        options.scroll.primary_mouse_drag = false;
        controller.set_options(options);

        assert!(!controller.is_gesture_active());
        controller.on_event(&mut viewport, 100, &pointer_drag(150.0, 100.0));
        assert_eq!(viewport.right_offset(), 0.0);
    }

    #[test]
    fn time_axis_drag_zooms_horizontally_around_the_anchor() {
        let mut viewport = make_viewport();
        viewport.fit_content(100, 1_000.0);
        viewport.set_zoom_y(3.0);
        viewport.set_offset_y(-0.25);
        let mut controller = InteractionController::new(1_000.0, 600.0);
        let anchor_x = 320.0;
        let logical_before = viewport.screen_to_logical(anchor_x, Some(99), 1_000.0);
        let zoom_x_before = viewport.zoom_x();
        let zoom_y_before = viewport.zoom_y();
        let offset_y_before = viewport.offset_y();

        controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::AxisPointerDown(AxisPointerDownEvent {
                axis: ScaleAxis::Time,
                x: anchor_x,
                y: 610.0,
            }),
        );
        let result = controller.on_event(&mut viewport, 100, &pointer_drag(anchor_x, 570.0));

        assert!(result.viewport_changed);
        assert!(viewport.zoom_x() > zoom_x_before);
        assert_eq!(viewport.zoom_y(), zoom_y_before);
        assert_eq!(viewport.offset_y(), offset_y_before);
        assert!(
            (viewport.screen_to_logical(anchor_x, Some(99), 1_000.0) - logical_before).abs() < 1e-9,
            "time drag must preserve the anchored logical coordinate"
        );
    }

    #[test]
    fn price_axis_drag_zooms_vertically_without_changing_time_scale() {
        let mut viewport = make_viewport();
        viewport.set_zoom_y(2.0);
        viewport.set_offset_y(-0.35);
        let mut controller = InteractionController::new(1_000.0, 600.0);
        let anchor_x = -30.0;
        let anchor_y = 210.0;
        let zoom_x_before = viewport.zoom_x();
        let offset_x_before = viewport.right_offset();
        let scaled_price_before =
            (300.0 - anchor_y) / (600.0 * viewport.zoom_y()) + viewport.offset_y();

        controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::AxisPointerDown(AxisPointerDownEvent {
                axis: ScaleAxis::Price,
                x: anchor_x,
                y: anchor_y,
            }),
        );
        let result =
            controller.on_event(&mut viewport, 100, &pointer_drag(anchor_x + 40.0, anchor_y));
        let scaled_price_after =
            (300.0 - anchor_y) / (600.0 * viewport.zoom_y()) + viewport.offset_y();

        assert!(result.viewport_changed);
        assert!(viewport.zoom_y() > 2.0);
        assert_eq!(viewport.zoom_x(), zoom_x_before);
        assert_eq!(viewport.right_offset(), offset_x_before);
        assert!((scaled_price_after - scaled_price_before).abs() < 1e-9);
    }

    #[test]
    fn time_axis_double_click_fits_history_and_preserves_price_scale() {
        let mut viewport = make_viewport();
        viewport.set_zoom(2.0, 3.0);
        viewport.set_right_offset(-8.0);
        viewport.set_offset_y(0.4);
        let mut controller = InteractionController::new(1_000.0, 600.0);
        let zoom_y_before = viewport.zoom_y();
        let offset_y_before = viewport.offset_y();

        let result = controller.on_event(
            &mut viewport,
            50,
            &InteractionEvent::AxisDoubleClick(AxisDoubleClickEvent {
                axis: ScaleAxis::Time,
            }),
        );

        assert!(result.viewport_changed);
        assert_eq!(viewport.zoom_y(), zoom_y_before);
        assert_eq!(viewport.offset_y(), offset_y_before);
        assert!((viewport.logical_to_screen(0.0, Some(49), 1_000.0) - 50.0).abs() < 1e-8);
        assert!((viewport.logical_to_screen(49.0, Some(49), 1_000.0) - 950.0).abs() < 1e-8);
    }

    #[test]
    fn price_axis_double_click_restores_auto_scale_without_changing_time_axis() {
        let mut viewport = make_viewport();
        viewport.set_zoom(2.5, 3.5);
        viewport.set_right_offset(-12.0);
        viewport.set_offset_y(0.75);
        viewport.set_price_scale_auto(false);
        let mut controller = InteractionController::new(1_000.0, 600.0);
        let zoom_x_before = viewport.zoom_x();
        let offset_x_before = viewport.right_offset();

        let result = controller.on_event(
            &mut viewport,
            50,
            &InteractionEvent::AxisDoubleClick(AxisDoubleClickEvent {
                axis: ScaleAxis::Price,
            }),
        );

        assert!(result.viewport_changed);
        assert_eq!(viewport.zoom_x(), zoom_x_before);
        assert_eq!(viewport.right_offset(), offset_x_before);
        assert!(viewport.price_scale_auto());
        assert!((viewport.zoom_y() - 0.9).abs() < f64::EPSILON);
        assert_eq!(viewport.offset_y(), 0.0);
    }

    #[test]
    fn axis_interaction_options_are_independent() {
        let mut viewport = make_viewport();
        let initial = viewport.clone();
        let mut options = InteractionOptions::default();
        options.scale.axis_pressed_mouse_move.time = false;
        options.scale.axis_double_click_reset.price = false;
        let mut controller = InteractionController::with_options(1_000.0, 600.0, options);

        controller.on_event(
            &mut viewport,
            50,
            &InteractionEvent::AxisPointerDown(AxisPointerDownEvent {
                axis: ScaleAxis::Time,
                x: 400.0,
                y: 610.0,
            }),
        );
        assert!(!controller.is_gesture_active());
        controller.on_event(&mut viewport, 50, &pointer_drag(400.0, 570.0));
        assert_eq!(viewport, initial);

        viewport.set_zoom_y(3.0);
        viewport.set_offset_y(0.5);
        let before_disabled_reset = viewport.clone();
        controller.on_event(
            &mut viewport,
            50,
            &InteractionEvent::AxisDoubleClick(AxisDoubleClickEvent {
                axis: ScaleAxis::Price,
            }),
        );
        assert_eq!(viewport, before_disabled_reset);
    }

    #[test]
    fn vertical_pan_follows_pointer_direction_by_default() {
        let mut viewport = make_viewport();
        let mut controller = InteractionController::new(1_000.0, 600.0);

        assert!(controller.options().scroll.invert_vertical_pan);
        controller.on_event(
            &mut viewport,
            100,
            &pointer_down(PointerButton::Primary, 500.0, 300.0),
        );
        controller.on_event(&mut viewport, 100, &pointer_drag(500.0, 350.0));

        assert!(viewport.offset_y() > 0.0);
        assert_eq!(viewport.right_offset(), 0.0);
    }

    #[test]
    fn vertical_pan_direction_can_be_restored_to_previous_behavior() {
        let mut viewport = make_viewport();
        let mut options = InteractionOptions::default();
        options.scroll.invert_vertical_pan = false;
        let mut controller = InteractionController::with_options(1_000.0, 600.0, options);

        controller.on_event(
            &mut viewport,
            100,
            &pointer_down(PointerButton::Primary, 500.0, 300.0),
        );
        controller.on_event(&mut viewport, 100, &pointer_drag(500.0, 350.0));

        assert!(viewport.offset_y() < 0.0);
        assert_eq!(viewport.right_offset(), 0.0);
    }

    #[test]
    fn pan_uses_absolute_positions_without_accumulating_frame_deltas() {
        let mut viewport = make_viewport();
        let mut controller = InteractionController::new(1920.0, 1080.0);
        let initial_offset = viewport.right_offset();

        controller.on_event(
            &mut viewport,
            100,
            &pointer_down(PointerButton::Primary, 100.0, 100.0),
        );
        controller.on_event(&mut viewport, 100, &pointer_drag(150.0, 100.0));
        let offset_at_150 = viewport.right_offset();

        controller.on_event(&mut viewport, 100, &pointer_drag(175.0, 100.0));
        controller.on_event(&mut viewport, 100, &pointer_drag(150.0, 100.0));

        assert!((viewport.right_offset() - offset_at_150).abs() < f64::EPSILON);
        assert!(offset_at_150 < initial_offset);
    }

    #[test]
    fn pointer_up_only_finishes_the_matching_gesture() {
        let mut viewport = make_viewport();
        let mut controller = InteractionController::new(1920.0, 1080.0);

        controller.on_event(
            &mut viewport,
            100,
            &pointer_down(PointerButton::Primary, 100.0, 100.0),
        );
        controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::PointerUp(PointerUpEvent {
                button: PointerButton::Secondary,
            }),
        );
        assert!(controller.is_gesture_active());

        controller.on_event(
            &mut viewport,
            100,
            &InteractionEvent::PointerUp(PointerUpEvent {
                button: PointerButton::Primary,
            }),
        );
        assert!(!controller.is_gesture_active());
        assert!(!controller.is_gesture_active());
    }

    #[test]
    fn zoom_drag_is_continuous_and_anchored_to_the_start_position() {
        let mut viewport = make_viewport();
        let mut controller = InteractionController::new(1920.0, 1080.0);
        let anchor_x = 800.0;
        let anchor_y = 420.0;
        let data_x_before = viewport.screen_to_logical(anchor_x, Some(99), 1920.0);
        let price_before = transforms::screen_y_to_price(
            anchor_y,
            1080.0,
            1000.0,
            viewport.zoom_y(),
            viewport.offset_y(),
            50000.0,
        );

        controller.on_event(
            &mut viewport,
            100,
            &pointer_down(PointerButton::Secondary, anchor_x, anchor_y),
        );
        controller.on_event(&mut viewport, 100, &pointer_drag(anchor_x, anchor_y - 40.0));
        let zoom_one_step = viewport.zoom_y();
        controller.on_event(&mut viewport, 100, &pointer_drag(anchor_x, anchor_y - 80.0));
        let zoom_two_steps = viewport.zoom_y();

        assert!(zoom_two_steps > zoom_one_step);
        let data_x_after = viewport.screen_to_logical(anchor_x, Some(99), 1920.0);
        let price_after = transforms::screen_y_to_price(
            anchor_y,
            1080.0,
            1000.0,
            viewport.zoom_y(),
            viewport.offset_y(),
            50000.0,
        );
        assert!((data_x_before - data_x_after).abs() < 1e-9);
        assert!((price_before - price_after).abs() < 1e-9);
    }

    #[test]
    fn zoom_drag_returns_to_its_initial_state_when_pointer_returns_to_anchor() {
        let mut viewport = make_viewport();
        let initial = viewport.clone();
        let mut controller = InteractionController::new(1920.0, 1080.0);
        let anchor_x = 800.0;
        let anchor_y = 420.0;

        controller.on_event(
            &mut viewport,
            100,
            &pointer_down(PointerButton::Secondary, anchor_x, anchor_y),
        );
        controller.on_event(&mut viewport, 100, &pointer_drag(anchor_x, anchor_y - 40.0));
        assert!(viewport.zoom_y() > initial.zoom_y());

        controller.on_event(&mut viewport, 100, &pointer_drag(anchor_x, anchor_y - 80.0));
        controller.on_event(&mut viewport, 100, &pointer_drag(anchor_x, anchor_y));

        assert_eq!(viewport.zoom_x(), initial.zoom_x());
        assert_eq!(viewport.zoom_y(), initial.zoom_y());
        assert!((viewport.right_offset() - initial.right_offset()).abs() < 1e-9);
        assert!((viewport.offset_y() - initial.offset_y()).abs() < 1e-9);
    }

    #[test]
    fn resize_cancels_an_active_gesture() {
        let mut viewport = make_viewport();
        let mut controller = InteractionController::new(1920.0, 1080.0);
        controller.on_event(
            &mut viewport,
            100,
            &pointer_down(PointerButton::Primary, 100.0, 100.0),
        );
        assert!(controller.is_gesture_active());

        controller.set_screen_size(1280.0, 720.0);

        assert!(!controller.is_gesture_active());
    }
}
