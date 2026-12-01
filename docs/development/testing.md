# Testing strategy

Candela uses layered validation.

## Unit tests

Test invariants close to the module that owns them. Include normal, boundary, invalid-input, and regression cases.

## Property-based tests

Use proptest for ranges, transforms, time ordering, and other domains with broad input spaces. Properties should describe invariants rather than duplicate implementation details.

## Integration and examples

Compile examples and test public API flows from outside private implementation modules. Keep renderer integration tests separate from core model tests.

## Cross-platform validation

CI runs tests on Linux, Windows, and macOS. Platform-specific failures must be isolated to a documented integration boundary rather than leaking into core chart semantics.

## Doctests

Public API examples should compile. Rustdoc warnings and broken links are treated as errors.