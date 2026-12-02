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
use dioxus::{
    html::{InteractionElementOffset, PointerInteraction, ResizeEvent, input_data::MouseButton},
    prelude::*,
};
use futures_util::StreamExt;
use tokio::sync::mpsc;

const WIDTH: f64 = 1200.0;
const HEIGHT: f64 = 700.0;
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
    active_button: Option<PointerButton>,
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
            active_button: None,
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

#[derive(Clone)]
struct FeedCommand {
    generation: u64,
    symbol: String,
    interval: Interval,
}

fn apply_market_event(state: &mut ChartState, event: MarketEvent) {
    match event {
        MarketEvent::Historical(candles) => {
            merge_history(&mut state.candles, candles);
            state.history_loaded = true;
            state.status = format!("{} candles | Live", state.candles.len());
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
        }
        MarketEvent::Status(status) => state.status = status,
        MarketEvent::Error(error) => state.status = error,
    }
}

fn dispatch(state: &mut ChartState, event: &InteractionEvent, layout: &ChartLayout) {
    let _ = state.interaction.on_event_in_pane_with_geometry(
        &mut state.model,
        state.candles.len(),
        event,
        PaneId::PRIMARY,
        layout.plot.top,
        layout.plot.height(),
    );
}

fn inside_plot(layout: &ChartLayout, x: f64, y: f64) -> bool {
    layout.is_valid()
        && x >= layout.plot.left
        && x <= layout.plot.right
        && y >= layout.plot.top
        && y <= layout.plot.bottom
}

fn plot_local_x(layout: &ChartLayout, x: f64) -> f64 {
    x - layout.plot.left
}

fn svg_color(color: RenderColor) -> String {
    format!(
        "rgba({},{},{},{:.3})",
        color.red,
        color.green,
        color.blue,
        color.alpha as f64 / 255.0
    )
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn render_svg(state: &mut ChartState, width: f64, height: f64) -> String {
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" preserveAspectRatio="none"><rect width="100%" height="100%" fill="#0c1422"/>"##
    );
    if state.candles.is_empty() {
        svg.push_str(&format!(
            r##"<text x="{}" y="{}" fill="#a5b0c2" text-anchor="middle" dominant-baseline="middle" font-family="sans-serif" font-size="13">{}</text></svg>"##,
            width * 0.5,
            height * 0.5,
            escape_xml(&state.status)
        ));
        return svg;
    }

    let mut candles = Vec::with_capacity(state.candles.len());
    let mut volumes = Vec::with_capacity(state.candles.len());
    for candle in &state.candles {
        if let Some((ohlc, volume)) = candle.to_chart_points(state.interval) {
            candles.push(ohlc);
            volumes.push(volume);
        }
    }
    if candles.is_empty()
        || state
            .model
            .replace_paired_points(CANDLE_SERIES, candles, VOLUME_SERIES, volumes)
            .is_err()
    {
        svg.push_str("</svg>");
        return svg;
    }

    let layout = ChartLayout::compute(width, height);
    if !layout.is_valid() {
        svg.push_str("</svg>");
        return svg;
    }
    let count = state.candles.len();
    if state.needs_fit_content && state.history_loaded {
        let _ = state.model.fit_content(count, layout.plot_width());
        state.needs_fit_content = false;
    }
    if let Some(range) = state
        .model
        .horizontal_viewport()
        .visible_range(count.checked_sub(1), layout.plot_width())
    {
        let _ = update_model_auto_ranges(&mut state.model, range);
    }
    let Ok(scene) = ChartScene::from_model(
        &state.model,
        CANDLE_SERIES,
        VOLUME_SERIES,
        ChartSceneConfig {
            screen_width: width,
            screen_height: height,
            ..Default::default()
        },
    ) else {
        svg.push_str("</svg>");
        return svg;
    };
    let series = scene.build_series_layer(&layout);
    let overlay = scene.build_overlay_layer(&layout);

    for line in &overlay.grid_lines {
        svg.push_str(&format!(
            r##"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{}" stroke-width="{}"/>"##,
            line.start_x,
            line.start_y,
            line.end_x,
            line.end_y,
            svg_color(line.color),
            line.width
        ));
    }
    for candle in &series.candles {
        let color = svg_color(candle.color);
        let top = candle.open_y.min(candle.close_y);
        let bottom = candle.open_y.max(candle.close_y).max(top + 1.0);
        let body_width = candle.body_width.max(1.0);
        svg.push_str(&format!(
            r##"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{}" stroke-width="{}"/><rect x="{}" y="{}" width="{}" height="{}" fill="{}"/>"##,
            candle.center_x, candle.high_y, candle.center_x, candle.low_y, color, candle.wick_width.max(1.0),
            candle.center_x - body_width * 0.5, top, body_width, bottom - top, color
        ));
    }
    for bar in &series.volume_bars {
        svg.push_str(&format!(
            r##"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{}" stroke-width="3"/>"##,
            bar.center_x,
            bar.base_y,
            bar.center_x,
            bar.base_y - bar.height,
            svg_color(bar.color)
        ));
    }
    for divider in &overlay.dividers {
        svg.push_str(&format!(
            r##"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{}" stroke-width="{}"/>"##,
            divider.start_x,
            divider.start_y,
            divider.end_x,
            divider.end_y,
            svg_color(divider.color),
            divider.width
        ));
    }
    for label in &overlay.price_axis_labels {
        let anchor = if label.right_aligned { "end" } else { "start" };
        svg.push_str(&format!(
            r##"<text x="{}" y="{}" fill="{}" text-anchor="{}" dominant-baseline="middle" font-family="sans-serif" font-size="10">{}</text>"##,
            label.x, label.y, svg_color(label.color), anchor, escape_xml(&label.text)
        ));
    }
    for label in &overlay.volume_axis_labels {
        svg.push_str(&format!(
            r##"<text x="{}" y="{}" fill="{}" text-anchor="end" dominant-baseline="middle" font-family="sans-serif" font-size="10">{}</text>"##,
            label.x, label.y, svg_color(label.color), escape_xml(&label.text)
        ));
    }
    for label in &overlay.time_axis_labels {
        svg.push_str(&format!(
            r##"<text x="{}" y="{}" fill="{}" text-anchor="middle" dominant-baseline="hanging" font-family="sans-serif" font-size="10">{}</text>"##,
            label.x, label.y, svg_color(label.color), escape_xml(&label.text)
        ));
    }
    if let Some(marker) = &overlay.current_price_marker {
        svg.push_str(&format!(
            r##"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{}" stroke-width="{}"/><rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{}"/><text x="{}" y="{}" fill="#ffffff" text-anchor="middle" dominant-baseline="middle" font-family="sans-serif" font-size="{}">{}</text>"##,
            marker.line_start_x, marker.y, marker.line_end_x, marker.y, svg_color(marker.line_color), marker.line_width,
            marker.axis_marker_left, marker.axis_marker_top,
            marker.axis_marker_right - marker.axis_marker_left, marker.axis_marker_bottom - marker.axis_marker_top,
            marker.marker_corner_radius, svg_color(marker.color),
            (marker.axis_marker_left + marker.axis_marker_right) * 0.5,
            (marker.axis_marker_top + marker.axis_marker_bottom) * 0.5,
            marker.label_font_size, escape_xml(&marker.label)
        ));
    }
    svg.push_str(&format!(
        r##"<rect x="{}" y="{}" width="{}" height="{}" fill="none" stroke="#263041" stroke-width="1"/></svg>"##,
        layout.plot.left, layout.plot.top, layout.plot.width(), layout.plot.height()
    ));
    svg
}

