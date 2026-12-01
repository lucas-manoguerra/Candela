use candela_chart::histogram::{HistogramPoint, HistogramSeries};
use candela_chart::layout::ChartLayout;
use candela_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use candela_chart::time_point::TimePoint;
use candela_chart::{ChartModel, ChartScene, ChartSceneConfig};

fn main() {
    let candle_id = SeriesId::new(1);
    let volume_id = SeriesId::new(2);
    let first_time = TimePoint::new(0, 60_000, 60_000).expect("valid time point");
    let second_time = TimePoint::new(60_000, 120_000, 60_000).expect("valid time point");

    let mut candles = CandlestickSeries::new(candle_id);
    candles
        .replace_all([
            CandlestickPoint::new(first_time, 100.0, 105.0, 99.0, 103.0)
                .expect("valid first candle"),
            CandlestickPoint::new(second_time, 103.0, 108.0, 102.0, 106.0)
                .expect("valid second candle"),
        ])
        .expect("unique candle timestamps");

    let mut volumes = HistogramSeries::new(volume_id);
    volumes
        .replace_all([
            HistogramPoint::new(first_time, 500.0).expect("valid first volume"),
            HistogramPoint::new(second_time, 700.0).expect("valid second volume"),
        ])
        .expect("unique volume timestamps");

    let mut model = ChartModel::new();
    model.add_series(candles).expect("unique candle series id");
    model
        .add_histogram_series(volumes)
        .expect("unique volume series id");
    assert!(model.horizontal_viewport_mut().fit_content(2, 800.0));
    assert!(model.vertical_viewport_mut().update_auto_range(99.0, 108.0));

    let scene = ChartScene::from_model(
        &model,
        candle_id,
        volume_id,
        ChartSceneConfig {
            screen_width: 800.0,
            screen_height: 600.0,
            ..ChartSceneConfig::default()
        },
    )
    .expect("series ids and kinds match");

    let layout = ChartLayout::compute(800.0, 600.0);
    assert!(layout.is_valid());
    let series = scene.build_series_layer(&layout);
    let overlays = scene.build_overlay_layer(&layout);
    assert_eq!(series.candles.len(), 2);
    assert_eq!(series.volume_bars.len(), 2);
    assert!(!overlays.surfaces.is_empty());
}
