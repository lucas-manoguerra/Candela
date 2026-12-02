//! Native Rune trading terminal backed by Candela's renderer-neutral chart scene.
//! Run `cargo run --manifest-path examples/rune/Cargo.toml`; headless preview:
//! `cargo run --manifest-path examples/rune/Cargo.toml -- --snap target/candela-rune.png`.

#![forbid(unsafe_code)]

use std::{sync::mpsc as std_mpsc, thread};

use candela_chart::{
    ChartModel, ChartScene, ChartSceneConfig, RenderColor, ScreenPoint,
    autoscale::update_model_auto_ranges,
    histogram::HistogramSeries,
    layout::ChartLayout,
    price_scale::{PriceScale, PriceScaleId},
    series::{CandlestickSeries, SeriesId},
};
use candela_example_support::{
    Interval, MarketCandle, MarketEvent, merge_history, run_market_feed,
};
use rune::{AppSpec, Color, Cx, El, LineCap, Phase, Shape, Tx, canvas_with, col, el, row, text};
use tokio::sync::mpsc;

const SYMBOLS: [&str; 5] = ["BTCUSDT", "ETHUSDT", "SOLUSDT", "BNBUSDT", "XRPUSDT"];
const CANDLE_SERIES: SeriesId = SeriesId::new(1);
const VOLUME_SERIES: SeriesId = SeriesId::new(2);
const VOLUME_SCALE: PriceScaleId = PriceScaleId::new(2);

#[derive(Debug)]
struct FeedCommand {
    generation: u64,
    symbol: String,
    interval: Interval,
}

#[derive(Debug)]
struct FeedOutput {
    generation: u64,
    event: MarketEvent,
}

struct State {
    symbol: String,
    interval: Interval,
    candles: Vec<MarketCandle>,
    status: String,
    generation: u64,
    replace_on_history: bool,
    commands: Option<mpsc::UnboundedSender<FeedCommand>>,
    events: Option<std_mpsc::Receiver<FeedOutput>>,
    sidebar_width: f32,
    sidebar_drag_start: f32,
    zoom_x: f64,
    right_offset: f64,
    chart_drag_start_offset: f64,
    chart_size: [f32; 2],
    pointer_position: Option<[f32; 2]>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            symbol: "BTCUSDT".to_owned(),
            interval: Interval::OneMinute,
            candles: demo_market_data(),
            status: "Demo data | connecting to Binance".to_owned(),
            generation: 0,
            replace_on_history: false,
            commands: None,
            events: None,
            sidebar_width: 64.0,
            sidebar_drag_start: 64.0,
            zoom_x: 1.0,
            right_offset: 0.0,
            chart_drag_start_offset: 0.0,
            chart_size: [1120.0, 620.0],
            pointer_position: None,
        }
    }
}

fn demo_market_data() -> Vec<MarketCandle> {
    let interval = Interval::OneMinute;
    let start = 1_735_689_600_000_i64;
    let mut previous = 96_420.0;
    (0..180)
        .map(|index| {
            let wave = (index as f64 * 0.19).sin() * 95.0 + (index as f64 * 0.047).cos() * 155.0;
            let open = previous;
            let close = open + wave;
            let high = open.max(close) + 22.0 + (index % 7) as f64 * 4.0;
            let low = open.min(close) - 18.0 - (index % 5) as f64 * 5.0;
            previous = close;
            let open_time_ms = start + index as i64 * interval.duration_ms();
            MarketCandle {
                open_time_ms,
                close_time_ms: open_time_ms + interval.duration_ms() - 1,
                open,
                high,
                low,
                close,
                volume: 8.0 + ((index * 17) % 53) as f64 * 1.7,
            }
        })
        .collect()
}

