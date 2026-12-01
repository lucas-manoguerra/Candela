# Rustdoc policy

Rustdoc is the canonical reference for Candela's public Rust API.

## Required documentation

Every public module, type, trait, enum variant, field, constant, associated type, and public function should have documentation that explains its contract.

Documentation should focus on information that cannot be inferred from the identifier:

- Purpose and intended use.
- Units, coordinate spaces, and timestamp interpretation.
- Valid input ranges and invariants.
- Mutation and ownership behavior.
- Error and fallback behavior.
- Compatibility notes and extension guarantees.

## Examples

Use compiling examples for common workflows. Prefer short examples that demonstrate the public API. Examples should not depend on private implementation details or an application-specific renderer.

## Comment discipline

Do not add comments that merely paraphrase a line of code. Use Rustdoc for public contracts, module docs for module responsibilities, and ordinary comments only for non-obvious invariants or implementation reasoning.

## Language

Rustdoc is written in English. Translated guides live under docs/i18n and link back to the canonical API documentation.

## Quality gate

The crate denies missing public documentation with the missing_docs lint. The current extraction is undergoing a public API documentation pass; warnings are tracked and should be eliminated before a stable release. Broken intra-doc links are treated as CI errors.