use crate::histogram::{HistogramPoint, HistogramSeries};
use crate::price_scale::{PriceScale, PriceScaleId};
use crate::price_scale_collection::{PriceScaleCollection, PriceScaleCollectionError};
use crate::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use crate::series_collection::{ChartSeries, SeriesCollection, SeriesCollectionError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartModelError {
    UnknownSeriesId(SeriesId),
    Series(SeriesCollectionError),
    PriceScale(PriceScaleCollectionError),
}

impl From<SeriesCollectionError> for ChartModelError {
    fn from(error: SeriesCollectionError) -> Self {
        Self::Series(error)
    }
}

impl From<PriceScaleCollectionError> for ChartModelError {
    fn from(error: PriceScaleCollectionError) -> Self {
        Self::PriceScale(error)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChartModel {
    series: SeriesCollection,
    price_scales: PriceScaleCollection,
}

impl ChartModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_series(&mut self, series: CandlestickSeries) -> Result<(), ChartModelError> {
        self.series.add_series(series)?;
        Ok(())
    }

    pub fn add_histogram_series(&mut self, series: HistogramSeries) -> Result<(), ChartModelError> {
        self.series.add_histogram_series(series)?;
        Ok(())
    }

    pub fn add_chart_series(&mut self, series: ChartSeries) -> Result<(), ChartModelError> {
        self.series.add_chart_series(series)?;
        Ok(())
    }

    pub fn replace_paired_points<C, H>(
        &mut self,
        candlestick_id: SeriesId,
        candlestick_points: C,
        histogram_id: SeriesId,
        histogram_points: H,
    ) -> Result<(), ChartModelError>
    where
        C: IntoIterator<Item = CandlestickPoint>,
        H: IntoIterator<Item = HistogramPoint>,
    {
        self.series.replace_paired_points(
            candlestick_id,
            candlestick_points,
            histogram_id,
            histogram_points,
        )?;
        Ok(())
    }

    pub fn upsert_paired_points(
        &mut self,
        candlestick_id: SeriesId,
        candlestick_point: CandlestickPoint,
        histogram_id: SeriesId,
        histogram_point: HistogramPoint,
    ) -> Result<(), ChartModelError> {
        self.series.upsert_paired_points(
            candlestick_id,
            candlestick_point,
            histogram_id,
            histogram_point,
        )?;
        Ok(())
    }

    pub fn update_last_paired_points(
        &mut self,
        candlestick_id: SeriesId,
        candlestick_point: CandlestickPoint,
        histogram_id: SeriesId,
        histogram_point: HistogramPoint,
    ) -> Result<(), ChartModelError> {
        self.series.update_last_paired_points(
            candlestick_id,
            candlestick_point,
            histogram_id,
            histogram_point,
        )?;
        Ok(())
    }

    pub fn remove_series(&mut self, id: SeriesId) -> Option<ChartSeries> {
        let removed = self.series.remove_series(id)?;
        self.price_scales.unassign_series(id);
        Some(removed)
    }

    pub fn add_price_scale(&mut self, scale: PriceScale) -> Result<(), ChartModelError> {
        self.price_scales.add_scale(scale)?;
        Ok(())
    }

    pub fn remove_price_scale(
        &mut self,
        id: PriceScaleId,
    ) -> Result<Option<PriceScale>, ChartModelError> {
        Ok(self.price_scales.remove_scale(id)?)
    }

    pub fn assign_series_to_scale(
        &mut self,
        series_id: SeriesId,
        scale_id: PriceScaleId,
    ) -> Result<Option<PriceScaleId>, ChartModelError> {
        if self.series.series(series_id).is_none() {
            return Err(ChartModelError::UnknownSeriesId(series_id));
        }
        Ok(self.price_scales.assign_series(series_id, scale_id)?)
    }

    pub fn unassign_series_from_scale(&mut self, series_id: SeriesId) -> Option<PriceScaleId> {
        self.price_scales.unassign_series(series_id)
    }

    pub fn series(&self) -> &SeriesCollection {
        &self.series
    }

    pub fn price_scales(&self) -> &PriceScaleCollection {
        &self.price_scales
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::price_scale::PriceScale;
    use crate::series::CandlestickSeries;

    #[test]
    fn removing_a_series_also_removes_its_scale_assignment() {
        let mut model = ChartModel::new();
        let series_id = SeriesId::new(1);
        let scale_id = PriceScaleId::new(10);
        model.add_series(CandlestickSeries::new(series_id)).unwrap();
        model.add_price_scale(PriceScale::new(scale_id)).unwrap();
        model.assign_series_to_scale(series_id, scale_id).unwrap();

        assert!(model.remove_series(series_id).is_some());
        assert_eq!(model.price_scales().scale_for_series(series_id), None);
        assert!(
            model
                .price_scales()
                .series_for_scale(scale_id)
                .next()
                .is_none()
        );
        assert!(model.series().is_empty());
    }

    #[test]
    fn unknown_series_cannot_be_assigned_to_a_scale() {
        let mut model = ChartModel::new();
        let scale_id = PriceScaleId::new(10);
        model.add_price_scale(PriceScale::new(scale_id)).unwrap();

        assert_eq!(
            model.assign_series_to_scale(SeriesId::new(99), scale_id),
            Err(ChartModelError::UnknownSeriesId(SeriesId::new(99)))
        );
        assert_eq!(
            model.price_scales().scale_for_series(SeriesId::new(99)),
            None
        );
    }

    #[test]
    fn unknown_scale_does_not_change_series_assignments() {
        let mut model = ChartModel::new();
        let series_id = SeriesId::new(1);
        model.add_series(CandlestickSeries::new(series_id)).unwrap();

        assert_eq!(
            model.assign_series_to_scale(series_id, PriceScaleId::new(99)),
            Err(ChartModelError::PriceScale(
                PriceScaleCollectionError::UnknownPriceScaleId(PriceScaleId::new(99))
            ))
        );
        assert_eq!(model.price_scales().scale_for_series(series_id), None);
    }

    #[test]
    fn assigned_scales_cannot_be_removed() {
        let mut model = ChartModel::new();
        let series_id = SeriesId::new(1);
        let scale_id = PriceScaleId::new(10);
        model.add_series(CandlestickSeries::new(series_id)).unwrap();
        model.add_price_scale(PriceScale::new(scale_id)).unwrap();
        model.assign_series_to_scale(series_id, scale_id).unwrap();

        assert_eq!(
            model.remove_price_scale(scale_id),
            Err(ChartModelError::PriceScale(
                PriceScaleCollectionError::PriceScaleInUse(scale_id)
            ))
        );
    }

    #[test]
    fn removing_an_unknown_series_does_not_change_assignments() {
        let mut model = ChartModel::new();
        let series_id = SeriesId::new(1);
        let scale_id = PriceScaleId::new(10);
        model.add_series(CandlestickSeries::new(series_id)).unwrap();
        model.add_price_scale(PriceScale::new(scale_id)).unwrap();
        model.assign_series_to_scale(series_id, scale_id).unwrap();

        assert_eq!(model.remove_series(SeriesId::new(99)), None);
        assert_eq!(
            model.price_scales().scale_for_series(series_id),
            Some(scale_id)
        );
    }
}
