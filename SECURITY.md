# Security Policy

## Supported versions

Candela is in early development. Security fixes are currently provided on the default development branch. Supported release branches will be listed after stable releases begin.

## Reporting a vulnerability

Do not report vulnerabilities in public issues. Use GitHub's private vulnerability reporting feature in the repository Security tab. If that feature is unavailable, contact the project lead privately through the maintainer GitHub profile. Include impact, reproduction steps, affected versions and configurations, and suggested mitigation. Please allow maintainers time to investigate and coordinate disclosure.

## Scope

Reports may include memory safety, denial of service, unsafe input handling, dependency vulnerabilities, and unintended data exposure. The crate forbids unsafe Rust at the crate root. Reports involving unsafe dependencies or attempts to weaken this policy are in scope.

## Known dependency advisory exceptions

- **RUSTSEC-2024-0429 / GHSA-wrw7-89jp-8q8g — glib 0.18.x (moderate).** Dioxus Desktop's Linux backend brings in gtk-rs 0.18 through tao/wry, which constrains glib to the affected 0.18 line. The upstream fix is glib 0.20.0; forcing that version into the gtk-rs 0.18 graph is not semver-compatible. The affected API is `VariantStrIter`; a source scan of the resolved Rust registry dependencies found no call sites outside glib's own declaration/implementation. This is a documented residual dependency risk, not a claim that the dependency is patched. The exact advisory is allowlisted in `deny.toml` and the GitHub Dependency Review workflow so other advisories remain blocking. Re-evaluate and remove both exceptions as soon as Dioxus/wry adopts gtk-rs 0.20 or newer.
- **RUSTSEC-2026-0097 / GHSA-cq8v-f236-94qc — rand 0.7.3 (low).** The lockfile includes this crate only through the build-time chain `phf_generator → phf_codegen → selectors → kuchikiki → wry`; it is not a runtime dependency of the example. The vulnerable behavior requires both `log` and `thread_rng` features plus a custom logger that calls `rand::rng()` during reseeding. The resolved feature tree enables neither `log` nor `thread_rng`, and a source scan found no calls to `rand::thread_rng()` or `rand::rng()` in the resolved registry sources. This exact low-severity advisory is allowlisted for dependency review; all other advisories remain blocking. Re-evaluate when the upstream Wry/HTML parser build-dependency chain no longer pulls rand 0.7.x.

These are explicit, narrowly scoped exceptions for the Dioxus Desktop dependency graph; they are not general waivers for glib or rand. Remove each exception when its upstream dependency chain can resolve to a patched version.

## Automated code-review guidance

Automated reviewers (including Codex) should use this policy when inspecting changes that may affect security:

- Treat the crate-level prohibition on unsafe Rust as a security invariant. Flag attempts to weaken it, newly introduced unsafe code, or dependencies whose unsafe behavior creates a credible memory-safety risk.
- Inspect untrusted data boundaries, validation of timestamps and numeric values, allocation/iteration limits, integer overflow, panic/abort paths, and denial-of-service risks from adversarial or unusually large inputs.
- Review dependency and build changes for provenance, known advisories, license/policy violations, feature activation, and unnecessary attack surface. Verify findings against current lockfile/configuration and available audit results.
- Consider unintended disclosure through logs, diagnostics, examples, serialization, or error messages. Do not assume financial chart data is public or non-sensitive.
- Report only reproducible, actionable security findings with affected code, preconditions, impact, and mitigation. Distinguish exploitable vulnerabilities from hardening suggestions and speculative concerns.
- Do not attempt exploitation against live systems, access secrets, exfiltrate data, or include weaponized proof-of-concept details in public PR comments. Follow the private reporting process above for vulnerabilities that should not be disclosed publicly.
- Security review does not replace dependency-audit CI, dependency review, tests, or maintainer triage. Check results for the exact PR head and state unavailable evidence explicitly.
