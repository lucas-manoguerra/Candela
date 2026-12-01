use std::pin::Pin;

use candela_chart::{
    ChartModel, ChartScene, ChartSceneConfig, RenderColor,
    histogram::HistogramSeries,
    layout::ChartLayout,
    scene::RenderLayer,
    series::{CandlestickSeries, SeriesId},
};
use candela_example_support::{
    Interval, MarketCandle, MarketEvent, merge_history, run_market_feed,
};
use futures_util::{Stream, stream};
use iced::widget::canvas::{self, Frame, Path, Program, Stroke};
use iced::{
    Alignment, Color, Element, Font, Length, Point, Rectangle, Renderer, Size, Subscription, Theme,
    alignment::Vertical,
    mouse,
    widget::text::Alignment as TextAlignment,
    widget::{column, container, pick_list, row, text},
};

const SYMBOLS: [&str; 5] = ["BTCUSDT", "ETHUSDT", "SOLUSDT", "BNBUSDT", "XRPUSDT"];
const CANDLE_SERIES: SeriesId = SeriesId::new(1);
const VOLUME_SERIES: SeriesId = SeriesId::new(2);

#[derive(Debug, Clone)]
enum Message {
    SymbolChanged(String),
    IntervalChanged(Interval),
    Market(MarketEvent),
}

struct TradingExample {
    symbol: String,
    interval: Interval,
    candles: Vec<MarketCandle>,
    status: String,
}

impl TradingExample {
    fn new() -> Self {
        Self {
            symbol: "BTCUSDT".to_owned(),
            interval: Interval::OneMinute,
            candles: Vec::new(),
            status: "Connecting to Binance...".to_owned(),
        }
    }

    fn update(&mut self, message: Message) -> iced::Task<Message> {
        match message {
            Message::SymbolChanged(symbol) => {
                if self.symbol != symbol {
                    self.symbol = symbol;
                    self.candles.clear();
                    self.status = format!("Loading {} | {}...", self.symbol, self.interval);
                }
            }
            Message::IntervalChanged(interval) => {
                if self.interval != interval {
                    self.interval = interval;
                    self.candles.clear();
                    self.status = format!("Loading {} | {}...", self.symbol, self.interval);
                }
            }
            Message::Market(MarketEvent::Historical(candles)) => {
                merge_history(&mut self.candles, candles);
                self.status = format!("{} candles | waiting for live stream", self.candles.len());
            }
            Message::Market(MarketEvent::Update(candle)) => {
                if let Some(last) = self.candles.last_mut() {
                    if last.open_time_ms == candle.open_time_ms {
                        *last = candle;
                    } else if candle.open_time_ms > last.open_time_ms {
                        self.candles.push(candle);
                    }
                } else {
                    self.candles.push(candle);
                }
                if self.candles.len() > 500 {
                    self.candles.remove(0);
                }
            }
            Message::Market(MarketEvent::Status(status)) => self.status = status,
            Message::Market(MarketEvent::Error(error)) => self.status = error,
        }
        iced::Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::run_with((self.symbol.clone(), self.interval), market_feed)
    }

    fn view(&self) -> Element<'_, Message> {
        let toolbar = row![
            text("CANDELA").size(18),
            text("Symbol"),
            pick_list(SYMBOLS, Some(self.symbol.as_str()), |symbol: &str| {
                Message::SymbolChanged(symbol.to_owned())
            }),
            text("Timeframe"),
            pick_list(Interval::ALL, Some(self.interval), Message::IntervalChanged),
            text(&self.status).size(12),
        ]
        .align_y(Alignment::Center)
        .spacing(12)
        .padding(10)
        .width(Length::Fill);

        let chart = iced::widget::canvas(ChartCanvas {
            candles: self.candles.clone(),
            interval: self.interval,
            status: self.status.clone(),
        })
        .width(Length::Fill)
        .height(Length::Fill);

        let sidebar = container(text(""))
            .width(Length::Fixed(64.0))
            .height(Length::Fill)
            .style(|_theme: &Theme| container::Style {
                background: Some(Color::from_rgb(0.075, 0.098, 0.137).into()),
                ..Default::default()
            });

