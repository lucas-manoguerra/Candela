# Project standards

Candela adopts established Rust ecosystem practices. These are project policies, not a claim of certification or endorsement by the Rust Foundation.

## Rust API and crate quality

- [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/): naming, ergonomics, documentation, and API consistency.
- [Cargo documentation](https://doc.rust-lang.org/cargo/): package metadata, features, workspaces, and packaging.
- [Rustdoc documentation](https://doc.rust-lang.org/rustdoc/): public API documentation and doctests.
- [Semantic Versioning](https://semver.org/): compatibility and release discipline.
- [Keep a Changelog](https://keepachangelog.com/): human-readable release history.
- [docs.rs](https://docs.rs/about): hosted API documentation and build metadata.
- [crates.io](https://doc.rust-lang.org/cargo/reference/publishing.html): package publication and verification.

## Repository engineering

- Cross-platform checks on Linux, Windows, and macOS.
- Formatting and lint checks treated as required quality gates.
- Tests and doctests run with all supported features.
- Dependency and license policy audited through cargo-deny.
- Security reports handled privately.
- Public API changes documented and reviewed deliberately.
- Reproducible package validation before publication.

## Documentation and language

English is canonical for source and API documentation. Translations are community documentation and do not supersede canonical technical contracts.