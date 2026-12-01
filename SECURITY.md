# Security Policy

## Supported versions

Candela is in early development. Security fixes are currently provided on the default development branch. Supported release branches will be listed after stable releases begin.

## Reporting a vulnerability

Do not report vulnerabilities in public issues. Use GitHub's private vulnerability reporting feature in the repository Security tab. If that feature is unavailable, contact the project lead privately through the maintainer GitHub profile. Include impact, reproduction steps, affected versions and configurations, and suggested mitigation. Please allow maintainers time to investigate and coordinate disclosure.

## Scope

Reports may include memory safety, denial of service, unsafe input handling, dependency vulnerabilities, and unintended data exposure. The crate forbids unsafe Rust at the crate root. Reports involving unsafe dependencies or attempts to weaken this policy are in scope.