        let content = row![chart, sidebar]
            .spacing(0)
            .width(Length::Fill)
            .height(Length::Fill);

        container(
            column![toolbar, content]
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_theme: &Theme| container::Style {
            background: Some(Color::from_rgb(0.047, 0.067, 0.102).into()),
            ..Default::default()
        })
        .into()
    }
}

fn market_feed(data: &(String, Interval)) -> Pin<Box<dyn Stream<Item = Message> + Send>> {
    let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(run_market_feed(data.0.clone(), data.1, sender));
    Box::pin(stream::unfold(receiver, |mut receiver| async move {
        receiver
            .recv()
            .await
            .map(|event| (Message::Market(event), receiver))
    }))
}

struct ChartCanvas {
    candles: Vec<MarketCandle>,
    interval: Interval,
    status: String,
}

impl Program<Message> for ChartCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(
            Point::ORIGIN,
            bounds.size(),
            Color::from_rgb(0.047, 0.067, 0.102),
        );
        if self.candles.is_empty() {
            frame.fill_text(canvas::Text {
                content: if self.status.is_empty() {
                    "Waiting for Binance market data...".to_owned()
                } else {
                    self.status.clone()
                },
                position: Point::new(bounds.width * 0.5, bounds.height * 0.5),
                max_width: bounds.width - 24.0,
                color: Color::from_rgb(0.65, 0.69, 0.76),
                size: 14.0.into(),
                align_x: TextAlignment::Center,
                align_y: Vertical::Center,
                ..Default::default()
            });
            return vec![frame.into_geometry()];
        }

        let Some((series, overlay, layout)) =
            build_scene(&self.candles, self.interval, bounds.width, bounds.height)
        else {
            return vec![frame.into_geometry()];
        };
        paint_layer(&mut frame, &series, &overlay, &layout);
        vec![frame.into_geometry()]
    }
}

fn build_scene(
    candles: &[MarketCandle],
    interval: Interval,
    width: f32,
    height: f32,
) -> Option<(RenderLayer, RenderLayer, ChartLayout)> {
    let mut candle_series = CandlestickSeries::new(CANDLE_SERIES);
    let mut volume_series = HistogramSeries::new(VOLUME_SERIES);
    let mut candle_points = Vec::with_capacity(candles.len());
    let mut volume_points = Vec::with_capacity(candles.len());
    let mut min_price = f64::INFINITY;
    let mut max_price = f64::NEG_INFINITY;
    for candle in candles {
        if let Some((ohlc, volume)) = candle.to_chart_points(interval) {
            min_price = min_price.min(candle.low);
            max_price = max_price.max(candle.high);
            candle_points.push(ohlc);
            volume_points.push(volume);
        }
    }
    if candle_points.is_empty() {
        return None;
    }
    let logical_count = candle_points.len();
    candle_series.replace_all(candle_points).ok()?;
    volume_series.replace_all(volume_points).ok()?;

    let mut model = ChartModel::new();
    model.add_series(candle_series).ok()?;
    model.add_histogram_series(volume_series).ok()?;
    let layout = ChartLayout::compute(width as f64, height as f64);
    if !layout.is_valid() {
        return None;
    }
    model
        .horizontal_viewport_mut()
        .fit_content(logical_count, layout.plot_width());
    let padding = ((max_price - min_price).abs() * 0.04)
        .max(max_price.abs() * 0.0005)
        .max(0.000001);
    model
        .vertical_viewport_mut()
        .update_auto_range(min_price - padding, max_price + padding);
    let scene = ChartScene::from_model(
        &model,
        CANDLE_SERIES,
        VOLUME_SERIES,
        ChartSceneConfig {
            screen_width: width as f64,
            screen_height: height as f64,
            ..ChartSceneConfig::default()
        },
    )
    .ok()?;
    Some((
        scene.build_series_layer(&layout),
        scene.build_overlay_layer(&layout),
        layout,
    ))
}

