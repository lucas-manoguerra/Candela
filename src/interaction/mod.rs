//! Framework-neutral chart interaction contracts and controller.

pub mod events;
pub mod options;

pub use events::{
    AxisDoubleClickEvent, AxisPointerDownEvent, InteractionEvent, InteractionResult, Modifiers,
    PointerButton, PointerDownEvent, PointerDragEvent, PointerMoveEvent, PointerUpEvent, ScaleAxis,
    ScrollEvent,
};
pub use options::{
    AxisDoubleClickResetOptions, AxisPressedMouseMoveOptions, InteractionOptions, ScaleOptions,
    ScrollOptions,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_interaction_options_enable_existing_gestures() {
        let options = InteractionOptions::default();

        assert!(options.scroll.horizontal_mouse_wheel);
        assert!(options.scroll.primary_mouse_drag);
        assert!(options.scroll.invert_vertical_pan);
        assert!(options.scale.secondary_mouse_drag);
        assert!(options.scale.vertical_mouse_wheel);
        assert!(options.scale.axis_pressed_mouse_move.time);
        assert!(options.scale.axis_pressed_mouse_move.price);
        assert!(options.scale.axis_double_click_reset.time);
        assert!(options.scale.axis_double_click_reset.price);
    }

    #[test]
    fn interaction_events_preserve_pointer_coordinates_and_modifiers() {
        let event = InteractionEvent::PointerDown(PointerDownEvent {
            button: PointerButton::Primary,
            x: 12.5,
            y: 24.0,
            modifiers: Modifiers {
                shift: true,
                ctrl: false,
                alt: true,
            },
        });

        match event {
            InteractionEvent::PointerDown(pointer) => {
                assert_eq!(pointer.button, PointerButton::Primary);
                assert_eq!(pointer.x, 12.5);
                assert_eq!(pointer.y, 24.0);
                assert!(pointer.modifiers.shift);
                assert!(!pointer.modifiers.ctrl);
                assert!(pointer.modifiers.alt);
            }
            _ => panic!("unexpected interaction event"),
        }
    }

    #[test]
    fn interaction_result_defaults_to_no_changes() {
        let result = InteractionResult::default();

        assert!(!result.viewport_changed);
        assert!(!result.crosshair_changed);
        assert_eq!(result.crosshair_pos, None);
    }
}
pub mod controller;
