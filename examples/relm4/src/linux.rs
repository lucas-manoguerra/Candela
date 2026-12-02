use std::{
    cell::{Cell, RefCell},
    rc::Rc,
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
use relm4::{
    gtk::{self, cairo, prelude::*},
    prelude::*,
    tokio,
};
use tokio::sync::{mpsc, watch};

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
        self.status = format!("Loading {} | {}...", self.symbol, self.interval);
    }
}

#[derive(Debug)]
enum AppMsg {
    SelectSymbol(String),
    SelectInterval(String),
}

enum CommandOutput {
    Market { generation: u64, event: MarketEvent },
}

struct AppModel {
    chart: Rc<RefCell<ChartState>>,
    chart_area: Option<gtk::DrawingArea>,
    generation: u64,
    feed_cancel: watch::Sender<u64>,
}

#[relm4::component]
impl Component for AppModel {
    type Init = ();
    type Input = AppMsg;
    type Output = ();
    type CommandOutput = CommandOutput;

    view! {
        gtk::ApplicationWindow {
            set_title: Some("Candela · Relm4 trading chart"),
            set_default_size: (1280, 800),
            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                set_spacing: 0,
                gtk::Box {
                    set_orientation: gtk::Orientation::Horizontal,
                    set_spacing: 8,
                    set_margin_start: 10,
                    set_margin_end: 10,
                    set_margin_top: 6,
                    set_margin_bottom: 6,
                    gtk::Label { set_label: "CANDELA", },
                    gtk::Separator { set_orientation: gtk::Orientation::Vertical, },
                    gtk::Label { set_label: "Symbol", },
                    #[name(symbol_selector)]
                    gtk::ComboBoxText {
                        append_text: "BTCUSDT",
                        append_text: "ETHUSDT",
                        append_text: "SOLUSDT",
                        append_text: "BNBUSDT",
                        append_text: "XRPUSDT",
                        set_active: Some(0),
                        connect_changed[sender] => move |combo| {
                            if let Some(symbol) = combo.active_text() {
                                sender.input(AppMsg::SelectSymbol(symbol.to_string()));
                            }
                        },
                    },
                    gtk::Label { set_label: "Timeframe", },
                    #[name(interval_selector)]
                    gtk::ComboBoxText {
                        append_text: "1m",
                        append_text: "3m",
                        append_text: "5m",
                        append_text: "15m",
                        append_text: "30m",
                        append_text: "1h",
                        append_text: "2h",
                        append_text: "4h",
                        append_text: "1d",
                        append_text: "1w",
                        set_active: Some(0),
                        connect_changed[sender] => move |combo| {
                            if let Some(interval) = combo.active_text() {
                                sender.input(AppMsg::SelectInterval(interval.to_string()));
                            }
                        },
                    },
                    gtk::Box { set_hexpand: true, },
                    gtk::Label {
                        #[watch]
                        set_label: &model.chart.borrow().status,
                    },
                },
                gtk::Separator { set_orientation: gtk::Orientation::Horizontal, },
                #[name(paned)]
                gtk::Paned {
                    set_orientation: gtk::Orientation::Horizontal,
                    set_wide_handle: true,
                    set_resize_end_child: false,
                    set_shrink_end_child: false,
                    set_position: 1216,
                    set_vexpand: true,
                    set_hexpand: true,
                    #[wrap(Some)]
                    set_start_child = &gtk::DrawingArea {
                        set_hexpand: true,
                        set_vexpand: true,
                        set_content_width: 1000,
                        set_content_height: 700,
                    },
                    #[wrap(Some)]
                    set_end_child = &gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        set_size_request: (40, -1),
                        set_hexpand: false,
                    },
                },
            }
        }
    }

    fn init(
        _: Self::Init,
        _root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let (feed_cancel, _) = watch::channel(0_u64);
        let model = Self {
            chart: Rc::new(RefCell::new(ChartState::new())),
            chart_area: None,
            generation: 0,
            feed_cancel,
        };
        let widgets = view_output!();
        let chart_area = widgets
            .paned
            .start_child()
            .and_then(|child| child.downcast::<gtk::DrawingArea>().ok())
            .expect("Paned start child must be the chart drawing area");
        model.chart_area.replace(chart_area.clone());
        let draw_state = model.chart.clone();
        chart_area.set_draw_func(move |_, context, width, height| {
            draw_chart(context, width, height, &mut draw_state.borrow_mut());
        });
        install_drag(
            &widgets.chart_area,
            model.chart.clone(),
            sender.clone(),
            PointerButton::Primary,
            gtk::gdk::BUTTON_PRIMARY,
        );
        install_drag(
            &widgets.chart_area,
            model.chart.clone(),
            sender.clone(),
            PointerButton::Secondary,
            gtk::gdk::BUTTON_SECONDARY,
        );
        install_scroll(&chart_area, model.chart.clone());
        model.start_feed(sender);
        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>, _root: &Self::Root) {
        match msg {
            AppMsg::SelectSymbol(symbol) if SYMBOLS.contains(&symbol.as_str()) => {
                self.chart.borrow_mut().reset_market(Some(symbol), None);
                self.start_feed(sender);
            }
            AppMsg::SelectInterval(value) => {
                if let Some(interval) = Interval::ALL
                    .into_iter()
                    .find(|candidate| candidate.as_str() == value)
                {
                    self.chart.borrow_mut().reset_market(None, Some(interval));
                    self.start_feed(sender);
                }
            }
            _ => {}
        }
        self.redraw();
    }

    fn update_cmd(
        &mut self,
        output: Self::CommandOutput,
        _sender: ComponentSender<Self>,
        _root: &Self::Root,
    ) {
        match output {
            CommandOutput::Market { generation, event } if generation == self.generation => {
                let mut chart = self.chart.borrow_mut();
                match event {
                    MarketEvent::Historical(candles) => {
                        merge_history(&mut chart.candles, candles);
                        chart.history_loaded = true;
                        chart.status = format!("{} candles | Live", chart.candles.len());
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
            _ => {}
        }
        self.redraw();
    }
}

impl AppModel {
    fn start_feed(&mut self, sender: ComponentSender<Self>) {
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.feed_cancel.send_replace(generation);
        let mut cancel = self.feed_cancel.subscribe();
        let (symbol, interval) = {
            let chart = self.chart.borrow();
            (chart.symbol.clone(), chart.interval)
        };
        let (feed_sender, mut feed_receiver) = mpsc::unbounded_channel();
        sender.command(move |out, shutdown| {
            shutdown.register(async move {
                let feed = run_market_feed(symbol, interval, feed_sender);
                tokio::pin!(feed);
                loop {
                    tokio::select! {
                        changed = cancel.changed() => {
                            if changed.is_err() { break; }
                            break;
                        }
                        _ = &mut feed => break,
                        event = feed_receiver.recv() => {
                            let Some(event) = event else { break; };
                            if out.send(CommandOutput::Market { generation, event }).is_err() { break; }
                        }
                    }
                }
            }).drop_on_shutdown()
        });
    }

    fn redraw(&self) {
        if let Some(area) = &self.chart_area {
            area.queue_draw();
        }
    }
}

pub fn run() {
    RelmApp::new("com.candela.relm4-example").run::<AppModel>(());
}

fn install_drag(
    area: &gtk::DrawingArea,
    chart: Rc<RefCell<ChartState>>,
    sender: ComponentSender<AppModel>,
    button: PointerButton,
    gtk_button: u32,
) {
    let gesture = gtk::GestureDrag::new();
    gesture.set_button(gtk_button);
    let origin = Rc::new(Cell::new((0.0_f64, 0.0_f64)));
    let begin_chart = chart.clone();
    let begin_area = area.clone();
    let begin_origin = origin.clone();
    gesture.connect_drag_begin(move |_gesture, x, y| {
        begin_origin.set((x, y));
        let layout = ChartLayout::compute(
            begin_area.width().max(1) as f64,
            begin_area.height().max(1) as f64,
        );
        let x_plot = x - layout.plot.left;
        if !inside_plot(&layout, x_plot, y) {
            return;
        }
        let mut state = begin_chart.borrow_mut();
        state
            .interaction
            .set_screen_size(layout.plot_width(), begin_area.height().max(1) as f64);
        dispatch_interaction(
            &mut state,
            &InteractionEvent::PointerDown(PointerDownEvent {
                button,
                x: x_plot,
                y,
                modifiers: Modifiers::default(),
            }),
            layout.plot.top,
            layout.plot.height(),
        );
    });
    let update_chart = chart.clone();
    let update_area = area.clone();
    let update_origin = origin.clone();
    gesture.connect_drag_update(move |_gesture, dx, dy| {
        let (start_x, start_y) = update_origin.get();
        let layout = ChartLayout::compute(
            update_area.width().max(1) as f64,
            update_area.height().max(1) as f64,
        );
        let mut state = update_chart.borrow_mut();
        if !state.interaction.is_gesture_active() {
            return;
        }
        dispatch_interaction(
            &mut state,
            &InteractionEvent::PointerDrag(PointerDragEvent {
                x: start_x + dx - layout.plot.left,
                y: start_y + dy,
            }),
            layout.plot.top,
            layout.plot.height(),
        );
        update_area.queue_draw();
    });
    let end_chart = chart;
    let end_area = area.clone();
    gesture.connect_drag_end(move |_gesture, _, _| {
        let mut state = end_chart.borrow_mut();
        dispatch_interaction(
            &mut state,
            &InteractionEvent::PointerUp(PointerUpEvent { button }),
            0.0,
            1.0,
        );
        end_area.queue_draw();
    });
    area.add_controller(gesture);
}

fn install_scroll(area: &gtk::DrawingArea, chart: Rc<RefCell<ChartState>>) {
    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
    let scroll_area = area.clone();
    scroll.connect_scroll(move |controller, dx, dy| {
        let Some((x, y)) = event_position_in_widget(controller.upcast_ref()) else {
            return gtk::glib::Propagation::Proceed;
        };
        let layout = ChartLayout::compute(
            scroll_area.width().max(1) as f64,
            scroll_area.height().max(1) as f64,
        );
        let x_plot = x - layout.plot.left;
        if !inside_plot(&layout, x_plot, y) {
            return gtk::glib::Propagation::Proceed;
        }
        let mut state = chart.borrow_mut();
        state
            .interaction
            .set_screen_size(layout.plot_width(), scroll_area.height().max(1) as f64);
        dispatch_interaction(
            &mut state,
            &InteractionEvent::Scroll(ScrollEvent {
                axis: None,
                delta_x: dx * 40.0,
                delta_y: dy * 40.0,
                x: x_plot,
                y,
                modifiers: Modifiers::default(),
            }),
            layout.plot.top,
            layout.plot.height(),
        );
        scroll_area.queue_draw();
        gtk::glib::Propagation::Stop
    });
    area.add_controller(scroll);
}

fn event_position_in_widget(controller: &gtk::EventController) -> Option<(f64, f64)> {
    let widget = controller.widget()?;
    let root = widget.root()?;
    let (x, y) = controller.current_event()?.position()?;
    let point = root.compute_point(&widget, &gtk::graphene::Point::new(x as f32, y as f32))?;
    Some((f64::from(point.x()), f64::from(point.y())))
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
        let _ = state.model.fit_content(count, layout.plot_width());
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
