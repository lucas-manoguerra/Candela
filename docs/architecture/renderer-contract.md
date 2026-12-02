# Renderer contract

Candela separates chart semantics, rendering, and host application/platform concerns. The core remains independent of UI toolkits, native windows, event loops, and graphics APIs (ADR 0001).

## Core responsibilities

The core owns chart data, time and price scales, viewports, autoscaling, interaction semantics, hit-test contracts, scene composition, renderer-neutral geometry, scene revisions, and invalidation decisions.

## Renderer responsibilities

A renderer adapter owns:

- Mapping Candela render primitives to a graphics API.
- GPU/CPU resource creation, caching, synchronization, and disposal.
- Text shaping/measurement integration, rasterization, and font selection.
- Device-pixel-ratio handling and render-target lifecycle.
- Clipping, blending, color-space handling, and presentation-specific details.
- Reporting frame completion and errors through explicit contracts.

## Integration modes

The architecture supports two complementary paths (ADR 0006):

1. **Shared GPU:** render through host-compatible GPU resources or a host-provided render pass when the framework exposes a compatible wgpu device/target. This is the preferred fast path, not a universal promise.
2. **Offscreen:** render into a Candela-owned or host-provided texture, or into a CPU pixel buffer. This is the compatibility path for hosts that cannot share the GPU renderer. Copy, readback, and synchronization costs must be visible and measurable.

Standalone Winit + wgpu is an optional application adapter, not a third renderer architecture and not a dependency of embedded integrations.

## Host ownership and scheduling

- Embedded hosts own their window, event loop, native lifecycle, and frame scheduling.
- Candela exposes explicit event ingestion, invalidation, and rendering operations.
- Candela must not start a nested event loop, create hidden background scheduling, or assume a particular executor.
- A standalone shell may own these responsibilities by composing the official adapters.

## Target contract requirements

Any public or internal render-target contract must define:

- Target dimensions and logical/physical coordinate relationship.
- Pixel/texture format, color space, alpha convention, and sample count.
- Row stride and buffer ownership for CPU output.
- Texture usage, device/adapter compatibility, and synchronization for GPU output.
- Resource lifetime, thread affinity, and destruction behavior.
- Frame revision, completion, error, and redraw semantics.

Do not expose raw backend handles in the stable core API. Backend-specific fast paths may expose them behind optional integration crates/features with explicit compatibility requirements.

## Text

Text is a first-class renderer capability, not an incidental detail. The contract must define shaping, measurement, fallback fonts, rasterization, clipping, and cache invalidation. Headless tests need deterministic metrics or a test text engine. Candidate engines (including COSMIC Text) must be evaluated against the required scripts, font fallback, licensing, and benchmark corpus before selection.

## Coordinate conventions

Public geometry must state whether values are logical indices, market prices, chart coordinates, logical pixels, or physical screen pixels. Screen-space geometry uses a top-left origin with positive x to the right and positive y downward unless a type explicitly documents otherwise.

## Independence

The core must not depend on egui, eframe, wgpu, Winit, SDL, or a host application's domain model. Renderer/platform adapters may depend on these technologies in separate crates or optional features.