fn start_feed_worker(
    mut commands: mpsc::UnboundedReceiver<FeedCommand>,
    output: std_mpsc::Sender<FeedOutput>,
    wake: rune::Waker,
) {
    thread::Builder::new()
        .name("candela-rune-market-feed".to_owned())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("create Tokio runtime");
            runtime.block_on(async move {
                let mut active: Option<(tokio::task::JoinHandle<()>, tokio::task::JoinHandle<()>)> =
                    None;
                while let Some(command) = commands.recv().await {
                    if let Some((feed, forward)) = active.take() {
                        feed.abort();
                        forward.abort();
                    }
                    let (event_sender, mut event_receiver) = mpsc::unbounded_channel();
                    let feed = tokio::spawn(run_market_feed(
                        command.symbol,
                        command.interval,
                        event_sender,
                    ));
                    let output = output.clone();
                    let wake = wake.clone();
                    let generation = command.generation;
                    let forward = tokio::spawn(async move {
                        while let Some(event) = event_receiver.recv().await {
                            if output.send(FeedOutput { generation, event }).is_err() {
                                break;
                            }
                            wake();
                        }
                    });
                    active = Some((feed, forward));
                }
                if let Some((feed, forward)) = active {
                    feed.abort();
                    forward.abort();
                }
            });
        })
        .expect("spawn Rune market feed worker");
}

fn setup(state: &mut State, wake: rune::Waker) {
    // Keep snapshots deterministic and network-free for CI and Rune headless tooling.
    if rune::is_headless() {
        return;
    }
    let (command_sender, command_receiver) = mpsc::unbounded_channel();
    let (event_sender, event_receiver) = std_mpsc::channel();
    start_feed_worker(command_receiver, event_sender, wake);
    state.commands = Some(command_sender);
    state.events = Some(event_receiver);
    state.generation = state.generation.wrapping_add(1);
    state.replace_on_history = true;
    state.status = "Demo data | connecting to Binance".to_owned();
    send_feed_command(state);
}

fn request_market(state: &mut State) {
    state.generation = state.generation.wrapping_add(1);
    state.candles.clear();
    state.replace_on_history = false;
    state.status = format!("Loading {} | {}", state.symbol, state.interval);
    send_feed_command(state);
}

fn send_feed_command(state: &State) {
    if let Some(commands) = &state.commands {
        let _ = commands.send(FeedCommand {
            generation: state.generation,
            symbol: state.symbol.clone(),
            interval: state.interval,
        });
    }
}

fn poll(state: &mut State, _elapsed: f64, tx: &mut Tx) -> bool {
    let Some(events) = &state.events else {
        return false;
    };
    let mut changed = false;
    while let Ok(output) = events.try_recv() {
        if output.generation != state.generation {
            continue;
        }
        match output.event {
            MarketEvent::Historical(candles) => {
                if state.replace_on_history {
                    state.candles.clear();
                    state.replace_on_history = false;
                }
                merge_history(&mut state.candles, candles);
                state.status = format!("{} candles | history loaded", state.candles.len());
                changed = true;
            }
            MarketEvent::Update(candle) => {
                if let Some(last) = state.candles.last_mut() {
                    if last.open_time_ms == candle.open_time_ms {
                        *last = candle;
                    } else if candle.open_time_ms > last.open_time_ms {
                        state.candles.push(candle);
                    }
                } else {
                    state.candles.push(candle);
                }
                if state.candles.len() > 500 {
                    state.candles.remove(0);
                }
                state.status = format!("LIVE | {} candles", state.candles.len());
                changed = true;
            }
            MarketEvent::Status(status) | MarketEvent::Error(status) => {
                state.status = status;
                changed = true;
            }
        }
    }
    if changed {
        tx.instant();
    }
    changed
}

fn to_color(color: RenderColor) -> Color {
    Color {
        r: f32::from(color.red) / 255.0,
        g: f32::from(color.green) / 255.0,
        b: f32::from(color.blue) / 255.0,
        a: f32::from(color.alpha) / 255.0,
    }
}

fn build_chart_model(candles: &[MarketCandle], interval: Interval) -> ChartModel {
    let mut model = ChartModel::new();
    model
        .add_series(CandlestickSeries::new(CANDLE_SERIES))
        .expect("add candle series");
    model
        .add_histogram_series(HistogramSeries::new(VOLUME_SERIES))
        .expect("add volume series");
    model
        .add_price_scale(PriceScale::new(VOLUME_SCALE))
        .expect("add isolated volume scale");
    model
        .assign_series_to_scale(VOLUME_SERIES, VOLUME_SCALE)
        .expect("assign volume scale");
    let points = candles
        .iter()
        .filter_map(|candle| candle.to_chart_points(interval))
        .collect::<Vec<_>>();
    let (candle_points, volume_points): (Vec<_>, Vec<_>) = points.into_iter().unzip();
    model
        .replace_paired_points(CANDLE_SERIES, candle_points, VOLUME_SERIES, volume_points)
        .expect("load chart data");
    model
}

