# Implementation status

This document records current implementation boundaries. It is not a promise of complete Lightweight Charts compatibility.

## Implemented foundations

- Native chart model and typed candlestick/histogram data.
- Time points, logical ranges, horizontal viewport, and time-scale primitives.
- Price formats, price scales, vertical viewports, and autoscaling.
- Axis tick selection and renderer-neutral layout.
- Interaction events, hit testing, and model navigation.
- Renderer-neutral scene, series layers, overlay layers, and geometry.
- ICU4X locale-aware date/time formatting and runtime formatter callbacks.
- Independent default left/right scale state and explicit overlay viewport state.
- Multi-axis layout and per-axis price labels, ticks, and markers in scene composition.

## Remaining parity work

The complete upstream v5.3.0 surface remains larger than the current implementation. Areas requiring further work include full time-scale behavior, pane lifecycle and multiple panes, custom horizontal scale plugins, complete overlay-scale rendering behavior, adaptive logarithmic formula lifecycle, complete crosshair and marker semantics, all series types and options, and renderer-specific parity.

The authoritative list of gaps should be maintained as individually testable GitHub issues with upstream source references.

## Quality gates

A feature is not marked complete merely because a type or method exists. It must have behavior tests, boundary tests, regression coverage, documentation, and a documented compatibility decision.