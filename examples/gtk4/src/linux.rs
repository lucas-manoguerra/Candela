use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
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
    series::{CandlestickSeries, SeriesId},
};
use candela_example_support::{
    Interval, MarketCandle, MarketEvent, merge_history, run_market_feed,
};
use gtk4::{Application, ApplicationWindow, DrawingArea, Orientation, cairo, glib, prelude::*};
use tokio::{runtime::Runtime, sync::mpsc::UnboundedReceiver, task::JoinHandle};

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
        }
    }
}

struct FeedState {
    receiver: UnboundedReceiver<MarketEvent>,
    task: Option<JoinHandle<()>>,
}

fn restart_feed(
    chart: &Rc<RefCell<ChartState>>,
    feed: &Rc<RefCell<FeedState>>,
    runtime: &Runtime,
    symbol: String,
    interval: Interval,
) {
    let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
    {
        let mut feed = feed.borrow_mut();
        if let Some(task) = feed.task.take() {
            task.abort();
        }
        feed.receiver = receiver;
        feed.task = Some(runtime.spawn(run_market_feed(symbol.clone(), interval, sender)));
    }
    let mut chart = chart.borrow_mut();
    chart.symbol = symbol;
    chart.interval = interval;
    chart.candles.clear();
    chart.model.reset_viewports();
    chart.needs_fit_content = true;
    chart.history_loaded = false;
    chart.status = format!("Loading {} | {}...", chart.symbol, chart.interval);
}

fn apply_market_events(chart: &mut ChartState, receiver: &mut UnboundedReceiver<MarketEvent>) {
    while let Ok(event) = receiver.try_recv() {
        match event {
            MarketEvent::Historical(candles) => {
                merge_history(&mut chart.candles, candles);
                chart.history_loaded = true;
                chart.status = format!("{} candles | waiting for live stream", chart.candles.len());
            }
            MarketEvent::Update(candle) => {
                if let Some(last) = chart.candles.last_mut() {
                    if last.open_time_ms == candle.open_time_ms {
                        *last = candle;
                    } else if candle.open_time_ms > last.open_time_ms {
                        chart.candles.push(candle);
                    }
                } else {
                    chart.candles.push(candle);
                }
                if chart.candles.len() > 500 {
                    chart.candles.remove(0);
                }
            }
            MarketEvent::Status(status) => chart.status = status,
            MarketEvent::Error(error) => chart.status = error,
        }
    }
}