fn chart_shape(
    candles: &[MarketCandle],
    interval: Interval,
    size: [f32; 2],
    zoom_x: f64,
    right_offset: f64,
    pointer_position: Option<[f32; 2]>,
) -> Shape {
    let width = if size[0].is_finite() {
        size[0].max(1.0)
    } else {
        1.0
    };
    let height = if size[1].is_finite() {
        size[1].max(1.0)
    } else {
        1.0
    };
    let background = Color {
        r: 0.035,
        g: 0.047,
        b: 0.063,
        a: 1.0,
    };
    let grid_color = Color {
        r: 0.13,
        g: 0.16,
        b: 0.20,
        a: 1.0,
    };
    let mut shape = Shape::new().fill(
        vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]],
        background,
    );
    if candles.is_empty() {
        return shape.view_box(width, height);
    }

    let mut model = build_chart_model(candles, interval);

    let layout = ChartLayout::compute(f64::from(width), f64::from(height));
    if !layout.is_valid() {
        return shape.view_box(width, height);
    }
    let _ = model.fit_content(candles.len(), layout.plot_width());
    let _ = model.set_zoom_x(zoom_x);
    let _ = model.set_right_offset(right_offset);
    if let Some(visible) = model
        .horizontal_viewport()
        .visible_range(candles.len().checked_sub(1), layout.plot_width())
    {
        let _ = update_model_auto_ranges(&mut model, visible);
    }
    let Ok(scene) = ChartScene::from_model(
        &model,
        CANDLE_SERIES,
        VOLUME_SERIES,
        ChartSceneConfig {
            screen_width: f64::from(width),
            screen_height: f64::from(height),
            crosshair_pos: pointer_position.map(|[x, y]| ScreenPoint {
                x: f64::from(x),
                y: f64::from(y),
            }),
            ..ChartSceneConfig::default()
        },
    ) else {
        return shape.view_box(width, height);
    };
    let series = scene.build_series_layer(&layout);
    let overlay = scene.build_overlay_layer(&layout);
    for line in &overlay.grid_lines {
        shape = shape.line(
            [line.start_x, line.start_y],
            [line.end_x, line.end_y],
            line.width.max(0.5),
            LineCap::Butt,
            grid_color,
        );
    }
    for candle in &series.candles {
        let color = to_color(candle.color);
        shape = shape.line(
            [candle.center_x, candle.high_y],
            [candle.center_x, candle.low_y],
            candle.wick_width.max(1.0),
            LineCap::Butt,
            color,
        );
        let left = candle.center_x - candle.body_width.max(1.0) * 0.5;
        let right = candle.center_x + candle.body_width.max(1.0) * 0.5;
        let top = candle.open_y.min(candle.close_y);
        let bottom = candle.open_y.max(candle.close_y).max(top + 1.0);
        shape = shape.fill(
            vec![[left, top], [right, top], [right, bottom], [left, bottom]],
            color,
        );
    }
    for bar in &series.volume_bars {
        shape = shape.line(
            [bar.center_x, bar.base_y],
            [bar.center_x, bar.base_y - bar.height],
            3.0,
            LineCap::Butt,
            to_color(bar.color),
        );
    }
    for divider in &overlay.dividers {
        shape = shape.line(
            [divider.start_x, divider.start_y],
            [divider.end_x, divider.end_y],
            divider.width.max(0.5),
            LineCap::Butt,
            grid_color,
        );
    }
    if let Some(crosshair) = overlay.crosshair {
        let color = to_color(crosshair.color);
        shape = shape.line(
            [crosshair.x, crosshair.vertical_line_top],
            [crosshair.x, crosshair.vertical_line_bottom],
            crosshair.line_width,
            LineCap::Butt,
            color,
        );
        shape = shape.line(
            [crosshair.horizontal_line_left, crosshair.y],
            [crosshair.horizontal_line_right, crosshair.y],
            crosshair.line_width,
            LineCap::Butt,
            color,
        );
    }
    shape.view_box(width, height)
}

