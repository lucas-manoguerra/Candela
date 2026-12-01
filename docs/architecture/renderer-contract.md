# Renderer contract

Candela separates chart semantics from rasterization and host application concerns.

## Core responsibilities

The core owns chart data, time and price scales, viewports, autoscaling, interaction semantics, hit-test contracts, scene composition, and renderer-neutral geometry.

## Renderer responsibilities

A renderer adapter owns:

- Mapping Candela render primitives to a graphics API.
- GPU resource creation, caching, and disposal.
- Text rasterization and font selection.
- Device-pixel-ratio handling and surface lifecycle.
- Platform-specific clipping, blending, and presentation.
- Accessibility and host UI integration where applicable.

## Coordinate conventions

Public geometry must state whether values are logical indices, market prices, chart coordinates, or screen pixels. Screen-space geometry uses a top-left origin with positive x to the right and positive y downward unless a type explicitly documents otherwise.

## Independence

The core must not depend on egui, eframe, wgpu, or a host application's domain model. Renderer adapters may depend on those frameworks in separate crates.