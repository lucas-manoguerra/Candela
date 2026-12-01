use candela_chart::RenderColor;
use candela_chart::chart_model::ChartModelError;
use candela_chart::histogram::{HistogramPoint, HistogramSeries};
use candela_chart::hit_testing::{
    HitKind, HitTestContext, SceneHitTestCandidates, SceneSeriesMarkerHitTestCandidates,
};
use candela_chart::horizontal_viewport::HorizontalViewport;
use candela_chart::layout::ChartLayout;
use candela_chart::scene::{
    ChartScene, ChartSceneConfig, ChartViewportSnapshot, SeriesMarkerRender,
};
use candela_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use candela_chart::time_point::TimePoint;
use candela_chart::vertical_viewport::VerticalViewport;
use candela_chart::{
    ChartModel, SeriesMarker, SeriesMarkerPosition, SeriesMarkerShape, SeriesMarkerTextMetrics,
    SeriesMarkerZOrder, SeriesMarkersOptions,
};
#[test]
fn public_series_marker_api_supports_per_series_replace_options_and_detach() {
    let first = SeriesId::new(700);
    let second = SeriesId::new(701);
    let mut model = ChartModel::new();
    model.add_series(CandlestickSeries::new(first)).unwrap();
    model.add_series(CandlestickSeries::new(second)).unwrap();

    let marker = SeriesMarker::new(
        1_700_000_000_000,
        SeriesMarkerPosition::AboveBar,
        SeriesMarkerShape::ArrowUp,
        RenderColor::GREEN,
        None,
    )
    .unwrap()
    .with_id("entry")
    .with_text("Buy")
    .with_size(1.25)
    .unwrap();

    model.set_series_markers(first, [marker]).unwrap();
    model
        .set_series_markers_options(
            first,
            SeriesMarkersOptions::new()
                .with_auto_scale(false)
                .with_z_order(SeriesMarkerZOrder::Top),
        )
        .unwrap();

    let markers = model.series_markers(first).unwrap();
    assert_eq!(markers.markers().len(), 1);
    assert_eq!(markers.markers()[0].id(), Some("entry"));
    assert_eq!(markers.markers()[0].text(), Some("Buy"));
    assert!(!markers.options().auto_scale());
    assert_eq!(markers.options().z_order(), SeriesMarkerZOrder::Top);
    assert!(model.series_markers(second).is_none());

    let detached = model.clear_series_markers(first).unwrap().unwrap();
    assert_eq!(detached.markers().len(), 1);
    assert!(model.series_markers(first).is_none());
}

#[test]
fn public_series_marker_api_rejects_unknown_series_and_cleans_removed_series() {
    let id = SeriesId::new(702);
    let mut model = ChartModel::new();
    let marker = SeriesMarker::new(
        1,
        SeriesMarkerPosition::AtPriceMiddle,
        SeriesMarkerShape::Circle,
        RenderColor::RED,
        Some(10.0),
    )
    .unwrap();

    assert!(matches!(
        model.set_series_markers(id, [marker.clone()]),
        Err(ChartModelError::UnknownSeriesId(unknown)) if unknown == id
    ));

    model.add_series(CandlestickSeries::new(id)).unwrap();
    model.set_series_markers(id, [marker]).unwrap();
    assert!(model.series_markers(id).is_some());
    model.remove_series(id).unwrap();
    assert!(model.series_markers(id).is_none());
}

