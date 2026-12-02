use std::collections::BTreeMap;

use candela_chart::{histogram::HistogramPoint, series::CandlestickPoint, time_point::TimePoint};
use futures_util::StreamExt;
use reqwest::Client;
use serde::Deserialize;
use serde_json::Value;
use tokio::{
    sync::mpsc::UnboundedSender,
    time::{Duration, Instant, sleep},
};
use tokio_tungstenite::connect_async;

const REST_BASE: &str = "https://data-api.binance.vision";
const STREAM_BASE: &str = "wss://data-stream.binance.vision/ws";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const HISTORY_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_PENDING_STREAM_UPDATES: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Interval {
    OneMinute,
    ThreeMinutes,
    FiveMinutes,
    FifteenMinutes,
    ThirtyMinutes,
    OneHour,
    TwoHours,
    FourHours,
    OneDay,
    OneWeek,
}

impl Interval {
    pub const ALL: [Self; 10] = [
        Self::OneMinute,
        Self::ThreeMinutes,
        Self::FiveMinutes,
        Self::FifteenMinutes,
        Self::ThirtyMinutes,
        Self::OneHour,
        Self::TwoHours,
        Self::FourHours,
        Self::OneDay,
        Self::OneWeek,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OneMinute => "1m",
            Self::ThreeMinutes => "3m",
            Self::FiveMinutes => "5m",
            Self::FifteenMinutes => "15m",
            Self::ThirtyMinutes => "30m",
            Self::OneHour => "1h",
            Self::TwoHours => "2h",
            Self::FourHours => "4h",
            Self::OneDay => "1d",
            Self::OneWeek => "1w",
        }
    }

    pub const fn duration_ms(self) -> i64 {
        match self {
            Self::OneMinute => 60_000,
            Self::ThreeMinutes => 180_000,
            Self::FiveMinutes => 300_000,
            Self::FifteenMinutes => 900_000,
            Self::ThirtyMinutes => 1_800_000,
            Self::OneHour => 3_600_000,
            Self::TwoHours => 7_200_000,
            Self::FourHours => 14_400_000,
            Self::OneDay => 86_400_000,
            Self::OneWeek => 604_800_000,
        }
    }
}

impl std::fmt::Display for Interval {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarketCandle {
    pub open_time_ms: i64,
    pub close_time_ms: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

impl MarketCandle {
    pub fn to_chart_points(
        &self,
        interval: Interval,
    ) -> Option<(CandlestickPoint, HistogramPoint)> {
        let close_exclusive = self.close_time_ms.checked_add(1)?;
        let time = TimePoint::new(self.open_time_ms, close_exclusive, interval.duration_ms())?;
        let candle =
            CandlestickPoint::new(time, self.open, self.high, self.low, self.close).ok()?;
        let volume = HistogramPoint::new(time, self.volume).ok()?;
        Some((candle, volume))
    }
}

/// Merges a REST history snapshot with locally held candles, de-duplicates timestamps,
/// sorts by open time, and keeps the newest 500 candles.
pub fn merge_history(existing: &mut Vec<MarketCandle>, incoming: Vec<MarketCandle>) {
    let mut by_open_time = BTreeMap::new();
    for candle in existing.drain(..) {
        by_open_time.insert(candle.open_time_ms, candle);
    }
    for candle in incoming {
        by_open_time.insert(candle.open_time_ms, candle);
    }
    let skip = by_open_time.len().saturating_sub(500);
    *existing = by_open_time.into_values().skip(skip).collect();
}

#[derive(Debug, Clone)]
pub enum MarketEvent {
    Historical(Vec<MarketCandle>),
    Update(MarketCandle),
    Status(String),
    Error(String),
}

#[derive(Debug, Deserialize)]
struct StreamEvent {
    k: StreamKline,
}

#[derive(Debug, Deserialize)]
struct StreamKline {
    #[serde(rename = "t")]
    open_time_ms: i64,
    #[serde(rename = "T")]
    close_time_ms: i64,
    #[serde(rename = "o")]
    open: String,
    #[serde(rename = "h")]
    high: String,
    #[serde(rename = "l")]
    low: String,
    #[serde(rename = "c")]
    close: String,
    #[serde(rename = "v")]
    volume: String,
}

impl TryFrom<StreamKline> for MarketCandle {
    type Error = String;

