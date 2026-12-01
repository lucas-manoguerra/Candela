# ADR 0002: ICU4X for locale-aware formatting

- Status: accepted

## Context

Financial charts must format dates, times, numbers, and labels consistently across locales. Hand-written locale branches are incomplete and difficult to maintain.

## Decision

Use ICU4X as the localization engine for locale-aware date and time formatting. Locale identifiers follow BCP 47. UTC remains explicit in the chart time model; local time-zone conversion is not implicit.

## Consequences

- ICU4X is a core dependency.
- Locale behavior is tested with representative scripts and hour-cycle preferences.
- Dependency upgrades require review of MSRV, data coverage, and binary-size impact.
- Host callbacks remain available for application-specific formatting.