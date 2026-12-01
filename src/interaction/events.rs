//! Input-independent chart pointer, wheel, and axis interaction events.

use crate::series::SeriesId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Mouse or pointer button associated with a pointer event.
#[allow(missing_docs)]
pub enum PointerButton {
    Primary,
    Secondary,
    Middle,
    Other(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Chart axis targeted by a scale gesture.
#[allow(missing_docs)]
pub enum ScaleAxis {
    Time,
    Price,
    PriceForSeries(SeriesId),
}

impl ScaleAxis {
    /// Returns whether this target refers to a price axis.
    pub const fn is_price(self) -> bool {
        matches!(self, Self::Price | Self::PriceForSeries(_))
    }

    /// Returns the series identifier when the target is a series-specific price axis.
    pub const fn target_series(self) -> Option<SeriesId> {
        match self {
            Self::PriceForSeries(series_id) => Some(series_id),
            Self::Time | Self::Price => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
/// Keyboard modifier state accompanying a pointer event.
#[allow(missing_docs)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, Copy)]
/// Pointer movement in chart screen coordinates.
#[allow(missing_docs)]
pub struct PointerMoveEvent {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy)]
/// Pointer button press in chart screen coordinates.
#[allow(missing_docs)]
pub struct PointerDownEvent {
    pub button: PointerButton,
    pub x: f64,
    pub y: f64,
    pub modifiers: Modifiers,
}

#[derive(Debug, Clone, Copy)]
/// Pointer press on a specific price or time axis.
#[allow(missing_docs)]
pub struct AxisPointerDownEvent {
    pub axis: ScaleAxis,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy)]
/// Double-click on a specific price or time axis.
#[allow(missing_docs)]
pub struct AxisDoubleClickEvent {
    pub axis: ScaleAxis,
}

#[derive(Debug, Clone, Copy)]
/// Pointer button release.
#[allow(missing_docs)]
pub struct PointerUpEvent {
    pub button: PointerButton,
}

#[derive(Debug, Clone, Copy)]
/// Pointer drag movement in chart screen coordinates.
#[allow(missing_docs)]
pub struct PointerDragEvent {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy)]
/// Wheel or trackpad scroll gesture with an optional axis target.
#[allow(missing_docs)]
pub struct ScrollEvent {
    pub axis: Option<ScaleAxis>,
    pub delta_x: f64,
    pub delta_y: f64,
    pub x: f64,
    pub y: f64,
    pub modifiers: Modifiers,
}

/// Input-independent chart event variants accepted by the interaction controller.
#[derive(Debug, Clone, Copy)]
#[allow(missing_docs)]
pub enum InteractionEvent {
    PointerMove(PointerMoveEvent),
    PointerDown(PointerDownEvent),
    AxisPointerDown(AxisPointerDownEvent),
    AxisDoubleClick(AxisDoubleClickEvent),
    PointerUp(PointerUpEvent),
    PointerDrag(PointerDragEvent),
    Scroll(ScrollEvent),
}

#[derive(Debug, Clone, Copy, Default)]
/// State changes produced while applying one interaction event.
#[allow(missing_docs)]
pub struct InteractionResult {
    pub viewport_changed: bool,
    pub crosshair_changed: bool,
    pub crosshair_pos: Option<(f64, f64)>,
}
