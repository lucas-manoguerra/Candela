use std::{
    cell::{Cell, RefCell},
    pin::Pin,
};

use candela_chart::{
    ChartModel, ChartScene, ChartSceneConfig, RenderColor,
    histogram::HistogramSeries,
    interaction::{
        InteractionEvent, Modifiers, PointerButton, PointerDownEvent, PointerDragEvent,
        PointerUpEvent, ScrollEvent, controller::InteractionController,
    },
    layout::ChartLayout,
    pane::PaneId,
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
    widget::{column, container, pane_grid, pick_list, row, text},
};

const SYMBOLS: [&str; 5] = ["BTCUSDT", "ETHUSDT", "SOLUSDT", "BNBUSDT", "XRPUSDT"];
const CANDLE_SERIES: SeriesId = SeriesId::new(1);
const VOLUME_SERIES: SeriesId = SeriesId::new(2);

#[derive(Debug, Clone)]
enum Message {
    SymbolChanged(String),
    IntervalChanged(Interval),
    Market {
        generation: u64,
        symbol: String,
        interval: Interval,
        event: MarketEvent,
    },
    PaneResized(pane_grid::ResizeEvent),
}

#[derive(Debug, Clone, Copy)]
enum PaneContent {
    Chart,
    Sidebar,
}

struct TradingExample {
    panes: pane_grid::State<PaneContent>,
    symbol: String,
    interval: Interval,
    generation: u64,
    candles: Vec<MarketCandle>,
    status: String,
    history_loaded: bool,
}

impl TradingExample {
    fn new() -> Self {
        let (mut panes, chart_pane) = pane_grid::State::new(PaneContent::Chart);
        if let Some((_, split)) =
            panes.split(pane_grid::Axis::Vertical, chart_pane, PaneContent::Sidebar)
        {
            panes.resize(split, 0.95);
        }
        Self {
            panes,
            symbol: "BTCUSDT".to_owned(),
            interval: Interval::OneMinute,
            generation: 0,
            candles: Vec::new(),
            status: "Connecting to Binance...".to_owned(),
            history_loaded: false,
        }
    }