fn app() -> Element {
    let mut chart = use_signal(ChartState::new);
    let mut revision = use_signal(|| 0_u64);
    // Subscribe to an explicit render revision. ChartModel is mutated while
    // composing SVG, so the chart signal itself must remain untracked here.
    let _revision = revision();
    let mut generation = use_signal(|| 0_u64);
    let mut sidebar_width = use_signal(|| 64.0_f64);
    let mut resizing_sidebar = use_signal(|| false);
    let mut last_resize_x = use_signal(|| 0.0_f64);
    let mut viewport_width = use_signal(|| WIDTH);
    let mut viewport_height = use_signal(|| HEIGHT);

    let feed = use_coroutine(move |mut commands: UnboundedReceiver<FeedCommand>| {
        let mut chart = chart;
        let mut generation = generation;
        async move {
            let initial = {
                let state = chart.peek();
                FeedCommand {
                    generation: 1,
                    symbol: state.symbol.clone(),
                    interval: state.interval,
                }
            };
            generation.set(1);
            let mut next = Some(initial);
            loop {
                let command = match next.take() {
                    Some(command) => command,
                    None => match commands.next().await {
                        Some(command) => command,
                        None => break,
                    },
                };
                let current_generation = command.generation;
                let (event_sender, mut event_receiver) = mpsc::unbounded_channel();
                let mut feed_future = Box::pin(run_market_feed(
                    command.symbol,
                    command.interval,
                    event_sender,
                ));
                loop {
                    tokio::select! {
                        command = commands.next() => match command {
                            Some(command) => { next = Some(command); break; }
                            None => return,
                        },
                        event = event_receiver.recv() => {
                            if let Some(event) = event {
                                if generation() == current_generation {
                                    chart.with_mut(|state| apply_market_event(state, event));
                                    *revision.write() += 1;
                                }
                            } else { break; }
                        },
                        _ = &mut feed_future => break,
                    }
                }
            }
        }
    });

    let width = viewport_width();
    let height = viewport_height();
    let svg = {
        let mut state = chart.write();
        render_svg(&mut state, width, height)
    };
    let snapshot = chart.peek();
    let current_symbol = snapshot.symbol.clone();
    let current_interval = snapshot.interval;
    let status = snapshot.status.clone();

    rsx! {
        style { {STYLE} }
        div {
            class: "window",
            onmousemove: move |event: MouseEvent| {
                if resizing_sidebar() {
                    let x = event.data().client_coordinates().x;
                    let delta = last_resize_x() - x;
                    sidebar_width.set((sidebar_width() + delta).clamp(40.0, 600.0));
                    last_resize_x.set(x);
                }
            },
            onmouseup: move |_| {
                resizing_sidebar.set(false);
                let layout = ChartLayout::compute(width, height);
                chart.with_mut(|state| {
                    if let Some(button) = state.active_button.take() {
                        dispatch(state, &InteractionEvent::PointerUp(PointerUpEvent { button }), &layout);
                    }
                });
                *revision.write() += 1;
            },
            div { class: "toolbar",
                div { class: "brand", "CANDELA" }
                div { class: "separator" }
                label { "Symbol" }
                select {
                    value: "{current_symbol}",
                    onchange: move |event: FormEvent| {
                        let symbol = event.value();
                        if SYMBOLS.contains(&symbol.as_str()) {
                            chart.with_mut(|state| state.reset_market(Some(symbol.clone()), None));
                            let next = generation() + 1;
                            generation.set(next);
                            feed.send(FeedCommand { generation: next, symbol, interval: current_interval });
                            *revision.write() += 1;
                        }
                    },
                    for symbol in SYMBOLS { option { value: "{symbol}", "{symbol}" } }
                }
                label { "Timeframe" }
                select {
                    value: "{current_interval.as_str()}",
                    onchange: move |event: FormEvent| {
                        let value = event.value();
                        if let Some(interval) = Interval::ALL.into_iter().find(|item| item.as_str() == value) {
                            chart.with_mut(|state| state.reset_market(None, Some(interval)));
                            let next = generation() + 1;
                            generation.set(next);
                            feed.send(FeedCommand { generation: next, symbol: current_symbol.clone(), interval });
                            *revision.write() += 1;
                        }
                    },
                    for interval in Interval::ALL { option { value: "{interval.as_str()}", "{interval}" } }
                }
                div { class: "toolbar-spacer" }
                div { class: "status", "{status}" }
            }
            div { class: "content",
                div {
                    class: "chart",
                    onresize: move |event: ResizeEvent| {
                        if let Ok(size) = event.data().get_content_box_size()
                            && size.width > 0.0
                            && size.height > 0.0
                        {
                            if (viewport_width() - size.width).abs() > 0.5 {
                                viewport_width.set(size.width);
                            }
                            if (viewport_height() - size.height).abs() > 0.5 {
                                viewport_height.set(size.height);
                            }
                        }
                    },
                    onmousedown: move |event: MouseEvent| {
                        let point = event.data().element_coordinates();
                        let layout = ChartLayout::compute(width, height);
                        if let Some(button) = event.data().trigger_button() {
                            let button = match button {
                                MouseButton::Primary => Some(PointerButton::Primary),
                                MouseButton::Secondary => Some(PointerButton::Secondary),
                                _ => None,
                            };
                            if let Some(button) = button.filter(|_| inside_plot(&layout, point.x, point.y)) {
                                chart.with_mut(|state| {
                                    state.active_button = Some(button);
                                    state.interaction.set_screen_size(layout.plot_width(), height);
                                    dispatch(state, &InteractionEvent::PointerDown(PointerDownEvent {
                                        button, x: plot_local_x(&layout, point.x), y: point.y, modifiers: Modifiers::default(),
                                    }), &layout);
                                });
                                *revision.write() += 1;
                            }
                        }
                    },
                    onmousemove: move |event: MouseEvent| {
                        let point = event.data().element_coordinates();
                        let layout = ChartLayout::compute(width, height);
                        let changed = chart.with_mut(|state| {
                            if state.interaction.is_gesture_active() {
                                dispatch(state, &InteractionEvent::PointerDrag(PointerDragEvent { x: plot_local_x(&layout, point.x), y: point.y }), &layout);
                                true
                            } else {
                                false
                            }
                        });
                        if changed {
                            *revision.write() += 1;
                        }
                    },
                    onwheel: move |event: WheelEvent| {
                        event.prevent_default();
                        let point = event.data().element_coordinates();
                        let delta = event.data().delta().strip_units();
                        let layout = ChartLayout::compute(width, height);
                        if inside_plot(&layout, point.x, point.y) {
                            chart.with_mut(|state| {
                                state.interaction.set_screen_size(layout.plot_width(), height);
                                dispatch(state, &InteractionEvent::Scroll(ScrollEvent {
                                    axis: None, delta_x: delta.x, delta_y: delta.y,
                                    x: plot_local_x(&layout, point.x), y: point.y, modifiers: Modifiers::default(),
                                }), &layout);
                            });
                            *revision.write() += 1;
                        }
                    },
                    dangerous_inner_html: "{svg}"
                }
                div {
                    class: "resize-handle",
                    onmousedown: move |event: MouseEvent| {
                        event.stop_propagation();
                        resizing_sidebar.set(true);
                        last_resize_x.set(event.data().client_coordinates().x);
                    }
                }
                div { class: "sidebar", style: "width: {sidebar_width}px; min-width: 40px;" }
            }
        }
    }
}

