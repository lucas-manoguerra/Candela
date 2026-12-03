# Public chart facade

The high-level API starts with a single Chart owner. It creates the model with defaults and allocates all series identities internally.

~~~rust
use candela_chart::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let chart = Chart::new();

    let candles = chart.add_candlestick_series()?;
    let volume = chart.add_histogram_series()?;

    let interval = TimePoint::new(1_735_689_600_000, 1_735_689_660_000, 60_000)
        .expect("valid time interval");

    candles.set_data([CandlestickPoint::new(
        interval, 100.0, 105.0, 98.0, 103.0,
    ).expect("valid candlestick point")])?;

    volume.set_data([HistogramPoint::new(interval, 12_500.0).expect("valid histogram point")])?;

    candles.update(CandlestickPoint::new(
        TimePoint::new(1_735_689_660_000, 1_735_689_720_000, 60_000)
            .expect("valid time interval"),
        103.0, 107.0, 102.0, 106.0,
    ).expect("valid candlestick point"))?;

    assert_eq!(candles.len()?, 2);
    assert_eq!(volume.len()?, 1);

    Ok(())
}
~~~

## Ownership and lifecycle

- Chart clones share one chart state; they are not deep copies.
- Series handles are typed, opaque, clonable, and weakly owned. They do not keep the chart alive.
- Removing a series invalidates every clone of its handle.
- Chart::remove is idempotent, releases the model state, and invalidates all series handles.
- Dropping the final Chart owner invalidates all outstanding series handles.
- Chart and its initial series handles are Send + Sync. Operations on one chart are serialized internally.
- No lock guard, internal reference, or SeriesId is exposed.

## Data operations

- set_data replaces the complete series history using the existing model validation. Current model behavior sorts observations by timestamp and rejects duplicate timestamps atomically.
- update replaces the latest observation when timestamps match, appends a newer observation, and rejects an older timestamp.
- data returns an owned copy. len and is_empty return scalar queries.
- Model and series errors are returned as ChartError.

## Current scope and known gaps

This first facade increment supports Candlestick and Histogram only. It does not yet provide chart-wide or series styling options, event subscriptions, renderer snapshots, or the remaining four built-in series (Bar, Line, Area, Baseline). Those are separate increments and must preserve the facade ownership contract.

The current set_data sorting behavior is an existing Candela model behavior; its exact compatibility with Lightweight Charts v5.3.0 input-order validation remains a parity item to verify before claiming equivalence.
