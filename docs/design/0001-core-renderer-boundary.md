# ADR 0001: Framework-independent chart core

- Status: accepted

## Context

Candela must be usable by multiple host applications and renderer backends. A core tied to one GUI or GPU framework would make the library difficult to reuse and constrain future integrations.

## Decision

Chart semantics, model state, coordinate transforms, interaction contracts, and scene composition remain independent of GUI and GPU APIs. Host integrations consume renderer-neutral scene and geometry types from separate adapters.

## Consequences

- The core does not depend on egui, eframe, or wgpu.
- Renderer adapters own rasterization and platform lifecycle.
- Public scene contracts require explicit coordinate and unit documentation.
- Integration-specific code must not leak application domain types into the core.