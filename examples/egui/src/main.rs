use candela_chart::{
    ChartModel, ChartScene, ChartSceneConfig,
    interaction::{
        InteractionEvent, Modifiers, PointerButton, PointerDownEvent, PointerDragEvent,
        PointerUpEvent, ScrollEvent, controller::InteractionController,
    },
    layout::ChartLayout,
    pane::PaneId,
    scene::RenderLayer,
    series::SeriesId,
};

use candela_example_support::{
    Interval, MarketCandle, MarketEvent, merge_history, run_market_feed,
};

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, Vec2};

use tokio::{runtime::Runtime, sync::mpsc::UnboundedReceiver};

const SYMBOLS: [&str; 5] = ["BTCUSDT", "ETHUSDT", "SOLUSDT", "BNBUSDT", "XRPUSDT"];

const CANDLE_SERIES: SeriesId = SeriesId::new(1);

const VOLUME_SERIES: SeriesId = SeriesId::new(2);

#[derive(Default)]
struct FitContentState {
    needs_fit_content: bool,
    history_loaded: bool,
}

struct TradingExample {
    runtime: Runtime,

    receiver: UnboundedReceiver<MarketEvent>,

    feed_task: Option<tokio::task::JoinHandle<()>>,

    symbol: String,

    interval: Interval,

    candles: Vec<MarketCandle>,

    status: String,

    model: ChartModel,

    interaction: InteractionController,

    fit_content: FitContentState,
}

impl TradingExample {
    fn new() -> Self {
        let runtime = Runtime::new().expect("create Tokio runtime");

        let (_sender, receiver) = tokio::sync::mpsc::unbounded_channel();

        let mut model = ChartModel::new();
        model
            .add_series(candela_chart::series::CandlestickSeries::new(CANDLE_SERIES))
            .expect("add candle series");
        model
            .add_histogram_series(candela_chart::histogram::HistogramSeries::new(
                VOLUME_SERIES,
            ))
            .expect("add volume series");

        let mut app = Self {
            runtime,

            receiver,

            feed_task: None,

            symbol: "BTCUSDT".to_owned(),

            interval: Interval::OneMinute,

            candles: Vec::new(),

            status: "Connecting to Binance...".to_owned(),

            model,

            interaction: InteractionController::new(1.0, 1.0),

            fit_content: FitContentState {
                needs_fit_content: true,
                history_loaded: false,
            },
        };

        app.restart_feed();

        app
    }

    fn restart_feed(&mut self) {
        if let Some(task) = self.feed_task.take() {
            task.abort();
        }

        // Give each feed its own channel so late events from an aborted task cannot
        // contaminate the newly selected symbol/timeframe.
        let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
        self.receiver = receiver;

        self.candles.clear();
        self.model.reset_viewports();
        self.fit_content.needs_fit_content = true;
        self.fit_content.history_loaded = false;

        self.status = format!("Loading {} | {}...", self.symbol, self.interval);

        self.feed_task = Some(self.runtime.spawn(run_market_feed(
            self.symbol.clone(),
            self.interval,
            sender,
        )));
    }

    fn receive_market_events(&mut self) {
        while let Ok(event) = self.receiver.try_recv() {
            match event {
                MarketEvent::Historical(candles) => {
                    merge_history(&mut self.candles, candles);
                    self.fit_content.history_loaded = true;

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
}

impl eframe::App for TradingExample {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.receive_market_events();

        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("CANDELA");

                ui.separator();

                ui.label("Symbol");

                let mut next_symbol = self.symbol.clone();

                egui::ComboBox::from_id_salt("symbol-selector")
                    .selected_text(&self.symbol)
                    .show_ui(ui, |ui| {
                        for symbol in SYMBOLS {
                            ui.selectable_value(&mut next_symbol, symbol.to_owned(), symbol);
                        }
                    });

                ui.label("Timeframe");

                let mut next_interval = self.interval;

                egui::ComboBox::from_id_salt("timeframe-selector")
                    .selected_text(self.interval.as_str())
                    .show_ui(ui, |ui| {
                        for interval in Interval::ALL {
                            ui.selectable_value(&mut next_interval, interval, interval.as_str());
                        }
                    });

                if next_symbol != self.symbol || next_interval != self.interval {
                    self.symbol = next_symbol;

                    self.interval = next_interval;

                    self.restart_feed();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(&self.status);
                });
            });
        });

        egui::SidePanel::right("chart-sidebar")
            .resizable(true)
            .default_width(64.0)
            .min_width(40.0)
            .show(ctx, |ui| {
                ui.painter()
                    .rect_filled(ui.max_rect(), 0.0, Color32::from_rgb(19, 25, 36));
                ui.painter().line_segment(
                    [ui.max_rect().left_top(), ui.max_rect().left_bottom()],
                    Stroke::new(1.0_f32, Color32::from_rgb(42, 51, 66)),
                );
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            let chart_rect = ui.available_rect_before_wrap();
            draw_chart(
                ui,
                chart_rect,
                &self.candles,
                self.interval,
                &mut self.model,
                &mut self.interaction,
                &mut self.fit_content,
            );
        });

        ctx.request_repaint_after(std::time::Duration::from_millis(33));
    }
}

