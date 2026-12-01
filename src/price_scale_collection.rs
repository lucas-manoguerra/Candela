//! Registry and series assignment management for independent price scales.

use crate::price_scale::{PriceScale, PriceScaleId};
use crate::series::SeriesId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Errors returned when registering, assigning, or removing explicit price scales.
#[allow(missing_docs)]
pub enum PriceScaleCollectionError {
    DuplicatePriceScaleId(PriceScaleId),
    UnknownPriceScaleId(PriceScaleId),
    PriceScaleInUse(PriceScaleId),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PriceScaleCollection {
    scales: Vec<PriceScale>,
    assignments: Vec<(SeriesId, PriceScaleId)>,
}

impl PriceScaleCollection {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_scale(&mut self, scale: PriceScale) -> Result<(), PriceScaleCollectionError> {
        let id = scale.id();
        if self.scales.iter().any(|existing| existing.id() == id) {
            return Err(PriceScaleCollectionError::DuplicatePriceScaleId(id));
        }
        self.scales.push(scale);
        Ok(())
    }

    pub fn remove_scale(
        &mut self,
        id: PriceScaleId,
    ) -> Result<Option<PriceScale>, PriceScaleCollectionError> {
        if self.assignments.iter().any(|(_, scale_id)| *scale_id == id) {
            return Err(PriceScaleCollectionError::PriceScaleInUse(id));
        }
        let Some(index) = self.scales.iter().position(|scale| scale.id() == id) else {
            return Ok(None);
        };
        Ok(Some(self.scales.remove(index)))
    }

    pub fn scale(&self, id: PriceScaleId) -> Option<&PriceScale> {
        self.scales.iter().find(|scale| scale.id() == id)
    }

    #[cfg(test)]
    pub fn scale_mut(&mut self, id: PriceScaleId) -> Option<&mut PriceScale> {
        self.scales.iter_mut().find(|scale| scale.id() == id)
    }

    pub fn assign_series(
        &mut self,
        series_id: SeriesId,
        scale_id: PriceScaleId,
    ) -> Result<Option<PriceScaleId>, PriceScaleCollectionError> {
        if self.scale(scale_id).is_none() {
            return Err(PriceScaleCollectionError::UnknownPriceScaleId(scale_id));
        }

        if let Some((_, current_scale_id)) = self
            .assignments
            .iter_mut()
            .find(|(assigned_series_id, _)| *assigned_series_id == series_id)
        {
            let previous = *current_scale_id;
            *current_scale_id = scale_id;
            return Ok(Some(previous));
        }

        self.assignments.push((series_id, scale_id));
        Ok(None)
    }

    pub fn unassign_series(&mut self, series_id: SeriesId) -> Option<PriceScaleId> {
        let index = self
            .assignments
            .iter()
            .position(|(assigned_series_id, _)| *assigned_series_id == series_id)?;
        Some(self.assignments.remove(index).1)
    }

    pub fn scale_for_series(&self, series_id: SeriesId) -> Option<PriceScaleId> {
        self.assignments
            .iter()
            .find_map(|(assigned_series_id, scale_id)| {
                (*assigned_series_id == series_id).then_some(*scale_id)
            })
    }

    pub fn series_for_scale(&self, scale_id: PriceScaleId) -> impl Iterator<Item = SeriesId> + '_ {
        self.assignments
            .iter()
            .filter_map(move |(series_id, assigned_scale_id)| {
                (*assigned_scale_id == scale_id).then_some(*series_id)
            })
    }

    pub fn scales(&self) -> impl Iterator<Item = &PriceScale> {
        self.scales.iter()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.scales.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.scales.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::price_scale::PriceScaleSide;

    fn scale(id: u64) -> PriceScale {
        PriceScale::new(PriceScaleId::new(id))
    }

    #[test]
    fn scale_ids_are_unique() {
        let mut collection = PriceScaleCollection::new();
        collection.add_scale(scale(1)).unwrap();

        assert_eq!(
            collection.add_scale(scale(1)),
            Err(PriceScaleCollectionError::DuplicatePriceScaleId(
                PriceScaleId::new(1)
            ))
        );
        assert_eq!(collection.len(), 1);
    }

    #[test]
    fn series_can_share_a_scale_and_be_reassigned() {
        let mut collection = PriceScaleCollection::new();
        collection.add_scale(scale(1)).unwrap();
        collection.add_scale(scale(2)).unwrap();

        assert_eq!(
            collection.assign_series(SeriesId::new(10), PriceScaleId::new(1)),
            Ok(None)
        );
        assert_eq!(
            collection.assign_series(SeriesId::new(11), PriceScaleId::new(1)),
            Ok(None)
        );
        assert_eq!(
            collection.assign_series(SeriesId::new(10), PriceScaleId::new(2)),
            Ok(Some(PriceScaleId::new(1)))
        );

        assert_eq!(
            collection.scale_for_series(SeriesId::new(10)),
            Some(PriceScaleId::new(2))
        );
        assert_eq!(
            collection
                .series_for_scale(PriceScaleId::new(1))
                .collect::<Vec<_>>(),
            vec![SeriesId::new(11)]
        );
        assert_eq!(
            collection
                .series_for_scale(PriceScaleId::new(2))
                .collect::<Vec<_>>(),
            vec![SeriesId::new(10)]
        );
    }

    #[test]
    fn assignment_rejects_unknown_scales_without_mutating_state() {
        let mut collection = PriceScaleCollection::new();

        assert_eq!(
            collection.assign_series(SeriesId::new(10), PriceScaleId::new(9)),
            Err(PriceScaleCollectionError::UnknownPriceScaleId(
                PriceScaleId::new(9)
            ))
        );
        assert_eq!(collection.scale_for_series(SeriesId::new(10)), None);
    }

    #[test]
    fn assigned_scale_cannot_be_removed_until_series_are_unassigned() {
        let mut collection = PriceScaleCollection::new();
        collection.add_scale(scale(1)).unwrap();
        collection
            .assign_series(SeriesId::new(10), PriceScaleId::new(1))
            .unwrap();

        assert_eq!(
            collection.remove_scale(PriceScaleId::new(1)),
            Err(PriceScaleCollectionError::PriceScaleInUse(
                PriceScaleId::new(1)
            ))
        );
        assert_eq!(
            collection.unassign_series(SeriesId::new(10)),
            Some(PriceScaleId::new(1))
        );
        assert!(
            collection
                .remove_scale(PriceScaleId::new(1))
                .unwrap()
                .is_some()
        );
        assert!(collection.is_empty());
    }

    #[test]
    fn scale_mutation_does_not_affect_other_scales() {
        let mut collection = PriceScaleCollection::new();
        collection.add_scale(scale(1)).unwrap();
        collection.add_scale(scale(2)).unwrap();

        collection
            .scale_mut(PriceScaleId::new(1))
            .unwrap()
            .set_side(PriceScaleSide::Left);

        assert_eq!(
            collection.scale(PriceScaleId::new(1)).unwrap().side(),
            PriceScaleSide::Left
        );
        assert_eq!(
            collection.scale(PriceScaleId::new(2)).unwrap().side(),
            PriceScaleSide::Right
        );
    }

    #[test]
    fn unassigning_unknown_series_is_a_noop() {
        let mut collection = PriceScaleCollection::new();

        assert_eq!(collection.unassign_series(SeriesId::new(99)), None);
    }
}