    fn update(&mut self, message: Message) -> iced::Task<Message> {
        match message {
            Message::SymbolChanged(symbol) => {
                if self.symbol != symbol {
                    self.symbol = symbol;
                    self.generation = self.generation.wrapping_add(1);
                    self.candles.clear();
                    self.history_loaded = false;
                    self.status = format!("Loading {} | {}...", self.symbol, self.interval);
                }
            }
            Message::IntervalChanged(interval) => {
                if self.interval != interval {
                    self.interval = interval;
                    self.generation = self.generation.wrapping_add(1);
                    self.candles.clear();
                    self.history_loaded = false;
                    self.status = format!("Loading {} | {}...", self.symbol, self.interval);
                }
            }
            Message::Market {
                generation,
                symbol,
                interval,
                event,
            } => {
                if self.accepts_market_event(generation, &symbol, interval) {
                    match event {
                        MarketEvent::Historical(candles) => {
                            merge_history(&mut self.candles, candles);
                            self.history_loaded = true;
                            self.status =
                                format!("{} candles | waiting for live stream", self.candles.len());
                        }
                        MarketEvent::Update(candle) => {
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
                        MarketEvent::Status(status) => self.status = status,
                        MarketEvent::Error(error) => self.status = error,
                    }
                }
            }
            Message::PaneResized(event) => self.panes.resize(event.split, event.ratio),
        }
        iced::Task::none()
    }

    fn accepts_market_event(&self, generation: u64, symbol: &str, interval: Interval) -> bool {
        generation == self.generation && symbol == self.symbol && interval == self.interval
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::run_with(
            (self.symbol.clone(), self.interval, self.generation),
            market_feed,
        )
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

        let content =
            pane_grid::PaneGrid::new(&self.panes, |_pane, content, _maximized| match content {
                PaneContent::Chart => pane_grid::Content::new(
                    iced::widget::canvas(ChartCanvas {
                        candles: self.candles.clone(),
                        interval: self.interval,
                        status: self.status.clone(),
                        symbol: self.symbol.clone(),
                        history_loaded: self.history_loaded,
                    })
                    .width(Length::Fill)
                    .height(Length::Fill),
                ),
                PaneContent::Sidebar => pane_grid::Content::new(
                    container(text(""))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(|_theme: &Theme| container::Style {
                            background: Some(Color::from_rgb(0.075, 0.098, 0.137).into()),
                            ..Default::default()
                        }),
                ),
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .spacing(4)
            .min_size(40)
            .on_resize(8, Message::PaneResized);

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

fn market_feed(data: &(String, Interval, u64)) -> Pin<Box<dyn Stream<Item = Message> + Send>> {
    let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
    let symbol = data.0.clone();
    let interval = data.1;
    let generation = data.2;
    tokio::spawn(run_market_feed(symbol.clone(), interval, sender));
    Box::pin(stream::unfold(receiver, move |mut receiver| {
        let symbol = symbol.clone();
        async move {
            receiver.recv().await.map(|event| {
                (
                    Message::Market {
                        generation,
                        symbol,
                        interval,
                        event,
                    },
                    receiver,
                )
            })
        }
    }))
}

struct ChartCanvas {
    candles: Vec<MarketCandle>,
    interval: Interval,
    status: String,
    symbol: String,
    history_loaded: bool,
}

struct ChartCanvasState {
    model: RefCell<ChartModel>,
    interaction: RefCell<InteractionController>,
    data_key: RefCell<Option<(String, Interval)>>,
    needs_fit_content: Cell<bool>,
}

impl Default for ChartCanvasState {
    fn default() -> Self {
        let mut model = ChartModel::new();
        model
            .add_series(CandlestickSeries::new(CANDLE_SERIES))
            .expect("add candle series");
        model
            .add_histogram_series(HistogramSeries::new(VOLUME_SERIES))
            .expect("add volume series");
        Self {
            model: RefCell::new(model),
            interaction: RefCell::new(InteractionController::new(1.0, 1.0)),
            data_key: RefCell::new(None),
            needs_fit_content: Cell::new(true),
        }
    }
}

impl Program<Message> for ChartCanvas {
    type State = ChartCanvasState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let layout = ChartLayout::compute(bounds.width as f64, bounds.height as f64);
        if !layout.is_valid() {
            return None;
        }
        let mut model = state.model.borrow_mut();
        let mut interaction = state.interaction.borrow_mut();
        // Iced delivers a captured button release even when the cursor has left
        // the canvas. Release the controller before asking for an in-bounds cursor.
        if let canvas::Event::Mouse(mouse::Event::ButtonReleased(button)) = event {
            let button = match button {
                mouse::Button::Left => PointerButton::Primary,
                mouse::Button::Right => PointerButton::Secondary,
                mouse::Button::Middle => PointerButton::Middle,
                _ => return None,
            };
            let release = InteractionEvent::PointerUp(PointerUpEvent { button });
            let _ = interaction.on_event_in_pane_with_geometry(
                &mut model,
                self.candles.len(),
                &release,
                PaneId::PRIMARY,
                layout.plot.top,
                layout.plot.height(),
            );
            return Some(canvas::Action::request_redraw());
        }
        let position = cursor.position_in(bounds)?;
        let x_in_plot = position.x as f64 - layout.plot.left;
        let in_plot = x_in_plot >= 0.0
            && x_in_plot <= layout.plot_width()
            && position.y as f64 >= layout.plot.top
            && position.y as f64 <= layout.plot.bottom;
        interaction.set_screen_size(layout.plot_width(), bounds.height as f64);
        let modifiers = Modifiers::default();
        let pointer_button = |button| match button {
            mouse::Button::Left => Some(PointerButton::Primary),
            mouse::Button::Right => Some(PointerButton::Secondary),
            mouse::Button::Middle => Some(PointerButton::Middle),
            _ => None,
        };
        let interaction_event = match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(button)) if in_plot => {
                let button = pointer_button(*button)?;
                InteractionEvent::PointerDown(PointerDownEvent {
                    button,
                    x: x_in_plot,
                    y: position.y as f64,
                    modifiers,
                })
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. })
                if interaction.is_gesture_active() =>
            {
                InteractionEvent::PointerDrag(PointerDragEvent {
                    x: x_in_plot,
                    y: position.y as f64,
                })
            }
            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) if in_plot => {
                let (delta_x, delta_y) = match delta {
                    mouse::ScrollDelta::Lines { x, y } => (*x as f64 * 40.0, *y as f64 * 40.0),
                    mouse::ScrollDelta::Pixels { x, y } => (*x as f64, *y as f64),
                };
                InteractionEvent::Scroll(ScrollEvent {
                    axis: None,
                    delta_x,
                    delta_y,
                    x: x_in_plot,
                    y: position.y as f64,
                    modifiers,
                })
            }
            _ => return None,
        };
        let _ = interaction.on_event_in_pane_with_geometry(
            &mut model,
            self.candles.len(),
            &interaction_event,
            PaneId::PRIMARY,
            layout.plot.top,
            layout.plot.height(),
        );
        Some(canvas::Action::request_redraw())
    }

