# ADR 0003: Curated public API

- Status: accepted

## Context

The extracted chart crate contains implementation modules and helper functions that were previously visible because of the original workspace layout. Automatically exposing all of them would create accidental compatibility commitments.

## Decision

Expose a curated public API through documented modules and root-level re-exports. Internal registries, transforms, and scene construction details remain private unless they are intentional extension contracts.

## Consequences

- New public items require Rustdoc and API review.
- Internal refactors do not automatically become semver-significant.
- Public renderer-facing contracts are separated from implementation helpers.
- Breaking changes remain possible before 1.0 but must be documented.