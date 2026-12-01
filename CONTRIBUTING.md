# Contributing to Candela

Thank you for considering a contribution. Candela values correctness, maintainability, clear contracts, and respectful collaboration.

## Before you start

- Search existing issues and pull requests before opening a new one.
- For substantial changes, open an issue or discussion first.
- Keep changes focused and explain the behavior they establish.
- Do not claim parity with Lightweight Charts unless the behavior is implemented and tested.

## Development environment

- Rust stable toolchain; minimum supported Rust version: 1.88.
- Git and Cargo.
- Linux, macOS, and Windows development environments.

Run:

~~~bash
cargo fmt --all -- --check
cargo check --workspace --all-targets --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps --locked
~~~

## Code and API guidelines

- Source code, identifiers, commit messages, and API documentation are in English.
- Public items require useful Rustdoc documentation and examples where practical.
- Document invariants, units, coordinate spaces, errors, and ownership semantics.
- Prefer precise types and explicit errors.
- Avoid unnecessary comments. Explain non-obvious reasoning, invariants, safety, and public contracts; do not restate code.
- Keep GUI-framework dependencies out of the core.
- Gate optional integrations behind Cargo features.
- Add tests for behavior changes and regression cases.
- Do not optimize hot paths before correctness and reproducible measurement.

## Pull requests

Explain the problem and approach, identify API and compatibility impact, include tests and documentation, pass CI, and mention known limitations. Breaking public API changes require prior discussion.

## Commit messages

Use concise imperative messages. Conventional prefixes are encouraged: feat, fix, docs, refactor, test, build, and ci.

## License

By contributing, you agree that your contributions are provided under the Apache License, Version 2.0, as stated in the repository licensing terms.