fn chart_axis_labels(
    candles: &[MarketCandle],
    interval: Interval,
    size: [f32; 2],
    zoom_x: f64,
    right_offset: f64,
    pointer_position: Option<[f32; 2]>,
) -> Vec<(f32, f32, String, Color)> {
    if candles.is_empty() {
        return Vec::new();
    }
    let layout = ChartLayout::compute(f64::from(size[0]), f64::from(size[1]));
    if !layout.is_valid() {
        return Vec::new();
    }
    let mut model = build_chart_model(candles, interval);
    let _ = model.fit_content(candles.len(), layout.plot_width());
    let _ = model.set_zoom_x(zoom_x);
    let _ = model.set_right_offset(right_offset);
    if let Some(visible) = model
        .horizontal_viewport()
        .visible_range(candles.len().checked_sub(1), layout.plot_width())
    {
        let _ = update_model_auto_ranges(&mut model, visible);
    }
    let Ok(scene) = ChartScene::from_model(
        &model,
        CANDLE_SERIES,
        VOLUME_SERIES,
        ChartSceneConfig {
            screen_width: f64::from(size[0]),
            screen_height: f64::from(size[1]),
            crosshair_pos: pointer_position.map(|[x, y]| ScreenPoint {
                x: f64::from(x),
                y: f64::from(y),
            }),
            ..ChartSceneConfig::default()
        },
    ) else {
        return Vec::new();
    };
    let overlay = scene.build_overlay_layer(&layout);
    let mut labels = Vec::new();
    for axis in &overlay.price_axes {
        labels.extend(axis.labels.iter().map(|label| {
            (
                label.x - if label.right_aligned { 42.0 } else { 2.0 },
                label.y - 7.0,
                label.text.clone(),
                to_color(label.color),
            )
        }));
    }
    labels.extend(overlay.volume_axis_labels.iter().map(|label| {
        (
            label.x - 2.0,
            label.y - 7.0,
            label.text.clone(),
            to_color(label.color),
        )
    }));
    labels.extend(overlay.time_axis_labels.iter().map(|label| {
        (
            label.x - 22.0,
            label.y - 5.0,
            label.text.clone(),
            to_color(label.color),
        )
    }));
    if let Some(crosshair) = &overlay.crosshair {
        labels.push((
            crosshair.price_marker_left + 4.0,
            crosshair.price_marker_top + 2.0,
            crosshair.price_label.clone(),
            to_color(crosshair.label_color),
        ));
        labels.push((
            crosshair.time_marker_left + 4.0,
            crosshair.time_marker_top + 2.0,
            crosshair.time_label.clone(),
            to_color(crosshair.label_color),
        ));
    }
    labels
}

fn select_symbol(state: &mut State, symbol: &'static str) {
    if state.symbol != symbol {
        state.symbol = symbol.to_owned();
        request_market(state);
    }
}

fn select_interval(state: &mut State, interval: Interval) {
    if state.interval != interval {
        state.interval = interval;
        request_market(state);
    }
}

fn sidebar_width_after_drag(start: f32, dx: f32) -> f32 {
    (start - dx).clamp(40.0, 320.0)
}

fn chart_pan_offset_after_drag(start: f64, dx: f32, zoom_x: f64) -> f64 {
    let spacing = candela_chart::horizontal_viewport::DEFAULT_BAR_SPACING * zoom_x;
    start - f64::from(dx) / spacing
}

fn chart_zoom_after_wheel(current: f64, delta_y: f32) -> f64 {
    (current * f64::from((-delta_y * 0.12).exp())).clamp(0.1, 2.5)
}