fn draw_chart(
    ui: &mut egui::Ui,
    rect: Rect,
    candles: &[MarketCandle],
    interval: Interval,
    model: &mut ChartModel,
    interaction: &mut InteractionController,
    fit_content: &mut FitContentState,
) {
    let response = ui.interact(
        rect,
        ui.id().with("candela-chart-canvas"),
        egui::Sense::click_and_drag(),
    );
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 0.0, Color32::from_rgb(12, 17, 27));

    if candles.is_empty() {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Waiting for Binance market data...",
            FontId::proportional(14.0),
            Color32::GRAY,
        );

        return;
    }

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
        return;
    }

    let logical_count = candle_points.len();
    if model
        .replace_paired_points(CANDLE_SERIES, candle_points, VOLUME_SERIES, volume_points)
        .is_err()
    {
        return;
    }

    let layout = ChartLayout::compute(rect.width() as f64, rect.height() as f64);
    if !layout.is_valid() {
        return;
    }

    if fit_content.needs_fit_content && fit_content.history_loaded {
        let _ = model.fit_content(logical_count, layout.plot_width());
        fit_content.needs_fit_content = false;
    }

    let padding = ((max_price - min_price).abs() * 0.04)
        .max(max_price.abs() * 0.0005)
        .max(0.000001);
    let _ = model
        .vertical_viewport_mut()
        .update_auto_range(min_price - padding, max_price + padding);

    // Candela's horizontal viewport is expressed in plot-local coordinates,
    // excluding the left gutter and right price-axis reservation.
    interaction.set_screen_size(layout.plot_width(), rect.height() as f64);
    let pointer = ui.input(|input| input.pointer.interact_pos());
    let local_pointer = pointer.map(|point| (point.x - rect.left(), point.y - rect.top()));
    let plot_pointer = local_pointer.map(|(x, y)| (x - layout.plot.left as f32, y));
    let pointer_in_plot = local_pointer.is_some_and(|(x, y)| {
        x >= layout.plot.left as f32
            && x <= layout.plot.right as f32
            && y >= layout.plot.top as f32
            && y <= layout.plot.bottom as f32
    });
    let modifiers = ui.input(|input| Modifiers {
        shift: input.modifiers.shift,
        ctrl: input.modifiers.ctrl,
        alt: input.modifiers.alt,
    });

    if response.hovered()
        && pointer_in_plot
        && let Some((x, y)) = plot_pointer
    {
        for (button, egui_button) in [
            (PointerButton::Primary, egui::PointerButton::Primary),
            (PointerButton::Secondary, egui::PointerButton::Secondary),
        ] {
            if ui.input(|input| input.pointer.button_pressed(egui_button)) {
                let event = InteractionEvent::PointerDown(PointerDownEvent {
                    button,
                    x: x as f64,
                    y: y as f64,
                    modifiers,
                });
                let _ = interaction.on_event_in_pane_with_geometry(
                    model,
                    logical_count,
                    &event,
                    PaneId::PRIMARY,
                    layout.plot.top,
                    layout.plot.height(),
                );
            }
        }
    }

    if response.dragged()
        && interaction.is_gesture_active()
        && let Some((x, y)) = plot_pointer
    {
        let event = InteractionEvent::PointerDrag(PointerDragEvent {
            x: x as f64,
            y: y as f64,
        });
        let _ = interaction.on_event_in_pane_with_geometry(
            model,
            logical_count,
            &event,
            PaneId::PRIMARY,
            layout.plot.top,
            layout.plot.height(),
        );
    }

    for (button, egui_button) in [
        (PointerButton::Primary, egui::PointerButton::Primary),
        (PointerButton::Secondary, egui::PointerButton::Secondary),
    ] {
        if ui.input(|input| input.pointer.button_released(egui_button)) {
            let event = InteractionEvent::PointerUp(PointerUpEvent { button });
            let _ = interaction.on_event_in_pane_with_geometry(
                model,
                logical_count,
                &event,
                PaneId::PRIMARY,
                layout.plot.top,
                layout.plot.height(),
            );
        }
    }

    if response.hovered()
        && pointer_in_plot
        && let Some((x, y)) = plot_pointer
    {
        let delta = ui.input(|input| input.smooth_scroll_delta);
        if delta != Vec2::ZERO {
            let event = InteractionEvent::Scroll(ScrollEvent {
                delta_x: delta.x as f64,
                delta_y: delta.y as f64,
                axis: None,
                x: x as f64,
                y: y as f64,
                modifiers,
            });
            let _ = interaction.on_event_in_pane_with_geometry(
                model,
                logical_count,
                &event,
                PaneId::PRIMARY,
                layout.plot.top,
                layout.plot.height(),
            );
        }
    }

    let scene = match ChartScene::from_model(
        model,
        CANDLE_SERIES,
        VOLUME_SERIES,
        ChartSceneConfig {
            screen_width: rect.width() as f64,

            screen_height: rect.height() as f64,

            ..ChartSceneConfig::default()
        },
    ) {
        Ok(scene) => scene,

        Err(_) => return,
    };

    let series = scene.build_series_layer(&layout);

    let overlay = scene.build_overlay_layer(&layout);

    paint_layer(&painter, rect, &series, &overlay, &layout);
}

