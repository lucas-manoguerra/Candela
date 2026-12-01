# Versioning policy

## Pre-1.0

Candela is currently version 0.1.x. Public APIs may change while parity and architecture are being established. Such changes must still be intentional, documented, and called out in the changelog.

## After 1.0

Follow Semantic Versioning:

- Patch releases contain backward-compatible fixes.
- Minor releases add backward-compatible public functionality.
- Major releases contain breaking public API changes.

## Public API stability

Only documented, intentionally exported items are part of the public API. Private modules and implementation helpers may change without a semver commitment.

Before changing a public item, review downstream impact, error behavior, trait compatibility, feature interactions, and migration guidance.

## MSRV

The minimum supported Rust version is declared in Cargo.toml and checked in CI. Raising MSRV requires an explicit change, a changelog entry, and a compatibility review. Dependabot must not automatically move the pinned MSRV job.

## Release mechanics

1. Update CHANGELOG.md and Cargo.toml.
2. Run the complete local validation script.
3. Confirm all required CI and security checks.
4. Run cargo package and cargo publish --dry-run.
5. Create an annotated vX.Y.Z tag from the reviewed main commit.
6. Publish manually after verifying the package and release notes.