fn set_chart_zoom_at(state: &mut State, next_zoom: f64, anchor_x: f32) {
    let next_zoom = next_zoom.clamp(0.1, 2.5);
    let current_zoom = state.zoom_x;
    if state.candles.is_empty() {
        state.zoom_x = next_zoom;
        return;
    }
    let layout = ChartLayout::compute(
        f64::from(state.chart_size[0]),
        f64::from(state.chart_size[1]),
    );
    if !layout.is_valid() {
        state.zoom_x = next_zoom;
        return;
    }
    let mut model = build_chart_model(&state.candles, state.interval);
    let _ = model.fit_content(state.candles.len(), layout.plot.width());
    let _ = model.set_zoom_x(current_zoom);
    let _ = model.set_right_offset(state.right_offset);
    let _ = model.horizontal_viewport_mut().zoom_to_at(
        candela_chart::horizontal_viewport::DEFAULT_BAR_SPACING * next_zoom,
        f64::from(anchor_x) - layout.plot.left,
        state.candles.len().checked_sub(1),
        layout.plot.width(),
    );
    state.zoom_x = model.zoom_x();
    state.right_offset = model.horizontal_viewport().right_offset();
}

fn view(state: &State, _: &mut Cx<State>) -> El {
    let bg = Color {
        r: 0.025,
        g: 0.033,
        b: 0.047,
        a: 1.0,
    };
    let panel = Color {
        r: 0.055,
        g: 0.068,
        b: 0.087,
        a: 1.0,
    };
    let fg = Color {
        r: 0.88,
        g: 0.91,
        b: 0.95,
        a: 1.0,
    };
    let muted = Color {
        r: 0.48,
        g: 0.55,
        b: 0.64,
        a: 1.0,
    };
    let accent = Color {
        r: 0.27,
        g: 0.72,
        b: 0.58,
        a: 1.0,
    };

    let mut symbols = row().gap(6.0);
    for symbol in SYMBOLS {
        let active = state.symbol == symbol;
        let button = el()
            .key(format!("symbol-{symbol}"))
            .h(30.0)
            .px(10.0)
            .center()
            .radius(6.0)
            .fill(if active { accent } else { panel })
            .cursor(rune::Cursor::Pointer)
            .on_press(move |state: &mut State| select_symbol(state, symbol))
            .child(text(symbol).color(if active { bg } else { fg }));
        symbols = symbols.child(button);
    }

    let mut intervals = row().gap(4.0);
    for interval in Interval::ALL {
        let label = interval.as_str();
        let active = state.interval == interval;
        let button = el()
            .key(format!("interval-{label}"))
            .h(28.0)
            .px(8.0)
            .center()
            .radius(5.0)
            .fill(if active { accent } else { panel })
            .cursor(rune::Cursor::Pointer)
            .on_press(move |state: &mut State| select_interval(state, interval))
            .child(text(label).color(if active { bg } else { fg }));
        intervals = intervals.child(button);
    }

    let header = row()
        .h(58.0)
        .px(18.0)
        .gap(18.0)
        .center_y()
        .fill(panel)
        .child(text("CANDELA").color(fg))
        .child(text("MARKETS").color(muted))
        .child(symbols)
        .child(intervals);
    let latest = state.candles.last().map(|c| c.close);
    let change = state
        .candles
        .last()
        .map(|c| c.close - c.open)
        .unwrap_or_default();
    let market_header = row()
        .h(54.0)
        .px(20.0)
        .gap(12.0)
        .center_y()
        .child(text(format!("{} / {}", state.symbol, state.interval)).color(fg))
        .child(
            text(latest.map_or_else(|| "-".to_owned(), |price| format!("${price:.2}"))).color(
                if change >= 0.0 {
                    accent
                } else {
                    Color {
                        r: 0.91,
                        g: 0.34,
                        b: 0.37,
                        a: 1.0,
                    }
                },
            ),
        )
        .child(text(state.status.clone()).color(muted));
    let chart_candles = state.candles.clone();
    let chart_interval = state.interval;
    let chart_zoom = state.zoom_x;
    let chart_offset = state.right_offset;
    let chart_pointer = state.pointer_position;
    let chart = canvas_with(move |size, _scale| {
        chart_shape(
            &chart_candles,
            chart_interval,
            size,
            chart_zoom,
            chart_offset,
            chart_pointer,
        )
    })
    .key("candela-chart")
    .w_full()
    .grow(1.0)
    .fill(bg)
    .cursor(rune::Cursor::Grab)
    .on_drag(|state: &mut State, drag, tx| match drag.phase {
        Phase::Down => state.chart_drag_start_offset = state.right_offset,
        Phase::Move => {
            state.right_offset =
                chart_pan_offset_after_drag(state.chart_drag_start_offset, drag.dx, state.zoom_x);
            tx.instant();
        }
        Phase::Up => {
            if drag.cancelled() {
                state.right_offset = state.chart_drag_start_offset;
                tx.instant();
            }
        }
    })
    .on_wheel(|state: &mut State, event: rune::WheelEvent, tx| {
        if event.touch || event.precise {
            let delta = if event.dx.abs() > event.dy.abs() {
                event.dx
            } else {
                event.dy
            };
            state.right_offset =
                chart_pan_offset_after_drag(state.right_offset, delta, state.zoom_x);
        } else {
            let next_zoom = chart_zoom_after_wheel(state.zoom_x, event.dy);
            set_chart_zoom_at(state, next_zoom, event.x);
        }
        tx.instant();
        true
    })
    .on_magnify(|state: &mut State, event: rune::MagnifyEvent, tx| {
        let next_zoom = (state.zoom_x * f64::from(1.0 + event.delta)).clamp(0.1, 2.5);
        set_chart_zoom_at(state, next_zoom, event.x);
        tx.instant();
        true
    })
    .on_pointer_move_local(|state: &mut State, pointer, tx| {
        state.pointer_position = Some([pointer.x, pointer.y]);
        tx.instant();
    })
    .on_hover_change(|state: &mut State, hovered, tx| {
        if !hovered {
            state.pointer_position = None;
            tx.instant();
        }
    })
    .on_layout(|state: &mut State, [_, _, width, height]| {
        state.chart_size = [width, height];
    });
    let chart_labels = chart_axis_labels(
        &state.candles,
        state.interval,
        state.chart_size,
        state.zoom_x,
        state.right_offset,
        state.pointer_position,
    );
    let mut chart_stack = el().w_full().grow(1.0).child(chart);
    for (x, y, label, color) in chart_labels {
        chart_stack = chart_stack.child(text(label).color(color).absolute(x, y));
    }
    let chart_area = col()
        .grow(1.0)
        .min_h(0.0)
        .child(market_header)
        .child(chart_stack);

    let grip = el()
        .key("sidebar-resize")
        .w(6.0)
        .h_full()
        .fill(panel)
        .cursor(rune::Cursor::ResizeEw)
        .on_drag(|state: &mut State, drag, _| match drag.phase {
            Phase::Down => state.sidebar_drag_start = state.sidebar_width,
            Phase::Move => {
                state.sidebar_width = sidebar_width_after_drag(state.sidebar_drag_start, drag.dx)
            }
            Phase::Up => {
                state.sidebar_width = if drag.cancelled() {
                    state.sidebar_drag_start
                } else {
                    sidebar_width_after_drag(state.sidebar_drag_start, drag.dx)
                };
            }
        });
    let sidebar = col().w(state.sidebar_width).fill(panel);

    col()
        .key("root")
        .w_full()
        .h_full()
        .gap(1.0)
        .fill(bg)
        .child(header)
        .child(
            row()
                .grow(1.0)
                .min_h(0.0)
                .gap(1.0)
                .child(chart_area)
                .child(grip)
                .child(sidebar),
        )
}