    fn try_from(raw: StreamKline) -> Result<Self, Self::Error> {
        let parse = |name: &str, value: String| {
            value
                .parse::<f64>()
                .map_err(|_| format!("invalid {name} value"))
        };
        let candle = Self {
            open_time_ms: raw.open_time_ms,
            close_time_ms: raw.close_time_ms,
            open: parse("open", raw.open)?,
            high: parse("high", raw.high)?,
            low: parse("low", raw.low)?,
            close: parse("close", raw.close)?,
            volume: parse("volume", raw.volume)?,
        };
        validate_candle(&candle)?;
        Ok(candle)
    }
}

fn validate_candle(candle: &MarketCandle) -> Result<(), String> {
    if candle.open_time_ms < 0 || candle.close_time_ms < candle.open_time_ms {
        return Err("invalid candle timestamps".to_owned());
    }
    if ![
        candle.open,
        candle.high,
        candle.low,
        candle.close,
        candle.volume,
    ]
    .iter()
    .all(|value| value.is_finite())
    {
        return Err("candle contains a non-finite number".to_owned());
    }
    if candle.volume < 0.0
        || candle.low > candle.high
        || candle.open < candle.low
        || candle.open > candle.high
        || candle.close < candle.low
        || candle.close > candle.high
    {
        return Err("candle OHLCV values are inconsistent".to_owned());
    }
    Ok(())
}

fn parse_stream_message(text: &str) -> Result<MarketCandle, String> {
    let event = serde_json::from_str::<StreamEvent>(text).map_err(|error| error.to_string())?;
    MarketCandle::try_from(event.k)
}

fn parse_rest_rows(value: Value) -> Result<Vec<MarketCandle>, String> {
    let rows = value
        .as_array()
        .ok_or_else(|| "Binance returned a non-array kline response".to_owned())?;
    rows.iter()
        .map(|row| {
            let fields = row
                .as_array()
                .ok_or_else(|| "invalid kline row".to_owned())?;
            if fields.len() < 7 {
                return Err("kline row has too few fields".to_owned());
            }
            let integer = |index: usize| {
                fields[index]
                    .as_i64()
                    .ok_or_else(|| format!("invalid integer field {index}"))
            };
            let number = |index: usize| {
                fields[index]
                    .as_str()
                    .ok_or_else(|| format!("invalid numeric field {index}"))?
                    .parse::<f64>()
                    .map_err(|_| format!("invalid numeric field {index}"))
            };
            let candle = MarketCandle {
                open_time_ms: integer(0)?,
                open: number(1)?,
                high: number(2)?,
                low: number(3)?,
                close: number(4)?,
                volume: number(5)?,
                close_time_ms: integer(6)?,
            };
            validate_candle(&candle)?;
            Ok(candle)
        })
        .collect()
}

async fn fetch_historical(
    client: &Client,
    symbol: &str,
    interval: Interval,
) -> Result<Vec<MarketCandle>, String> {
    let response = tokio::time::timeout(
        HISTORY_TIMEOUT,
        client
            .get(format!("{REST_BASE}/api/v3/klines"))
            .query(&[
                ("symbol", symbol),
                ("interval", interval.as_str()),
                ("limit", "500"),
            ])
            .send(),
    )
    .await
    .map_err(|_| "historical request timed out".to_owned())?
    .map_err(|error| format!("historical request failed: {error}"))?
    .error_for_status()
    .map_err(|error| format!("Binance REST error: {error}"))?;
    let value = tokio::time::timeout(HISTORY_TIMEOUT, response.json::<Value>())
        .await
        .map_err(|_| "historical response body timed out".to_owned())?
        .map_err(|error| format!("invalid Binance response: {error}"))?;
    parse_rest_rows(value)
}

async fn send_history_snapshot(
    client: &Client,
    symbol: &str,
    interval: Interval,
    sender: &UnboundedSender<MarketEvent>,
) -> Result<(), String> {
    let candles = fetch_historical(client, symbol, interval).await?;
    sender
        .send(MarketEvent::Historical(candles))
        .map_err(|_| "market feed receiver closed".to_owned())
}

fn flush_pending_updates(
    sender: &UnboundedSender<MarketEvent>,
    pending: &mut BTreeMap<i64, MarketCandle>,
) {
    for (_, candle) in std::mem::take(pending) {
        if sender.send(MarketEvent::Update(candle)).is_err() {
            break;
        }
    }
}

fn spawn_history_snapshot(
    client: &Client,
    symbol: &str,
    interval: Interval,
    sender: &UnboundedSender<MarketEvent>,
) -> tokio::task::JoinHandle<Result<(), String>> {
    let client = client.clone();
    let symbol = symbol.to_owned();
    let sender = sender.clone();
    tokio::spawn(async move { send_history_snapshot(&client, &symbol, interval, &sender).await })
}

fn retry_schedule(current_seconds: u64, connected_for: Duration) -> (u64, u64) {
    if connected_for >= Duration::from_secs(30) {
        (1, 1)
    } else {
        (current_seconds, (current_seconds * 2).min(30))
    }
}

/// Subscribes to the public Binance kline stream, then loads 500 historical candles.
/// Retries failed history snapshots, backfills after reconnects, and uses capped backoff.
pub async fn run_market_feed(
    symbol: String,
    interval: Interval,
    sender: UnboundedSender<MarketEvent>,
) {
    let client = Client::new();
    let stream_url = format!(
        "{STREAM_BASE}/{}@kline_{}",
        symbol.to_ascii_lowercase(),
        interval.as_str()
    );
    let mut retry_seconds = 1_u64;
    // Subscribe first, then fetch history so the WebSocket buffers updates while REST loads.
    // The same retry path handles initial REST failures and reconnect backfills.
    let mut backfill_on_reconnect = true;
    loop {
        if sender.is_closed() {
            return;
        }

        let mut connected_for = Duration::ZERO;
        match tokio::time::timeout(CONNECT_TIMEOUT, connect_async(&stream_url)).await {
            Err(_) => {
                backfill_on_reconnect = true;
                let _ = sender.send(MarketEvent::Error(format!(
                    "Binance WebSocket connection timed out after {}s",
                    CONNECT_TIMEOUT.as_secs()
                )));
                // A WebSocket timeout does not imply that the independent REST
                // endpoint is unavailable. Keep historical data visible during
                // a streaming outage, just as for an explicit connection error.
                if let Err(history_error) =
                    send_history_snapshot(&client, &symbol, interval, &sender).await
                {
                    let _ = sender.send(MarketEvent::Error(format!(
                        "history request failed while reconnecting: {history_error}"
                    )));
                }
            }
            Ok(Ok((socket, _))) => {
                let mut next_backfill_attempt = Instant::now() + Duration::from_secs(10);
                let mut history_task =
                    Some(spawn_history_snapshot(&client, &symbol, interval, &sender));
                // Updates received during a REST snapshot must follow its Historical
                // event in the channel, otherwise an older snapshot can overwrite live data.
                let mut pending_stream_updates = BTreeMap::new();
                let stream_started_at = Instant::now();
                let (_, mut stream) = socket.split();
                loop {
                    if sender.is_closed() {
                        return;
                    }
                    tokio::select! {
                        result = async {
                            history_task.as_mut().expect("history task is present").await
                        }, if history_task.is_some() => {
                            history_task = None;
                            match result {
                                Ok(Ok(())) => {
                                    backfill_on_reconnect = false;
                                    let _ = sender.send(MarketEvent::Status(format!(
                                        "Live | {symbol} | {interval}"
                                    )));
                                }
                                Ok(Err(error)) => {
                                    if sender.is_closed() { return; }
                                    let _ = sender.send(MarketEvent::Error(format!(
                                        "history refresh failed: {error}"
                                    )));
                                    backfill_on_reconnect = true;
                                }
                                Err(error) => {
                                    let _ = sender.send(MarketEvent::Error(format!(
                                        "history refresh task failed: {error}"
                                    )));
                                    backfill_on_reconnect = true;
                                }
                            }
                            // The snapshot task sends Historical before completing. Flush
                            // updates received during the request only after that event.
                            flush_pending_updates(&sender, &mut pending_stream_updates);
                            // Schedule the next retry from completion, never from request start.
                            next_backfill_attempt = Instant::now() + Duration::from_secs(10);
                        }
                        _ = tokio::time::sleep_until(next_backfill_attempt),
                            if backfill_on_reconnect && history_task.is_none() => {
                            history_task = Some(spawn_history_snapshot(&client, &symbol, interval, &sender));
                        }
                        message = stream.next() => {
                            let Some(message) = message else { break; };
                            match message {
                                Ok(tokio_tungstenite::tungstenite::Message::Text(text)) => {
                                    match parse_stream_message(text.as_ref()) {
                                        Ok(candle) => {
                                            if history_task.is_some() {
                                                pending_stream_updates.insert(candle.open_time_ms, candle);
                                                while pending_stream_updates.len() > MAX_PENDING_STREAM_UPDATES {
                                                    if let Some(oldest) = pending_stream_updates.keys().next().copied() {
                                                        pending_stream_updates.remove(&oldest);
                                                    }
                                                }
                                            } else if sender.send(MarketEvent::Update(candle)).is_err() {
                                                return;
                                            }
                                        }
                                        Err(error) => {
                                            let _ = sender.send(MarketEvent::Error(format!(
                                                "invalid stream event: {error}"
                                            )));
                                        }
                                    }
                                }
                                Ok(tokio_tungstenite::tungstenite::Message::Close(_)) => break,
                                Err(error) => {
                                    let _ = sender.send(MarketEvent::Status(format!(
                                        "Stream interrupted: {error}"
                                    )));
                                    break;
                                }
                                _ => {}
                            }
                        }
                    }
                }
                // A snapshot belongs to this WebSocket connection. Detach would let
                // its late Historical event race with the next connection's snapshot.
                if let Some(task) = history_task.take() {
                    task.abort();
                }
                // Preserve any stream updates buffered while the aborted snapshot ran.
                flush_pending_updates(&sender, &mut pending_stream_updates);
                connected_for = stream_started_at.elapsed();
                backfill_on_reconnect = true;
            }
            Ok(Err(error)) => {
                backfill_on_reconnect = true;
                let _ = sender.send(MarketEvent::Status(format!(
                    "WebSocket unavailable: {error}"
                )));
                // REST is independent of the WebSocket endpoint. Keep the chart
                // populated even while Binance's streaming endpoint is unavailable.
                if let Err(history_error) =
                    send_history_snapshot(&client, &symbol, interval, &sender).await
                {
                    let _ = sender.send(MarketEvent::Error(format!(
                        "history request failed while reconnecting: {history_error}"
                    )));
                }
            }
        }

        if sender.is_closed() {
            return;
        }
        let (delay_seconds, next_retry_seconds) = retry_schedule(retry_seconds, connected_for);
        let _ = sender.send(MarketEvent::Status(format!(
            "Reconnecting in {delay_seconds}s..."
        )));
        for _ in 0..delay_seconds {
            sleep(Duration::from_secs(1)).await;
            if sender.is_closed() {
                return;
            }
        }
        retry_seconds = next_retry_seconds;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_candle(open_time_ms: i64, close: f64) -> MarketCandle {
        MarketCandle {
            open_time_ms,
            close_time_ms: open_time_ms + 59_999,
            open: close,
            high: close + 1.0,
            low: close - 1.0,
            close,
            volume: 1.0,
        }
    }

    #[test]
    fn history_merge_fills_gaps_and_prefers_refreshed_duplicates() {
        let mut existing = vec![
            test_candle(1, 10.0),
            test_candle(2, 20.0),
            test_candle(4, 40.0),
        ];
        merge_history(
            &mut existing,
            vec![
                test_candle(2, 22.0),
                test_candle(3, 30.0),
                test_candle(5, 50.0),
            ],
        );
        assert_eq!(
            existing
                .iter()
                .map(|candle| candle.open_time_ms)
                .collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5]
        );
        assert_eq!(existing[1].close, 22.0);
    }

    #[test]
    fn history_merge_keeps_only_the_newest_500_candles() {
        let mut existing = (0..400)
            .map(|time| test_candle(time, time as f64))
            .collect();
        let incoming = (300..800)
            .map(|time| test_candle(time, time as f64))
            .collect();
        merge_history(&mut existing, incoming);
        assert_eq!(existing.len(), 500);
        assert_eq!(existing.first().unwrap().open_time_ms, 300);
        assert_eq!(existing.last().unwrap().open_time_ms, 799);
    }

    #[test]
    fn pending_stream_updates_are_flushed_after_the_history_event() {
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        sender
            .send(MarketEvent::Historical(vec![test_candle(1, 10.0)]))
            .unwrap();
        let mut pending = BTreeMap::new();
        pending.insert(2, test_candle(2, 20.0));
        flush_pending_updates(&sender, &mut pending);
        assert!(matches!(
            receiver.try_recv(),
            Ok(MarketEvent::Historical(_))
        ));
        assert!(
            matches!(receiver.try_recv(), Ok(MarketEvent::Update(candle)) if candle.open_time_ms == 2)
        );
        assert!(receiver.try_recv().is_err());
    }

    #[test]
    fn short_lived_connections_keep_exponential_backoff() {
        assert_eq!(retry_schedule(1, Duration::from_secs(2)), (1, 2));
        assert_eq!(retry_schedule(2, Duration::from_secs(5)), (2, 4));
        assert_eq!(retry_schedule(30, Duration::from_secs(1)), (30, 30));
    }

    #[test]
    fn stable_connections_reset_backoff() {
        assert_eq!(retry_schedule(30, Duration::from_secs(30)), (1, 1));
        assert_eq!(retry_schedule(8, Duration::from_secs(45)), (1, 1));
    }

    #[test]
    fn interval_codes_and_durations_are_stable() {
        assert_eq!(Interval::OneMinute.as_str(), "1m");
        assert_eq!(Interval::OneHour.duration_ms(), 3_600_000);
        assert_eq!(Interval::OneWeek.duration_ms(), 604_800_000);
    }

    #[test]
    fn parses_binance_rest_kline_shape() {
        let value = serde_json::json!([[1, "100.0", "105.0", "99.0", "103.0", "42.5", 59_999]]);
        let candles = parse_rest_rows(value).unwrap();
        assert_eq!(candles.len(), 1);
        assert_eq!(candles[0].open, 100.0);
        assert_eq!(candles[0].volume, 42.5);
    }

    #[test]
    fn rejects_incoherent_rest_ohlc() {
        let value = serde_json::json!([[1, "100", "90", "95", "98", "1", 59_999]]);
        assert!(parse_rest_rows(value).is_err());
    }

    #[test]
    fn parses_live_binance_kline_event() {
        let event = r#"{"e":"kline","k":{"t":60000,"T":119999,"o":"100","h":"105","l":"99","c":"103","v":"7"}}"#;
        let candle = parse_stream_message(event).unwrap();
        assert_eq!(candle.open_time_ms, 60_000);
        assert_eq!(candle.close, 103.0);
        assert_eq!(candle.volume, 7.0);
    }

    #[test]
    fn rejects_non_finite_live_values() {
        let event = r#"{"e":"kline","k":{"t":60000,"T":119999,"o":"100","h":"105","l":"99","c":"NaN","v":"7"}}"#;
        assert!(parse_stream_message(event).is_err());
    }

    #[test]
    fn converts_market_candle_to_candela_points() {
        let candle = MarketCandle {
            open_time_ms: 60_000,
            close_time_ms: 119_999,
            open: 100.0,
            high: 105.0,
            low: 99.0,
            close: 103.0,
            volume: 7.0,
        };
        let (ohlc, volume) = candle.to_chart_points(Interval::OneMinute).unwrap();
        assert_eq!(ohlc.timestamp_ms(), 60_000);
        assert_eq!(ohlc.high(), 105.0);
        assert_eq!(volume.value(), 7.0);
    }
}
