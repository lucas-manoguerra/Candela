# Release process

Candela is pre-1.0. Public APIs may evolve, but changes must be deliberate and documented.

## Release checklist

- [ ] Required CI checks pass on Linux, Windows, and macOS.
- [ ] Tests and doctests pass with all supported features.
- [ ] Public Rustdoc has no warnings.
- [ ] Changelog is updated.
- [ ] License, NOTICE, and packaged files are correct.
- [ ] cargo package --locked succeeds.
- [ ] cargo publish --dry-run --locked succeeds.
- [ ] Version and tag follow the release plan.
- [ ] Release notes explain changes and migration guidance.

## Semantic Versioning

Before 1.0, breaking changes may occur but must be called out in release notes. After 1.0, follow Semantic Versioning for the published public API.

## crates.io and docs.rs

Review package contents, licensing, metadata, feature behavior, and reproducible builds before first publication.

See the [versioning policy](versioning.md) for MSRV, pre-1.0 compatibility, and tag requirements.