fn main() {
    rune::run(AppSpec::<State> {
        setup: Some(setup),
        poll: Some(poll),
        ..AppSpec::new("Candela - Rune", (1440.0, 900.0), State::default, view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn renders_a_populated_market_chart_headlessly() {
        let mut runtime =
            Runtime::new(State::default(), view, (1440.0, 900.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        assert!(runtime.find("candela-chart").is_some());
        assert!(runtime.find("symbol-BTCUSDT").is_some());
        assert!(runtime.find("interval-1m").is_some());
        assert!(runtime.find("sidebar-resize").is_some());
    }

    #[test]
    fn switching_markets_invalidates_previous_feed_events() {
        let mut state = State::default();
        let generation = state.generation;
        select_symbol(&mut state, "ETHUSDT");
        assert_eq!(state.symbol, "ETHUSDT");
        assert_eq!(state.generation, generation + 1);
        assert!(state.candles.is_empty());
        select_interval(&mut state, Interval::FiveMinutes);
        assert_eq!(state.interval, Interval::FiveMinutes);
        assert_eq!(state.generation, generation + 2);
    }

    #[test]
    fn volume_scale_does_not_flatten_candlestick_autoscale() {
        let candles = demo_market_data();
        let mut model = build_chart_model(&candles, Interval::OneMinute);
        let layout = ChartLayout::compute(1120.0, 620.0);
        assert!(model.fit_content(candles.len(), layout.plot_width()));
        let visible = model
            .horizontal_viewport()
            .visible_range(candles.len().checked_sub(1), layout.plot_width())
            .expect("visible candle range");
        update_model_auto_ranges(&mut model, visible).expect("autoscale chart");
        let viewport = model.vertical_viewport_for_series(CANDLE_SERIES);
        assert!(viewport.center() > 10_000.0);
        assert!(viewport.range() < 10_000.0);
    }

    #[test]
    fn sidebar_resizing_respects_the_forty_pixel_minimum() {
        assert_eq!(sidebar_width_after_drag(64.0, 80.0), 40.0);
        assert_eq!(sidebar_width_after_drag(64.0, -400.0), 320.0);
    }

    #[test]
    fn chart_pan_and_zoom_update_the_persistent_viewport() {
        let offset = chart_pan_offset_after_drag(0.0, 60.0, 1.0);
        assert!(offset < 0.0);
        assert!(chart_zoom_after_wheel(1.0, -1.0) > 1.0);
        assert!(chart_zoom_after_wheel(1.0, 1.0) < 1.0);
        assert_eq!(chart_zoom_after_wheel(2.5, -100.0), 2.5);
        assert_eq!(chart_zoom_after_wheel(0.1, 100.0), 0.1);

        let mut state = State {
            chart_size: [1120.0, 620.0],
            ..State::default()
        };
        let layout = ChartLayout::compute(1120.0, 620.0);
        let anchor_in_plot = layout.plot.width() * 0.4;
        let anchor_in_canvas = (layout.plot.left + anchor_in_plot) as f32;
        let last_index = state.candles.len() - 1;
        let mut before = build_chart_model(&state.candles, state.interval);
        assert!(before.fit_content(state.candles.len(), layout.plot.width()));
        let _ = before.set_zoom_x(state.zoom_x);
        let _ = before.set_right_offset(state.right_offset);
        let logical_before = before
            .horizontal_viewport()
            .coordinate_to_logical(anchor_in_plot, Some(last_index), layout.plot.width())
            .expect("logical coordinate before zoom");

        set_chart_zoom_at(&mut state, 1.8, anchor_in_canvas);
        let mut after = build_chart_model(&state.candles, state.interval);
        assert!(after.fit_content(state.candles.len(), layout.plot.width()));
        let _ = after.set_zoom_x(state.zoom_x);
        let _ = after.set_right_offset(state.right_offset);
        let logical_after = after
            .horizontal_viewport()
            .coordinate_to_logical(anchor_in_plot, Some(last_index), layout.plot.width())
            .expect("logical coordinate after zoom");
        assert!((logical_before - logical_after).abs() < 1e-6);
    }

    #[test]
    fn chart_exposes_formatted_price_and_time_axis_labels() {
        let labels = chart_axis_labels(
            &demo_market_data(),
            Interval::OneMinute,
            [1120.0, 620.0],
            1.0,
            0.0,
            None,
        );
        assert!(labels.len() >= 10);
        assert!(labels.iter().all(|(_, _, label, _)| !label.is_empty()));
        assert!(labels.iter().any(|(_, y, _, _)| *y > 500.0));

        let crosshair_labels = chart_axis_labels(
            &demo_market_data(),
            Interval::OneMinute,
            [1120.0, 620.0],
            1.0,
            0.0,
            Some([500.0, 300.0]),
        );
        assert!(crosshair_labels.len() > labels.len());
    }
}
