use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::mpsc as std_mpsc,
    thread,
    time::Duration,
};

use candela_chart::{
    ChartModel, ChartScene, ChartSceneConfig, RenderColor,
    autoscale::update_model_auto_ranges,
    histogram::HistogramSeries,
    interaction::{
        InteractionEvent, Modifiers, PointerButton, PointerDownEvent, PointerDragEvent,
        PointerUpEvent, ScrollEvent, controller::InteractionController,
    },
    layout::ChartLayout,
    pane::PaneId,
    series::{CandlestickSeries, SeriesId},
};
use candela_example_support::{
    Interval, MarketCandle, MarketEvent, merge_history, run_market_feed,
};
use slint::{
    ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode, VecModel,
};
use tokio::sync::mpsc;

slint::include_modules!();

const SYMBOLS: [&str; 5] = ["BTCUSDT", "ETHUSDT", "SOLUSDT", "BNBUSDT", "XRPUSDT"];
const CANDLE_SERIES: SeriesId = SeriesId::new(1);
const VOLUME_SERIES: SeriesId = SeriesId::new(2);

struct ChartState {
    symbol: String,
    interval: Interval,
    candles: Vec<MarketCandle>,
    status: String,
    model: ChartModel,
    interaction: InteractionController,
    needs_fit_content: bool,
    history_loaded: bool,
    dirty: bool,
    data_dirty: bool,
}

impl ChartState {
    fn new() -> Self {
        let mut model = ChartModel::new();
        model
            .add_series(CandlestickSeries::new(CANDLE_SERIES))
            .expect("add candle series");
        model
            .add_histogram_series(HistogramSeries::new(VOLUME_SERIES))
            .expect("add volume series");
        Self {
            symbol: "BTCUSDT".to_owned(),
            interval: Interval::OneMinute,
            candles: Vec::new(),
            status: "Connecting to Binance...".to_owned(),
            model,
            interaction: InteractionController::new(1.0, 1.0),
            needs_fit_content: true,
            history_loaded: false,
            dirty: true,
            data_dirty: true,
        }
    }

    fn reset_market(&mut self, symbol: Option<String>, interval: Option<Interval>) {
        if let Some(symbol) = symbol {
            self.symbol = symbol;
        }
        if let Some(interval) = interval {
            self.interval = interval;
        }
        self.candles.clear();
        self.model.reset_viewports();
        self.needs_fit_content = true;
        self.history_loaded = false;
        self.dirty = true;
        self.data_dirty = true;
        self.status = format!("Loading {} | {}...", self.symbol, self.interval);
    }
}

struct FeedCommand {
    generation: u64,
    symbol: String,
    interval: Interval,
}
struct FeedOutput {
    generation: u64,
    event: MarketEvent,
}

