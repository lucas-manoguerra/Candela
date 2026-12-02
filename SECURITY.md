# Security Policy

## Supported versions

Candela is in early development. Security fixes are currently provided on the default development branch. Supported release branches will be listed after stable releases begin.

## Reporting a vulnerability

Do not report vulnerabilities in public issues. Use GitHub's private vulnerability reporting feature in the repository Security tab. If that feature is unavailable, contact the project lead privately through the maintainer GitHub profile. Include impact, reproduction steps, affected versions and configurations, and suggested mitigation. Please allow maintainers time to investigate and coordinate disclosure.

## Scope

Reports may include memory safety, denial of service, unsafe input handling, dependency vulnerabilities, and unintended data exposure. The crate forbids unsafe Rust at the crate root. Reports involving unsafe dependencies or attempts to weaken this policy are in scope.

## Known transitive dependency advisory exceptions

- **RUSTSEC-2024-0429 / GHSA-wrw7-89jp-8q8g — glib 0.18.5 (moderate).** The package remains in the Dioxus Desktop Linux GTK/WebKit dependency graph through gtk-rs 0.18. The upstream fix is glib 0.20, which is incompatible with the current gtk-rs 0.18 line. The affected API is `VariantStrIter`; a source scan found no call sites outside glib itself. GitHub Dependency Review reports this locked package, so this exact GHSA is narrowly allowlisted there and in `deny.toml`. This is a residual Linux dependency risk, not a claim that the dependency is patched. Remove the exception when Dioxus/wry adopts gtk-rs 0.20+.
- **RUSTSEC-2026-0097 — rand 0.7.3 (low).** This remains in Wry's build-time chain `phf_generator → phf_codegen → selectors → kuchikiki → wry`; it is not a runtime dependency of the example. The vulnerable behavior requires the `log` and `thread_rng` features plus a custom logger calling `rand::rng()`; neither feature is enabled and no such call sites exist in resolved sources. It is ignored only in `deny.toml` to account for the locked build-time package; GitHub Dependency Review does not currently report it in the PR comparison, and it is not allowlisted there. Re-evaluate when the upstream HTML-parser chain no longer pulls rand 0.7.x.

All other dependency advisories remain blocking. Revalidate these exceptions against the lockfile and active feature graph whenever Dioxus, Wry, or platform dependencies change.

## Automated code-review guidance

Automated reviewers (including Codex) should use this policy when inspecting changes that may affect security:

- Treat the crate-level prohibition on unsafe Rust as a security invariant. Flag attempts to weaken it, newly introduced unsafe code, or dependencies whose unsafe behavior creates a credible memory-safety risk.
- Inspect untrusted data boundaries, validation of timestamps and numeric values, allocation/iteration limits, integer overflow, panic/abort paths, and denial-of-service risks from adversarial or unusually large inputs.
- Review dependency and build changes for provenance, known advisories, license/policy violations, feature activation, and unnecessary attack surface. Verify findings against current lockfile/configuration and available audit results.
- Consider unintended disclosure through logs, diagnostics, examples, serialization, or error messages. Do not assume financial chart data is public or non-sensitive.
- Report only reproducible, actionable security findings with affected code, preconditions, impact, and mitigation. Distinguish exploitable vulnerabilities from hardening suggestions and speculative concerns.
- Do not attempt exploitation against live systems, access secrets, exfiltrate data, or include weaponized proof-of-concept details in public PR comments. Follow the private reporting process above for vulnerabilities that should not be disclosed publicly.
- Security review does not replace dependency-audit CI, dependency review, tests, or maintainer triage. Check results for the exact PR head and state unavailable evidence explicitly.