pub(super) fn run() {
    let application = Application::builder()
        .application_id("io.candela.gtk4-trading-example")
        .build();

    application.connect_activate(|application| {
        let runtime = Rc::new(Runtime::new().expect("create Tokio runtime"));
        let chart = Rc::new(RefCell::new(ChartState::new()));
        let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
        let feed = Rc::new(RefCell::new(FeedState {
            receiver,
            task: None,
        }));
        feed.borrow_mut().task = Some(runtime.spawn(run_market_feed(
            "BTCUSDT".to_owned(),
            Interval::OneMinute,
            sender,
        )));

        let toolbar = gtk4::Box::new(Orientation::Horizontal, 10);
        toolbar.set_margin_top(7);
        toolbar.set_margin_bottom(7);
        toolbar.set_margin_start(10);
        toolbar.set_margin_end(10);
        let brand = gtk4::Label::new(Some("CANDELA"));
        brand.add_css_class("title-4");
        let symbol_label = gtk4::Label::new(Some("Symbol"));
        let symbol = gtk4::DropDown::from_strings(&SYMBOLS);
        let timeframe_label = gtk4::Label::new(Some("Timeframe"));
        let intervals: Vec<String> = Interval::ALL
            .iter()
            .map(|value| value.as_str().to_owned())
            .collect();
        let interval_refs: Vec<&str> = intervals.iter().map(String::as_str).collect();
        let timeframe = gtk4::DropDown::from_strings(&interval_refs);
        let status = gtk4::Label::new(Some("Connecting to Binance..."));
        status.set_hexpand(true);
        status.set_halign(gtk4::Align::End);
        toolbar.append(&brand);
        toolbar.append(&gtk4::Separator::new(Orientation::Vertical));
        toolbar.append(&symbol_label);
        toolbar.append(&symbol);
        toolbar.append(&timeframe_label);
        toolbar.append(&timeframe);
        toolbar.append(&status);

        let drawing = DrawingArea::new();
        drawing.set_hexpand(true);
        drawing.set_vexpand(true);
        drawing.set_content_width(800);
        drawing.set_content_height(600);
        let draw_state = chart.clone();
        drawing.set_draw_func(move |_area, context, width, height| {
            draw_chart(context, width, height, &mut draw_state.borrow_mut());
        });

        let sidebar = gtk4::Frame::new(None);
        sidebar.set_size_request(40, -1);
        sidebar.set_hexpand(false);
        sidebar.set_vexpand(true);
        let paned = gtk4::Paned::new(Orientation::Horizontal);
        paned.set_start_child(Some(&drawing));
        paned.set_end_child(Some(&sidebar));
        paned.set_position(1216);
        paned.set_wide_handle(true);
        paned.set_resize_start_child(true);
        paned.set_resize_end_child(false);
        paned.set_shrink_end_child(false);

        let root = gtk4::Box::new(Orientation::Vertical, 0);
        root.append(&toolbar);
        root.append(&paned);
        let window = ApplicationWindow::builder()
            .application(application)
            .title("Candela GTK4 trading chart")
            .default_width(1280)
            .default_height(800)
            .child(&root)
            .build();

        let symbol_chart = chart.clone();
        let symbol_feed = feed.clone();
        let symbol_runtime = runtime.clone();
        let symbol_drawing = drawing.clone();
        let status_for_symbol = status.clone();
        let timeframe_for_symbol = timeframe.clone();
        symbol.connect_selected_notify(move |dropdown| {
            if let Some(next) = SYMBOLS.get(dropdown.selected() as usize) {
                let interval = Interval::ALL
                    .get(timeframe_for_symbol.selected() as usize)
                    .copied()
                    .unwrap_or(Interval::OneMinute);
                if symbol_chart.borrow().symbol != *next
                    || symbol_chart.borrow().interval != interval
                {
                    restart_feed(
                        &symbol_chart,
                        &symbol_feed,
                        &symbol_runtime,
                        (*next).to_owned(),
                        interval,
                    );
                    status_for_symbol.set_text(&symbol_chart.borrow().status);
                    symbol_drawing.queue_draw();
                }
            }
        });

        let interval_chart = chart.clone();
        let interval_feed = feed.clone();
        let interval_runtime = runtime.clone();
        let interval_drawing = drawing.clone();
        let status_for_interval = status.clone();
        let symbol_for_interval = symbol.clone();
        timeframe.connect_selected_notify(move |dropdown| {
            if let Some(next) = Interval::ALL.get(dropdown.selected() as usize).copied() {
                let next_symbol = SYMBOLS
                    .get(symbol_for_interval.selected() as usize)
                    .copied()
                    .unwrap_or("BTCUSDT");
                if interval_chart.borrow().interval != next
                    || interval_chart.borrow().symbol != next_symbol
                {
                    restart_feed(
                        &interval_chart,
                        &interval_feed,
                        &interval_runtime,
                        next_symbol.to_owned(),
                        next,
                    );
                    status_for_interval.set_text(&interval_chart.borrow().status);
                    interval_drawing.queue_draw();
                }
            }
        });

        install_drag(&drawing, chart.clone(), PointerButton::Primary, 1);
        install_drag(&drawing, chart.clone(), PointerButton::Secondary, 3);
        install_scroll(&drawing, chart.clone());

        let poll_chart = chart.clone();
        let poll_feed = feed.clone();
        let poll_drawing = drawing.clone();
        let poll_status = status.clone();
        glib::timeout_add_local(Duration::from_millis(33), move || {
            {
                let mut chart = poll_chart.borrow_mut();
                let mut feed = poll_feed.borrow_mut();
                apply_market_events(&mut chart, &mut feed.receiver);
                poll_status.set_text(&chart.status);
            }
            poll_drawing.queue_draw();
            glib::ControlFlow::Continue
        });

        window.present();
    });
    application.run();
}

