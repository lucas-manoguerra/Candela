use candela_chart::RenderColor;
use candela_chart::chart_model::ChartModelError;
use candela_chart::series::{CandlestickSeries, SeriesId};
use candela_chart::{
    ChartModel, SeriesMarker, SeriesMarkerPosition, SeriesMarkerShape, SeriesMarkerZOrder,
    SeriesMarkersOptions,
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