fn paint_layer(
    frame: &mut Frame,
    series: &RenderLayer,
    overlay: &RenderLayer,
    layout: &ChartLayout,
) {
    for line in &overlay.grid_lines {
        stroke_line(
            frame,
            line.start_x,
            line.start_y,
            line.end_x,
            line.end_y,
            line.width,
            line.color,
        );
    }
    for candle in &series.candles {
        stroke_line(
            frame,
            candle.center_x,
            candle.high_y,
            candle.center_x,
            candle.low_y,
            candle.wick_width.max(1.0),
            candle.color,
        );
        let top = candle.open_y.min(candle.close_y);
        let bottom = candle.open_y.max(candle.close_y).max(top + 1.0);
        frame.fill_rectangle(
            Point::new(candle.center_x - candle.body_width.max(1.0) * 0.5, top),
            Size::new(candle.body_width.max(1.0), bottom - top),
            to_color(candle.color),
        );
    }
    for bar in &series.volume_bars {
        stroke_line(
            frame,
            bar.center_x,
            bar.base_y,
            bar.center_x,
            bar.base_y - bar.height,
            3.0,
            bar.color,
        );
    }
    for divider in &overlay.dividers {
        stroke_line(
            frame,
            divider.start_x,
            divider.start_y,
            divider.end_x,
            divider.end_y,
            divider.width,
            divider.color,
        );
    }
    for label in &overlay.price_axis_labels {
        draw_text(
            frame,
            &label.text,
            label.x,
            label.y,
            label.color,
            if label.right_aligned {
                TextAlignment::Right
            } else {
                TextAlignment::Left
            },
            Vertical::Center,
        );
    }
    for label in &overlay.time_axis_labels {
        draw_text(
            frame,
            &label.text,
            label.x,
            label.y,
            label.color,
            TextAlignment::Center,
            Vertical::Top,
        );
    }
    if let Some(marker) = &overlay.current_price_marker {
        stroke_line(
            frame,
            marker.line_start_x,
            marker.y,
            marker.line_end_x,
            marker.y,
            marker.line_width,
            marker.line_color,
        );
        frame.fill_rectangle(
            Point::new(marker.axis_marker_left, marker.axis_marker_top),
            Size::new(
                marker.axis_marker_right - marker.axis_marker_left,
                marker.axis_marker_bottom - marker.axis_marker_top,
            ),
            to_color(marker.color),
        );
        draw_text(
            frame,
            &marker.label,
            (marker.axis_marker_left + marker.axis_marker_right) * 0.5,
            (marker.axis_marker_top + marker.axis_marker_bottom) * 0.5,
            RenderColor {
                red: 255,
                green: 255,
                blue: 255,
                alpha: 255,
            },
            TextAlignment::Center,
            Vertical::Center,
        );
    }
    frame.stroke_rectangle(
        Point::new(layout.plot.left as f32, layout.plot.top as f32),
        Size::new(layout.plot.width() as f32, layout.plot.height() as f32),
        Stroke::default()
            .with_color(Color::from_rgb(0.13, 0.17, 0.23))
            .with_width(1.0),
    );
}

fn stroke_line(
    frame: &mut Frame,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    width: f32,
    color: RenderColor,
) {
    frame.stroke(
        &Path::line(Point::new(x1, y1), Point::new(x2, y2)),
        Stroke::default()
            .with_color(to_color(color))
            .with_width(width.max(1.0)),
    );
}

fn draw_text(
    frame: &mut Frame,
    content: &str,
    x: f32,
    y: f32,
    color: RenderColor,
    align_x: TextAlignment,
    align_y: Vertical,
) {
    frame.fill_text(canvas::Text {
        content: content.to_owned(),
        position: Point::new(x, y),
        max_width: 160.0,
        color: to_color(color),
        size: 10.0.into(),
        font: Font::DEFAULT,
        align_x,
        align_y,
        ..Default::default()
    });
}

fn to_color(value: RenderColor) -> Color {
    Color::from_rgba8(
        value.red,
        value.green,
        value.blue,
        value.alpha as f32 / 255.0,
    )
}

fn main() -> iced::Result {
    iced::application(
        TradingExample::new,
        TradingExample::update,
        TradingExample::view,
    )
    .subscription(TradingExample::subscription)
    .theme(Theme::Dark)
    .window(iced::window::Settings {
        size: Size::new(1280.0, 800.0),
        min_size: Some(Size::new(760.0, 480.0)),
        ..Default::default()
    })
    .run()
}