    fn draw(
        &self,
        state: &Self::State,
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
        let mut model = state.model.borrow_mut();
        let mut data_key = state.data_key.borrow_mut();
        let mut needs_fit_content = state.needs_fit_content.get();
        let key = (self.symbol.clone(), self.interval);
        if data_key.as_ref() != Some(&key) {
            model.reset_viewports();
            needs_fit_content = true;
            *data_key = Some(key);
        }
        let Some((series, overlay, layout)) = build_scene(
            &mut model,
            &self.candles,
            self.interval,
            bounds.width,
            bounds.height,
            self.history_loaded,
            &mut needs_fit_content,
        ) else {
            return vec![frame.into_geometry()];
        };
        state.needs_fit_content.set(needs_fit_content);
        paint_layer(&mut frame, &series, &overlay, &layout);
        vec![frame.into_geometry()]
    }
}

fn build_scene(
    model: &mut ChartModel,
    candles: &[MarketCandle],
    interval: Interval,
    width: f32,
    height: f32,
    history_loaded: bool,
    needs_fit_content: &mut bool,
) -> Option<(RenderLayer, RenderLayer, ChartLayout)> {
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
    model
        .replace_paired_points(CANDLE_SERIES, candle_points, VOLUME_SERIES, volume_points)
        .ok()?;
    let layout = ChartLayout::compute(width as f64, height as f64);
    if !layout.is_valid() {
        return None;
    }
    if *needs_fit_content && history_loaded {
        model.fit_content(logical_count, layout.plot_width());
        *needs_fit_content = false;
    }
    let padding = ((max_price - min_price).abs() * 0.04)
        .max(max_price.abs() * 0.0005)
        .max(0.000001);
    model
        .vertical_viewport_mut()
        .update_auto_range(min_price - padding, max_price + padding);
    let scene = ChartScene::from_model(
        model,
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
    for label in &overlay.volume_axis_labels {
        draw_text(
            frame,
            &label.text,
            label.x,
            label.y,
            label.color,
            TextAlignment::Left,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_market_generations_are_rejected_even_after_switching_back() {
        let mut app = TradingExample::new();
        let original_generation = app.generation;
        let symbol = app.symbol.clone();
        let interval = app.interval;

        let _ = app.update(Message::SymbolChanged("ETHUSDT".to_owned()));
        let _ = app.update(Message::SymbolChanged(symbol.clone()));

        assert_eq!(app.symbol, symbol);
        assert_eq!(app.interval, interval);
        assert_ne!(app.generation, original_generation);
        assert!(!app.accepts_market_event(original_generation, &symbol, interval));
        assert!(app.accepts_market_event(app.generation, &symbol, interval));
    }
}