const STYLE: &str = r#"
* { box-sizing: border-box; }
html, body, #main, #root { width: 100%; height: 100%; margin: 0; overflow: hidden; }
body { background: #0b1220; color: #e5edf8; font-family: Inter, ui-sans-serif, system-ui, sans-serif; }
.window { width: 100vw; height: 100vh; display: flex; flex-direction: column; background: #0b1220; }
.toolbar { height: 46px; min-height: 46px; display: flex; align-items: center; gap: 10px; padding: 0 12px; background: #111b2b; border-bottom: 1px solid #26364d; }
.brand { font-size: 14px; font-weight: 750; letter-spacing: .08em; }
.separator { height: 22px; width: 1px; background: #334155; margin: 0 2px; }
label { color: #94a3b8; font-size: 11px; }
select { min-width: 90px; padding: 5px 8px; border: 1px solid #334155; border-radius: 4px; background: #172438; color: #e5edf8; font: inherit; font-size: 12px; }
.toolbar-spacer { flex: 1; }
.status { color: #94a3b8; font-size: 11px; white-space: nowrap; }
.content { min-height: 0; flex: 1; display: flex; overflow: hidden; }
.chart { flex: 1; min-width: 120px; min-height: 0; overflow: hidden; background: #0c1422; user-select: none; }
.chart svg { display: block; width: 100%; height: 100%; }
.resize-handle { width: 7px; flex: 0 0 7px; cursor: ew-resize; background: #26364d; }
.resize-handle:hover { background: #52647d; }
.sidebar { flex: 0 0 auto; background: #111b2b; border-left: 1px solid #26364d; }
"#;

fn main() {
    dioxus::launch(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_escapes_market_status_text() {
        let mut state = ChartState::new();
        state.status = "<feed & connection>".to_owned();
        let svg = render_svg(&mut state, WIDTH, HEIGHT);
        assert!(svg.contains("&lt;feed &amp; connection&gt;"));
    }

    #[test]
    fn empty_market_placeholder_tracks_the_current_viewport_center() {
        let mut state = ChartState::new();
        let svg = render_svg(&mut state, 800.0, 600.0);
        assert!(svg.contains(r#"x="400" y="300""#));
    }

    #[test]
    fn plot_hit_testing_excludes_axis_gutters() {
        let layout = ChartLayout::compute(WIDTH, HEIGHT);
        assert!(inside_plot(
            &layout,
            layout.plot.left + 1.0,
            layout.plot.top + 1.0
        ));
        assert!(!inside_plot(
            &layout,
            layout.plot.right + 1.0,
            layout.plot.top + 1.0
        ));
        assert!(!inside_plot(
            &layout,
            layout.plot.left + 1.0,
            layout.plot.bottom + 1.0
        ));
        assert!(!inside_plot(
            &layout,
            layout.plot.left - 1.0,
            layout.plot.top + 1.0
        ));
    }
}

#[cfg(test)]
mod scene_tests {
    use super::*;

    #[test]
    fn populated_market_history_produces_candlestick_and_volume_svg() {
        let mut state = ChartState::new();
        state.history_loaded = true;
        state.candles = (0..24)
            .map(|index| {
                let open = 100.0 + f64::from(index) * 0.25;
                MarketCandle {
                    open_time_ms: i64::from(index) * 60_000,
                    close_time_ms: (i64::from(index) + 1) * 60_000 - 1,
                    open,
                    high: open + 1.5,
                    low: open - 0.75,
                    close: open + 0.5,
                    volume: 10.0 + f64::from(index),
                }
            })
            .collect();

        let svg = render_svg(&mut state, WIDTH, HEIGHT);
        assert!(svg.contains("<svg"));
        assert!(svg.contains("<rect"));
        assert!(svg.contains("<line"));
    }
}