fn install_drag(
    area: &DrawingArea,
    chart: Rc<RefCell<ChartState>>,
    button: PointerButton,
    gtk_button: u32,
) {
    let gesture = gtk4::GestureDrag::new();
    gesture.set_button(gtk_button);
    let origin = Rc::new(Cell::new((0.0_f64, 0.0_f64)));
    let begin_chart = chart.clone();
    let begin_area = area.clone();
    let begin_origin = origin.clone();
    gesture.connect_drag_begin(move |_gesture, x, y| {
        begin_origin.set((x, y));
        let width = begin_area.width().max(1) as f64;
        let height = begin_area.height().max(1) as f64;
        let layout = ChartLayout::compute(width, height);
        let x_plot = x - layout.plot.left;
        if !layout.is_valid() || !inside_plot(&layout, x_plot, y) {
            return;
        }
        let mut state = begin_chart.borrow_mut();
        state
            .interaction
            .set_screen_size(layout.plot_width(), height);
        let event = InteractionEvent::PointerDown(PointerDownEvent {
            button,
            x: x_plot,
            y,
            modifiers: Modifiers::default(),
        });
        dispatch_interaction(&mut state, &event, layout.plot.top, layout.plot.height());
    });
    let update_chart = chart.clone();
    let update_area = area.clone();
    let update_origin = origin.clone();
    gesture.connect_drag_update(move |_gesture, dx, dy| {
        let (start_x, start_y) = update_origin.get();
        let x = start_x + dx;
        let y = start_y + dy;
        let layout = ChartLayout::compute(
            update_area.width().max(1) as f64,
            update_area.height().max(1) as f64,
        );
        let mut state = update_chart.borrow_mut();
        if !state.interaction.is_gesture_active() {
            return;
        }
        let event = InteractionEvent::PointerDrag(PointerDragEvent {
            x: x - layout.plot.left,
            y,
        });
        dispatch_interaction(&mut state, &event, layout.plot.top, layout.plot.height());
        update_area.queue_draw();
    });
    let end_chart = chart;
    let end_area = area.clone();
    gesture.connect_drag_end(move |_gesture, _dx, _dy| {
        let mut state = end_chart.borrow_mut();
        let event = InteractionEvent::PointerUp(PointerUpEvent { button });
        dispatch_interaction(&mut state, &event, 0.0, 1.0);
        end_area.queue_draw();
    });
    area.add_controller(gesture);
}

fn install_scroll(area: &DrawingArea, chart: Rc<RefCell<ChartState>>) {
    let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::BOTH_AXES);
    let scroll_area = area.clone();
    scroll.connect_scroll(move |controller, dx, dy| {
        let Some((x, y)) = event_position_in_widget(controller.upcast_ref()) else {
            return glib::Propagation::Proceed;
        };
        let layout = ChartLayout::compute(
            scroll_area.width().max(1) as f64,
            scroll_area.height().max(1) as f64,
        );
        let x_plot = x - layout.plot.left;
        if !inside_plot(&layout, x_plot, y) {
            return glib::Propagation::Proceed;
        }
        let mut state = chart.borrow_mut();
        state
            .interaction
            .set_screen_size(layout.plot_width(), scroll_area.height().max(1) as f64);
        let event = InteractionEvent::Scroll(ScrollEvent {
            axis: None,
            delta_x: dx * 40.0,
            delta_y: dy * 40.0,
            x: x_plot,
            y,
            modifiers: Modifiers::default(),
        });
        dispatch_interaction(&mut state, &event, layout.plot.top, layout.plot.height());
        scroll_area.queue_draw();
        glib::Propagation::Stop
    });
    area.add_controller(scroll);
}

fn event_position_in_widget(controller: &gtk4::EventController) -> Option<(f64, f64)> {
    // GDK event positions are relative to the native surface, while the drawing
    // area's ChartLayout and interaction controller use widget-local coordinates.
    let widget = controller.widget()?;
    let root = widget.root()?;
    let (x, y) = controller.current_event()?.position()?;
    let point = root.compute_point(&widget, &gtk4::graphene::Point::new(x as f32, y as f32))?;
    Some((f64::from(point.x()), f64::from(point.y())))
}