fn paint_layer(
    painter: &egui::Painter,

    rect: Rect,

    series: &RenderLayer,

    overlay: &RenderLayer,

    layout: &ChartLayout,
) {
    let point = |x: f32, y: f32| Pos2::new(rect.left() + x, rect.top() + y);

    for line in &overlay.grid_lines {
        painter.line_segment(
            [
                point(line.start_x, line.start_y),
                point(line.end_x, line.end_y),
            ],
            Stroke::new(line.width, color(line.color)),
        );
    }

    for candle in &series.candles {
        let stroke = Stroke::new(candle.wick_width.max(1.0), color(candle.color));

        painter.line_segment(
            [
                point(candle.center_x, candle.high_y),
                point(candle.center_x, candle.low_y),
            ],
            stroke,
        );

        let top = candle.open_y.min(candle.close_y);

        let bottom = candle.open_y.max(candle.close_y).max(top + 1.0);

        let left = candle.center_x - candle.body_width.max(1.0) * 0.5;

        let right = candle.center_x + candle.body_width.max(1.0) * 0.5;

        painter.rect_filled(
            Rect::from_min_max(point(left, top), point(right, bottom)),
            0.0,
            color(candle.color),
        );
    }

    for bar in &series.volume_bars {
        let x = rect.left() + bar.center_x;

        painter.line_segment(
            [
                Pos2::new(x, rect.top() + bar.base_y),
                Pos2::new(x, rect.top() + bar.base_y - bar.height),
            ],
            Stroke::new(3.0_f32, color(bar.color)),
        );
    }

    for divider in &overlay.dividers {
        painter.line_segment(
            [
                point(divider.start_x, divider.start_y),
                point(divider.end_x, divider.end_y),
            ],
            Stroke::new(divider.width, color(divider.color)),
        );
    }

    for label in &overlay.price_axis_labels {
        painter.text(
            point(label.x, label.y),
            if label.right_aligned {
                Align2::RIGHT_CENTER
            } else {
                Align2::LEFT_CENTER
            },
            &label.text,
            FontId::proportional(10.0),
            color(label.color),
        );
    }

    for label in &overlay.time_axis_labels {
        painter.text(
            point(label.x, label.y),
            Align2::CENTER_TOP,
            &label.text,
            FontId::proportional(10.0),
            color(label.color),
        );
    }

    if let Some(marker) = &overlay.current_price_marker {
        painter.line_segment(
            [
                point(marker.line_start_x, marker.y),
                point(marker.line_end_x, marker.y),
            ],
            Stroke::new(marker.line_width, color(marker.line_color)),
        );

        let badge = Rect::from_min_max(
            point(marker.axis_marker_left, marker.axis_marker_top),
            point(marker.axis_marker_right, marker.axis_marker_bottom),
        );

        painter.rect_filled(
            badge,
            marker.marker_corner_radius as f32,
            color(marker.color),
        );

        painter.text(
            badge.center(),
            Align2::CENTER_CENTER,
            &marker.label,
            FontId::proportional(marker.label_font_size),
            Color32::WHITE,
        );
    }

    painter.rect_stroke(
        Rect::from_min_max(
            point(layout.plot.left as f32, layout.plot.top as f32),
            point(layout.plot.right as f32, layout.plot.bottom as f32),
        ),
        0.0,
        Stroke::new(1.0_f32, Color32::from_rgb(34, 43, 57)),
        StrokeKind::Inside,
    );
}

fn color(value: candela_chart::RenderColor) -> Color32 {
    Color32::from_rgba_unmultiplied(value.red, value.green, value.blue, value.alpha)
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([760.0, 480.0]),

        ..Default::default()
    };

    eframe::run_native(
        "Candela - egui trading chart",
        options,
        Box::new(|_cc| Ok(Box::new(TradingExample::new()))),
    )
}
