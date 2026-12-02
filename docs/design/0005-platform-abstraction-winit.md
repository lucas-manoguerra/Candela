# ADR 0005: Platform abstraction and optional Winit adapter

- Status: accepted

## Context

Candela must behave consistently in a standalone application and when embedded inside any compatible Rust-native UI framework. The host may already own its window, event loop, input routing, lifecycle, and frame scheduler. Candela must not require an embedded application to replace those facilities with a particular provider.

Platform/input and rendering are separate concerns. The rendering decision, including shared-GPU and offscreen paths, is defined in [ADR 0006](0006-rendering-and-host-integration.md). This ADR covers window lifecycle and normalized input only.

Winit provides cross-platform window creation and event-loop management. It does not render chart content or provide a complete widget toolkit. Its event loop is application-scoped and has platform-specific lifecycle constraints. Making Candela own a second event loop would create lifecycle conflicts and prevent embedding.

## Decision

- The core defines Candela-owned, platform-neutral input and lifecycle event types.
- Candela owns normalization from host events into chart gestures and interaction semantics; host-specific event types stop at adapter boundaries.
- The host owns event-loop execution and frame scheduling in embedded mode. Candela exposes explicit event handling, invalidation, and redraw requirements; it does not create a competing event loop or secretly dispatch onto an unknown executor.
- Winit is an optional, official adapter for standalone applications and is not a dependency of the core or required for embedding.
- The Winit adapter may integrate with a host-owned Winit event loop where supported, but Candela must not assume all frameworks use Winit.
- Standalone examples may use Winit to demonstrate the platform adapter; they must use the same Candela input and renderer contracts as embedded integrations.
- Keep Winit-specific types out of stable core public APIs. Translate them into Candela-owned events at the adapter boundary.
- Pin and test a stable Winit release; dependency upgrades require target and lifecycle regression tests.

## Normalized event contract

The contract must cover, as applicable:

- Pointer move/down/up/cancel/enter/leave, pointer identity, buttons, pressure, and capture/loss.
- Wheel and trackpad scroll with explicit delta units, phase, and modifiers.
- Touch points and gesture inputs, including pinch/zoom and cancellation.
- Keyboard input and modifiers where chart interaction requires them.
- Focus gained/lost, visibility, suspend/resume, close, and destruction.
- Resize, logical and physical dimensions, scale-factor/DPI changes, and coordinate transforms.
- Monotonic event timestamp and deterministic ordering guarantees.

Coordinates and units must distinguish logical pixels from physical pixels. Event handling must define whether it mutates chart state immediately or queues work, and must expose the resulting invalidation/redraw requirement.

## Alternatives considered

- **Winit inside the core:** rejected because it couples chart semantics to windowing and conflicts with hosts that own their event loop.
- **Implement native windowing ourselves for every OS:** rejected as a major maintenance and security burden.
- **SDL3 as the required provider:** rejected because it would impose a second lifecycle/provider contract on embedded hosts; it remains an alternative standalone adapter if evidence justifies it.
- **Require every host to supply an arbitrary third-party event provider:** rejected as the only integration path because event semantics and lifecycle behavior would fragment.
- **Candela-owned normalized events plus optional first-party adapters:** preferred because Candela controls chart behavior while hosts retain platform ownership.

## Consequences

- Candela controls and tests event normalization and chart interaction semantics.
- Winit is a replaceable implementation dependency, not part of the core contract.
- Any framework can integrate by translating its native events into the Candela contract; it need not use Winit.
- Standalone desktop applications can use the official Winit adapter.
- Platform-specific behavior must be documented and tested per supported target.

## References

- https://docs.rs/winit/latest/winit/
- https://rust-windowing.github.io/winit/winit/index.html
