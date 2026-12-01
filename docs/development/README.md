# Development guide

## Prerequisites

Install the stable Rust toolchain with rustfmt and Clippy, plus cargo-deny for dependency and license auditing.

~~~bash
rustup toolchain install stable --component rustfmt --component clippy
cargo install cargo-deny --locked
~~~

## Local validation

On Linux or macOS:

~~~bash
bash scripts/check.sh
~~~

On Windows PowerShell:

~~~powershell
./scripts/check.ps1
~~~

The scripts run formatting, all-target checks, Clippy, tests, strict Rustdoc, and package validation.

## Examples

Runnable examples live in examples/ and should demonstrate public APIs rather than private implementation details. See the [examples guide](../../examples/README.md).

## Benchmarks

Criterion benchmarks live in benches/. Run them with cargo bench. Benchmarks are for measurement and regression tracking; they do not replace correctness tests. Performance optimization must follow functional correctness. See the [benchmarking policy](benchmarks.md).

## Testing

See the [testing strategy](testing.md) for unit, property-based, integration, cross-platform, and doctest expectations.

## Rustdoc

See the [Rustdoc policy](rustdoc.md) for public API documentation requirements.

## Public API review

Before adding a public item, consider whether it belongs in the stable core, whether a trait or builder is appropriate, how errors are represented, and how the contract will evolve under Semantic Versioning.

## Code review

See the [code review policy](code-review.md) for Candela-specific correctness and merge criteria, the [ChatGPT review prompt](chatgpt-code-review-prompt.md) for a reusable independent review request, and the [review report template](templates/code-review-report.md) for recording findings against an exact PR head SHA.

## AI-assisted repository reviews

Repository-specific Codex review instructions are maintained in the root [AGENTS.md](../../AGENTS.md), with security review guidance in [SECURITY.md](../../SECURITY.md). The full human and AI review policy is in [code-review.md](code-review.md), with a reusable [ChatGPT review prompt](chatgpt-code-review-prompt.md) and [review report template](templates/code-review-report.md).