fn dispatch_interaction(
    state: &mut ChartState,
    event: &InteractionEvent,
    pane_top: f64,
    pane_height: f64,
) {
    let ChartState {
        model,
        interaction,
        candles,
        ..
    } = state;
    let _ = interaction.on_event_in_pane_with_geometry(
        model,
        candles.len(),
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

fn draw_chart(context: &cairo::Context, width: i32, height: i32, state: &mut ChartState) {
    context.set_source_rgb(0.047, 0.067, 0.102);
    let _ = context.paint();
    if state.candles.is_empty() {
        draw_text(
            context,
            &state.status,
            width as f64 * 0.5,
            height as f64 * 0.5,
            RenderColor {
                red: 165,
                green: 176,
                blue: 194,
                alpha: 255,
            },
            0,
        );
        return;
    }
    let mut candles = Vec::with_capacity(state.candles.len());
    let mut volumes = Vec::with_capacity(state.candles.len());
    let mut min_price = f64::INFINITY;
    let mut max_price = f64::NEG_INFINITY;
    for candle in &state.candles {
        if let Some((ohlc, volume)) = candle.to_chart_points(state.interval) {
            min_price = min_price.min(candle.low);
            max_price = max_price.max(candle.high);
            candles.push(ohlc);
            volumes.push(volume);
        }
    }
    if candles.is_empty() {
        return;
    }
    let count = candles.len();
    if state
        .model
        .replace_paired_points(CANDLE_SERIES, candles, VOLUME_SERIES, volumes)
        .is_err()
    {
        return;
    }
    let layout = ChartLayout::compute(width as f64, height as f64);
    if !layout.is_valid() {
        return;
    }
    if state.needs_fit_content && state.history_loaded {
        state.model.fit_content(count, layout.plot_width());
        state.needs_fit_content = false;
    }
    let padding = ((max_price - min_price).abs() * 0.04)
        .max(max_price.abs() * 0.0005)
        .max(0.000001);
    state
        .model
        .vertical_viewport_mut()
        .update_auto_range(min_price - padding, max_price + padding);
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
        return;
    };
    let series = scene.build_series_layer(&layout);
    let overlay = scene.build_overlay_layer(&layout);
    paint_layer(context, &series, &overlay, &layout);
}

fn paint_layer(
    context: &cairo::Context,
    series: &candela_chart::scene::RenderLayer,
    overlay: &candela_chart::scene::RenderLayer,
    layout: &ChartLayout,
) {
    for line in &overlay.grid_lines {
        stroke_line(
            context,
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
            context,
            candle.center_x,
            candle.high_y,
            candle.center_x,
            candle.low_y,
            candle.wick_width.max(1.0),
            candle.color,
        );
        let top = candle.open_y.min(candle.close_y);
        let bottom = candle.open_y.max(candle.close_y).max(top + 1.0);
        set_color(context, candle.color);
        context.rectangle(
            (candle.center_x - candle.body_width.max(1.0) * 0.5) as f64,
            top as f64,
            candle.body_width.max(1.0) as f64,
            (bottom - top) as f64,
        );
        let _ = context.fill();
    }
    for bar in &series.volume_bars {
        stroke_line(
            context,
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
            context,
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
            context,
            &label.text,
            f64::from(label.x),
            f64::from(label.y),
            label.color,
            if label.right_aligned { 2 } else { 1 },
        );
    }
    for label in &overlay.volume_axis_labels {
        draw_text(
            context,
            &label.text,
            f64::from(label.x),
            f64::from(label.y),
            label.color,
            1,
        );
    }
    for label in &overlay.time_axis_labels {
        draw_text(
            context,
            &label.text,
            f64::from(label.x),
            f64::from(label.y),
            label.color,
            0,
        );
    }
    if let Some(marker) = &overlay.current_price_marker {
        stroke_line(
            context,
            marker.line_start_x,
            marker.y,
            marker.line_end_x,
            marker.y,
            marker.line_width,
            marker.line_color,
        );
        set_color(context, marker.color);
        context.rectangle(
            marker.axis_marker_left as f64,
            marker.axis_marker_top as f64,
            (marker.axis_marker_right - marker.axis_marker_left) as f64,
            (marker.axis_marker_bottom - marker.axis_marker_top) as f64,
        );
        let _ = context.fill();
        draw_text(
            context,
            &marker.label,
            (marker.axis_marker_left + marker.axis_marker_right) as f64 * 0.5,
            (marker.axis_marker_top + marker.axis_marker_bottom) as f64 * 0.5,
            RenderColor {
                red: 255,
                green: 255,
                blue: 255,
                alpha: 255,
            },
            0,
        );
    }
    set_color(
        context,
        RenderColor {
            red: 38,
            green: 48,
            blue: 65,
            alpha: 255,
        },
    );
    context.rectangle(
        layout.plot.left,
        layout.plot.top,
        layout.plot.width(),
        layout.plot.height(),
    );
    let _ = context.stroke();
}

fn stroke_line(
    context: &cairo::Context,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    width: f32,
    color: RenderColor,
) {
    set_color(context, color);
    context.set_line_width(width.max(1.0) as f64);
    context.move_to(x1 as f64, y1 as f64);
    context.line_to(x2 as f64, y2 as f64);
    let _ = context.stroke();
}

fn set_color(context: &cairo::Context, color: RenderColor) {
    context.set_source_rgba(
        color.red as f64 / 255.0,
        color.green as f64 / 255.0,
        color.blue as f64 / 255.0,
        color.alpha as f64 / 255.0,
    );
}

fn draw_text(context: &cairo::Context, text: &str, x: f64, y: f64, color: RenderColor, align: u8) {
    set_color(context, color);
    context.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
    context.set_font_size(10.0);
    if let Ok(extents) = context.text_extents(text) {
        let left = match align {
            0 => x - extents.width() * 0.5,
            2 => x - extents.width(),
            _ => x,
        };
        context.move_to(left, y + extents.height() * 0.35);
        let _ = context.show_text(text);
    }
}