#[test]
fn public_scene_api_exposes_renderer_neutral_series_marker_anchors() {
    let candle_id = SeriesId::new(703);
    let volume_id = SeriesId::new(704);
    let time = TimePoint::new(0, 60_000, 60_000).unwrap();

    let mut candles = CandlestickSeries::new(candle_id);
    candles
        .replace_all([CandlestickPoint::new(time, 10.0, 14.0, 8.0, 12.0).unwrap()])
        .unwrap();
    let mut volume = HistogramSeries::new(volume_id);
    volume
        .replace_all([HistogramPoint::new(time, 500.0).unwrap()])
        .unwrap();

    let mut model = ChartModel::new();
    model.add_series(candles).unwrap();
    model.add_histogram_series(volume).unwrap();
    model
        .set_series_markers(
            candle_id,
            [SeriesMarker::new(
                time.open_time_ms(),
                SeriesMarkerPosition::InBar,
                SeriesMarkerShape::ArrowUp,
                RenderColor::GREEN,
                None,
            )
            .unwrap()
            .with_id("public-anchor")
            .with_text("Entry")],
        )
        .unwrap();

    let scene =
        ChartScene::from_model(&model, candle_id, volume_id, ChartSceneConfig::default()).unwrap();
    let layer = scene.build_series_layer(&ChartLayout::compute(640.0, 480.0));
    let marker: &SeriesMarkerRender = layer.series_markers.first().unwrap();

    assert_eq!(marker.series_id, candle_id);
    assert_eq!(marker.marker_id.as_deref(), Some("public-anchor"));
    assert_eq!(marker.position, SeriesMarkerPosition::InBar);
    assert_eq!(marker.price, 12.0);
    assert_eq!(marker.glyph_size, 18.0);
    assert_eq!(marker.shape_size, 17.0);
    assert_eq!(marker.arrow_base_width, Some(9.0));
    assert_eq!(marker.shape_margin, 3.0);
    assert_eq!(marker.glyph_y, marker.y);
    assert!(marker.x.is_finite() && marker.y.is_finite());

    let measured = scene.build_series_marker_layer_with_text_metrics(
        &ChartLayout::compute(640.0, 480.0),
        |_| SeriesMarkerTextMetrics {
            width: 32.0,
            height: 12.0,
        },
    );
    let measured_marker = measured.first().unwrap();
    let label = measured_marker.text_layout.as_ref().unwrap();
    assert_eq!(label.content, "Entry");
    assert_eq!(label.width, 32.0);
    assert_eq!(label.height, 12.0);
    assert_eq!(label.x, measured_marker.x - 16.0);
}

#[test]
fn public_scene_marker_hit_testing_returns_marker_identity_and_market_coordinates() {
    let candle_id = SeriesId::new(705);
    let volume_id = SeriesId::new(706);
    let time = TimePoint::new(0, 60_000, 60_000).unwrap();
    let mut candles = CandlestickSeries::new(candle_id);
    candles
        .replace_all([CandlestickPoint::new(time, 10.0, 14.0, 8.0, 12.0).unwrap()])
        .unwrap();
    let mut volume = HistogramSeries::new(volume_id);
    volume
        .replace_all([HistogramPoint::new(time, 500.0).unwrap()])
        .unwrap();
    let mut model = ChartModel::new();
    model.add_series(candles).unwrap();
    model.add_histogram_series(volume).unwrap();
    assert!(
        model
            .vertical_viewport_for_series_mut(candle_id)
            .update_auto_range(0.0, 20.0)
    );
    model
        .set_series_markers(
            candle_id,
            [SeriesMarker::new(
                time.open_time_ms(),
                SeriesMarkerPosition::InBar,
                SeriesMarkerShape::Square,
                RenderColor::GREEN,
                None,
            )
            .unwrap()
            .with_id("public-hit")
            .with_text("Entry")],
        )
        .unwrap();

    let scene =
        ChartScene::from_model(&model, candle_id, volume_id, ChartSceneConfig::default()).unwrap();
    let layout = ChartLayout::compute(640.0, 480.0);
    let layer = scene.build_series_layer(&layout);
    let marker = layer.series_markers.first().unwrap();
    let candidates = SceneSeriesMarkerHitTestCandidates::new(&layer, 0.0).unwrap();
    let selection = SceneHitTestCandidates::new(&layer, 0.0).unwrap();
    let viewport = ChartViewportSnapshot::new(HorizontalViewport::new(), VerticalViewport::new());
    let context = HitTestContext::new_for_pane(
        &viewport,
        &layout,
        marker.pane_id,
        f64::from(marker.x),
        f64::from(marker.glyph_y),
        1,
    )
    .unwrap();
    let hit = candidates.hit_test(&context).unwrap().hit;
    let selected = selection.hit_test(&context).unwrap();
    assert_eq!(selected.kind, hit.kind);
    assert_eq!(
        hit.kind,
        HitKind::SeriesMarker {
            series_id: candle_id,
            marker_id: Some("public-hit".to_owned()),
            collection_index: 0,
            timestamp_ms: time.open_time_ms(),
            logical_index: 0,
        }
    );
    assert_eq!(hit.data_point.index, 0.0);
    assert_eq!(hit.data_point.price, 12.0);
    assert_eq!(hit.distance, 0.0);
}
