# Time and localization

Candela uses ICU4X for locale-aware date and time formatting.

## Time representation

- Market timestamps are normalized to UTC milliseconds internally where the chart model requires a shared instant domain.
- Public time types distinguish UTC timestamps from calendar business days.
- Time-zone conversion must be explicit; the chart core must not silently depend on the host machine's local time zone.
- Logical time indices are separate from wall-clock timestamps.

## Locale representation

Locale identifiers use BCP 47 language tags and are parsed through ICU4X. English is the canonical documentation language; localized labels are generated from locale data rather than hard-coded language branches.

## Runtime formatters

Hosts may supply callbacks for time, price, percentage, and batched tick formatting. Callback revisions are part of cache invalidation so a host can change formatting without rebuilding structural chart state.

## Dependencies

ICU4X is a deliberate core dependency because locale correctness is part of chart behavior, not a renderer-specific concern. Changes to ICU4X versions or enabled data features require explicit review of binary size, locale coverage, and MSRV.