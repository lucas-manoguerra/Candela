# ADR 0005: Platform abstraction and optional Winit adapter

- Status: proposed

## Context

Candela should own the semantics of chart input, lifecycle, invalidation, and integration contracts without becoming coupled to an application framework or delegating undocumented behavior to an opaque provider.

Winit provides cross-platform window creation and event-loop management. It does not render chart content, provide a GPU backend, or supply a complete widget toolkit. Its event loop is application-scoped, has platform-specific lifecycle constraints, and is not Send or Sync.

Many host applications already own an event loop or use a toolkit that integrates with Winit. Making Candela own a second event loop would create lifecycle conflicts and prevent embedding.

## Decision

- The chart core defines platform-neutral input, resize, scale-factor, focus, visibility, redraw, and lifecycle contracts.
- Candela owns the normalization from host events to chart gestures and interaction semantics.
- Winit is an optional, official adapter at the platform boundary, not a dependency of the core crate.
- The Winit adapter must support embedding into a host-owned event loop; it must not require Candela to start or own the application's event loop.
- Standalone windowed examples may use Winit to demonstrate the adapter, but application lifecycle remains explicit.
- Renderer integration remains separate. Winit supplies window/event integration and raw window handles; a renderer such as wgpu or another backend is a distinct choice.
- Keep Winit version-specific types out of stable core public APIs. Translate them into Candela-owned event types at the adapter boundary.
- Pin and test a stable Winit release; do not adopt beta releases in the production adapter without a separate decision.

## Alternatives considered

- **Winit inside the core:** rejected because it couples chart semantics to windowing, adds platform dependencies, and conflicts with hosts that already own their event loop.
- **Implement native windowing ourselves for every OS:** rejected as a major maintenance and security burden across Win32, Cocoa, X11, Wayland, Android, iOS, and Web.
- **Require every application to supply an arbitrary third-party window provider:** rejected as the only integration path because it fragments lifecycle and input behavior.
- **Official optional Winit adapter plus host-neutral contracts:** preferred because it gives Candela a maintained first-party integration while preserving embedding and backend choice.

## Consequences

- Candela controls and tests event normalization and chart behavior.
- Winit remains a replaceable implementation dependency, not part of the core contract.
- Host applications can integrate through their existing event loop or use the official adapter.
- A standalone desktop chart experience still requires a separate renderer and an explicit application shell.
- Platform-specific behavior must be documented and tested per supported target.

## References

- https://docs.rs/winit/latest/winit/
- https://rust-windowing.github.io/winit/winit/index.html
