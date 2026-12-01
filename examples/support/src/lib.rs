use candela_chart::{histogram::HistogramPoint, series::CandlestickPoint, time_point::TimePoint};
use futures_util::StreamExt;
use reqwest::Client;
use serde::Deserialize;
use serde_json::Value;
use tokio::{
    sync::mpsc::UnboundedSender,
    time::{Duration, sleep},
};
use tokio_tungstenite::connect_async;

const REST_BASE: &str = "https://data-api.binance.vision";
const STREAM_BASE: &str = "wss://data-stream.binance.vision/ws";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug)]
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
    let response = client
        .get(format!("{REST_BASE}/api/v3/klines"))
        .query(&[
            ("symbol", symbol),
            ("interval", interval.as_str()),
            ("limit", "500"),
        ])
        .send()
        .await
        .map_err(|error| format!("historical request failed: {error}"))?
        .error_for_status()
        .map_err(|error| format!("Binance REST error: {error}"))?;
    let value = response
        .json::<Value>()
        .await
        .map_err(|error| format!("invalid Binance response: {error}"))?;
    parse_rest_rows(value)
}

/// Loads 500 historical candles, then follows the public Binance kline stream.
/// Reconnects with capped exponential backoff until the task is aborted or its receiver closes.
pub async fn run_market_feed(
    symbol: String,
    interval: Interval,
    sender: UnboundedSender<MarketEvent>,
) {
    let client = Client::new();
    match fetch_historical(&client, &symbol, interval).await {
        Ok(candles) => {
            if sender.send(MarketEvent::Historical(candles)).is_err() {
                return;
            }
        }
        Err(error) => {
            let _ = sender.send(MarketEvent::Error(error));
        }
    }

    let stream_url = format!(
        "{STREAM_BASE}/{}@kline_{}",
        symbol.to_ascii_lowercase(),
        interval.as_str()
    );
    let mut retry_seconds = 1_u64;
    loop {
        if sender.is_closed() {
            return;
        }
        match connect_async(&stream_url).await {
            Ok((socket, _)) => {
                retry_seconds = 1;
                let _ = sender.send(MarketEvent::Status(format!("Live · {symbol} · {interval}")));
                let (_, mut stream) = socket.split();
                while let Some(message) = stream.next().await {
                    match message {
                        Ok(tokio_tungstenite::tungstenite::Message::Text(text)) => {
                            match parse_stream_message(text.as_ref()) {
                                Ok(candle) => {
                                    if sender.send(MarketEvent::Update(candle)).is_err() {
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
                            let _ = sender
                                .send(MarketEvent::Status(format!("Stream interrupted: {error}")));
                            break;
                        }
                        _ => {}
                    }
                }
            }
            Err(error) => {
                let _ = sender.send(MarketEvent::Status(format!(
                    "WebSocket unavailable: {error}"
                )));
            }
        }
        let _ = sender.send(MarketEvent::Status(format!(
            "Reconnecting in {retry_seconds}s…"
        )));
        sleep(Duration::from_secs(retry_seconds)).await;
        retry_seconds = (retry_seconds * 2).min(30);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