fn start_feed_worker(
    mut commands: mpsc::UnboundedReceiver<FeedCommand>,
    output: std_mpsc::Sender<FeedOutput>,
) {
    thread::Builder::new()
        .name("candela-market-feed".to_owned())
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
                    let generation = command.generation;
                    let forward = tokio::spawn(async move {
                        while let Some(event) = event_receiver.recv().await {
                            if output.send(FeedOutput { generation, event }).is_err() {
                                break;
                            }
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
        .expect("spawn market feed worker");
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let chart = Rc::new(RefCell::new(ChartState::new()));
    let generation = Rc::new(Cell::new(0_u64));
    let (feed_command_sender, feed_command_receiver) = mpsc::unbounded_channel();
    let (feed_output_sender, feed_output_receiver) = std_mpsc::channel();
    start_feed_worker(feed_command_receiver, feed_output_sender);

    let command_sender = feed_command_sender.clone();
    let chart_for_symbol = chart.clone();
    let generation_for_symbol = generation.clone();
    ui.on_select_symbol(move |value| {
        let symbol = value.to_string();
        if !SYMBOLS.contains(&symbol.as_str()) {
            return;
        }
        chart_for_symbol
            .borrow_mut()
            .reset_market(Some(symbol.clone()), None);
        send_feed_command(
            &command_sender,
            &chart_for_symbol,
            &generation_for_symbol,
            symbol,
            None,
        );
    });

    let command_sender = feed_command_sender.clone();
    let chart_for_interval = chart.clone();
    let generation_for_interval = generation.clone();
    ui.on_select_timeframe(move |value| {
        let value = value.to_string();
        let Some(interval) = Interval::ALL
            .into_iter()
            .find(|item| item.as_str() == value)
        else {
            return;
        };
        chart_for_interval
            .borrow_mut()
            .reset_market(None, Some(interval));
        send_feed_command(
            &command_sender,
            &chart_for_interval,
            &generation_for_interval,
            String::new(),
            Some(interval),
        );
    });

    let chart_for_down = chart.clone();
    let weak = ui.as_weak();
    ui.on_pointer_pressed(move |x, y, left_button| {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let layout =
            ChartLayout::compute(ui.get_chart_width() as f64, ui.get_chart_height() as f64);
        let x_plot = x as f64 - layout.plot.left;
        if !inside_plot(&layout, x_plot, y as f64) {
            return;
        }
        let mut state = chart_for_down.borrow_mut();
        state
            .interaction
            .set_screen_size(layout.plot_width(), ui.get_chart_height().max(1.0) as f64);
        let button = if left_button {
            PointerButton::Primary
        } else {
            PointerButton::Secondary
        };
        dispatch_interaction(
            &mut state,
            &InteractionEvent::PointerDown(PointerDownEvent {
                button,
                x: x_plot,
                y: y as f64,
                modifiers: Modifiers::default(),
            }),
            layout.plot.top,
            layout.plot.height(),
        );
        state.dirty = true;
    });

    let chart_for_move = chart.clone();
    let weak = ui.as_weak();
    ui.on_pointer_moved(move |x, y| {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let layout =
            ChartLayout::compute(ui.get_chart_width() as f64, ui.get_chart_height() as f64);
        let mut state = chart_for_move.borrow_mut();
        if !state.interaction.is_gesture_active() {
            return;
        }
        state
            .interaction
            .set_screen_size(layout.plot_width(), ui.get_chart_height().max(1.0) as f64);
        dispatch_interaction(
            &mut state,
            &InteractionEvent::PointerDrag(PointerDragEvent {
                x: x as f64 - layout.plot.left,
                y: y as f64,
            }),
            layout.plot.top,
            layout.plot.height(),
        );
        state.dirty = true;
    });

    let chart_for_up = chart.clone();
    ui.on_pointer_released(move |_x, _y, left_button| {
        let mut state = chart_for_up.borrow_mut();
        let button = if left_button {
            PointerButton::Primary
        } else {
            PointerButton::Secondary
        };
        dispatch_interaction(
            &mut state,
            &InteractionEvent::PointerUp(PointerUpEvent { button }),
            0.0,
            1.0,
        );
        state.dirty = true;
    });

    let chart_for_scroll = chart.clone();
    let weak = ui.as_weak();
    ui.on_pointer_scrolled(move |x, y, dx, dy| {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let layout =
            ChartLayout::compute(ui.get_chart_width() as f64, ui.get_chart_height() as f64);
        let x_plot = x as f64 - layout.plot.left;
        if !inside_plot(&layout, x_plot, y as f64) {
            return;
        }
        let mut state = chart_for_scroll.borrow_mut();
        state
            .interaction
            .set_screen_size(layout.plot_width(), ui.get_chart_height().max(1.0) as f64);
        dispatch_interaction(
            &mut state,
            &InteractionEvent::Scroll(ScrollEvent {
                axis: None,
                delta_x: dx as f64,
                delta_y: dy as f64,
                x: x_plot,
                y: y as f64,
                modifiers: Modifiers::default(),
            }),
            layout.plot.top,
            layout.plot.height(),
        );
        state.dirty = true;
    });

    send_feed_command(
        &feed_command_sender,
        &chart,
        &generation,
        String::new(),
        None,
    );
    let weak = ui.as_weak();
    let chart_for_timer = chart.clone();
    let last_size = Rc::new(Cell::new((0_u32, 0_u32)));
    let last_size_for_timer = last_size.clone();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(40), move || {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let mut state = chart_for_timer.borrow_mut();
        while let Ok(output) = feed_output_receiver.try_recv() {
            if output.generation != generation.get() {
                continue;
            }
            match output.event {
                MarketEvent::Historical(candles) => {
                    merge_history(&mut state.candles, candles);
                    state.history_loaded = true;
                    state.status = format!("{} candles | Live", state.candles.len());
                    state.dirty = true;
                    state.data_dirty = true;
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
                    state.status = format!("{} candles | Live", state.candles.len());
                    state.dirty = true;
                    state.data_dirty = true;
                }
                MarketEvent::Status(status) => {
                    state.status = status;
                }
                MarketEvent::Error(error) => {
                    state.status = error;
                }
            }
        }
        let width = ui.get_chart_width().max(1.0) as u32;
        let height = ui.get_chart_height().max(1.0) as u32;
        if last_size_for_timer.get() != (width, height) {
            last_size_for_timer.set((width, height));
            state.dirty = true;
        }
        if state.dirty {
            let (image, labels) = render_chart(&mut state, width, height);
            ui.set_chart_image(image);
            ui.set_chart_labels(ModelRc::new(VecModel::from(labels)));
            state.dirty = false;
        }
        ui.set_status_text(state.status.clone().into());
    });
    ui.run()
}

fn send_feed_command(
    sender: &mpsc::UnboundedSender<FeedCommand>,
    chart: &Rc<RefCell<ChartState>>,
    generation: &Rc<Cell<u64>>,
    symbol: String,
    interval: Option<Interval>,
) {
    let next = generation.get().wrapping_add(1);
    generation.set(next);
    let state = chart.borrow();
    let command = FeedCommand {
        generation: next,
        symbol: if symbol.is_empty() {
            state.symbol.clone()
        } else {
            symbol
        },
        interval: interval.unwrap_or(state.interval),
    };
    let _ = sender.send(command);
}

fn dispatch_interaction(
    state: &mut ChartState,
    event: &InteractionEvent,
    pane_top: f64,
    pane_height: f64,
) {
    let _ = state.interaction.on_event_in_pane_with_geometry(
        &mut state.model,
        state.candles.len(),
        event,
        PaneId::PRIMARY,
        pane_top,
        pane_height,
    );
}

fn inside_plot(layout: &ChartLayout, x: f64, y: f64) -> bool {
    layout.is_valid()
        && x >= 0.0
        && x <= layout.plot_width()
        && y >= layout.plot.top
        && y <= layout.plot.bottom
}

fn render_chart(state: &mut ChartState, width: u32, height: u32) -> (Image, Vec<ChartLabel>) {
    let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(width.max(1), height.max(1));
    pixels.make_mut_slice().fill(pixel_color(RenderColor {
        red: 12,
        green: 20,
        blue: 34,
        alpha: 255,
    }));
    let mut labels = Vec::new();
    if state.data_dirty {
        if !state.candles.is_empty() {
            let mut candles = Vec::with_capacity(state.candles.len());
            let mut volumes = Vec::with_capacity(state.candles.len());
            for candle in &state.candles {
                if let Some((ohlc, volume)) = candle.to_chart_points(state.interval) {
                    candles.push(ohlc);
                    volumes.push(volume);
                }
            }
            if !candles.is_empty()
                && state
                    .model
                    .replace_paired_points(CANDLE_SERIES, candles, VOLUME_SERIES, volumes)
                    .is_err()
            {
                return (Image::from_rgba8(pixels), labels);
            }
        }
        state.data_dirty = false;
    }
    let count = state.candles.len();
    if count == 0 {
        return (Image::from_rgba8(pixels), labels);
    }
    let layout = ChartLayout::compute(width as f64, height as f64);
    if !layout.is_valid() {
        return (Image::from_rgba8(pixels), labels);
    }
    if state.needs_fit_content && state.history_loaded {
        let _ = state.model.fit_content(count, layout.plot_width());
        state.needs_fit_content = false;
    }
    if let Some(visible_range) = state
        .model
        .horizontal_viewport()
        .visible_range(count.checked_sub(1), layout.plot_width())
    {
        let _ = update_model_auto_ranges(&mut state.model, visible_range);
    }
    let Ok(scene) = ChartScene::from_model(
        &state.model,
        CANDLE_SERIES,
        VOLUME_SERIES,
        ChartSceneConfig {
            screen_width: width as f64,
            screen_height: height as f64,
            ..Default::default()
        },
    ) else {
        return (Image::from_rgba8(pixels), labels);
    };
    let series = scene.build_series_layer(&layout);
    let overlay = scene.build_overlay_layer(&layout);

    for line in &overlay.grid_lines {
        draw_line(
            &mut pixels,
            line.start_x,
            line.start_y,
            line.end_x,
            line.end_y,
            line.width,
            line.color,
        );
    }
    for candle in &series.candles {
        draw_line(
            &mut pixels,
            candle.center_x,
            candle.high_y,
            candle.center_x,
            candle.low_y,
            candle.wick_width.max(1.0),
            candle.color,
        );
        let top = candle.open_y.min(candle.close_y);
        let bottom = candle.open_y.max(candle.close_y).max(top + 1.0);
        draw_rect(
            &mut pixels,
            candle.center_x - candle.body_width.max(1.0) * 0.5,
            top,
            candle.body_width.max(1.0),
            bottom - top,
            candle.color,
        );
    }
    for bar in &series.volume_bars {
        draw_line(
            &mut pixels,
            bar.center_x,
            bar.base_y,
            bar.center_x,
            bar.base_y - bar.height,
            3.0,
            bar.color,
        );
    }
    for divider in &overlay.dividers {
        draw_line(
            &mut pixels,
            divider.start_x,
            divider.start_y,
            divider.end_x,
            divider.end_y,
            divider.width,
            divider.color,
        );
    }
    for label in &overlay.price_axis_labels {
        labels.push(chart_label(
            &label.text,
            label.x,
            label.y,
            88.0,
            label.color,
            label.right_aligned,
        ));
    }
    for label in &overlay.volume_axis_labels {
        labels.push(chart_label(
            &label.text,
            label.x,
            label.y,
            76.0,
            label.color,
            false,
        ));
    }
    for label in &overlay.time_axis_labels {
        labels.push(chart_label(
            &label.text,
            label.x,
            label.y,
            84.0,
            label.color,
            false,
        ));
    }
    if let Some(marker) = &overlay.current_price_marker {
        draw_line(
            &mut pixels,
            marker.line_start_x,
            marker.y,
            marker.line_end_x,
            marker.y,
            marker.line_width,
            marker.line_color,
        );
        draw_rect(
            &mut pixels,
            marker.axis_marker_left,
            marker.axis_marker_top,
            marker.axis_marker_right - marker.axis_marker_left,
            marker.axis_marker_bottom - marker.axis_marker_top,
            marker.color,
        );
        labels.push(chart_label(
            &marker.label,
            (marker.axis_marker_left + marker.axis_marker_right) * 0.5,
            (marker.axis_marker_top + marker.axis_marker_bottom) * 0.5,
            88.0,
            RenderColor {
                red: 255,
                green: 255,
                blue: 255,
                alpha: 255,
            },
            false,
        ));
    }
    draw_rect_outline(
        &mut pixels,
        layout.plot.left,
        layout.plot.top,
        layout.plot.width(),
        layout.plot.height(),
        RenderColor {
            red: 38,
            green: 48,
            blue: 65,
            alpha: 255,
        },
    );
    (Image::from_rgba8(pixels), labels)
}

fn chart_label(
    text: &str,
    x: f32,
    y: f32,
    width: f32,
    color: RenderColor,
    right_aligned: bool,
) -> ChartLabel {
    ChartLabel {
        text: text.into(),
        x,
        y,
        width,
        color: slint::Color::from_rgb_u8(color.red, color.green, color.blue),
        right_aligned,
    }
}
fn pixel_color(color: RenderColor) -> Rgba8Pixel {
    Rgba8Pixel {
        r: color.red,
        g: color.green,
        b: color.blue,
        a: color.alpha,
    }
}
fn set_pixel(buffer: &mut SharedPixelBuffer<Rgba8Pixel>, x: i32, y: i32, color: RenderColor) {
    if x < 0 || y < 0 || x >= buffer.width() as i32 || y >= buffer.height() as i32 {
        return;
    }
    let index = y as usize * buffer.width() as usize + x as usize;
    buffer.make_mut_slice()[index] = pixel_color(color);
}
fn draw_line(
    buffer: &mut SharedPixelBuffer<Rgba8Pixel>,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    width: f32,
    color: RenderColor,
) {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as usize;
    let radius = (width.max(1.0).ceil() as i32 - 1) / 2;
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let x = (x1 + dx * t).round() as i32;
        let y = (y1 + dy * t).round() as i32;
        for oy in -radius..=radius {
            for ox in -radius..=radius {
                set_pixel(buffer, x + ox, y + oy, color);
            }
        }
    }
}
fn draw_rect(
    buffer: &mut SharedPixelBuffer<Rgba8Pixel>,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    color: RenderColor,
) {
    let left = x.floor() as i32;
    let top = y.floor() as i32;
    let right = (x + width).ceil() as i32;
    let bottom = (y + height).ceil() as i32;
    for py in top..bottom {
        for px in left..right {
            set_pixel(buffer, px, py, color);
        }
    }
}
fn draw_rect_outline(
    buffer: &mut SharedPixelBuffer<Rgba8Pixel>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    color: RenderColor,
) {
    draw_line(
        buffer,
        x as f32,
        y as f32,
        (x + width) as f32,
        y as f32,
        1.0,
        color,
    );
    draw_line(
        buffer,
        x as f32,
        (y + height) as f32,
        (x + width) as f32,
        (y + height) as f32,
        1.0,
        color,
    );
    draw_line(
        buffer,
        x as f32,
        y as f32,
        x as f32,
        (y + height) as f32,
        1.0,
        color,
    );
    draw_line(
        buffer,
        (x + width) as f32,
        y as f32,
        (x + width) as f32,
        (y + height) as f32,
        1.0,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_market_invalidates_the_data_snapshot_and_viewport() {
        let mut state = ChartState::new();
        state.data_dirty = false;
        state.dirty = false;

        state.reset_market(Some("ETHUSDT".to_owned()), None);

        assert_eq!(state.symbol, "ETHUSDT");
        assert!(state.data_dirty);
        assert!(state.dirty);
        assert!(state.needs_fit_content);
        assert!(!state.history_loaded);
    }

    #[test]
    fn pixel_primitives_clip_to_the_image_bounds() {
        let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(3, 3);
        let color = RenderColor {
            red: 7,
            green: 11,
            blue: 13,
            alpha: 255,
        };

        set_pixel(&mut buffer, -1, 0, color);
        draw_rect(&mut buffer, -1.0, -1.0, 2.0, 2.0, color);

        let pixels = buffer.make_mut_slice();
        assert_eq!(pixels.len(), 9);
        assert_eq!(pixels[0].r, 7);
        assert_eq!(pixels[0].g, 11);
        assert_eq!(pixels[8].r, 0);
    }
}
