//! Stable pane identities and series-to-pane assignment.

use crate::series::SeriesId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
/// Stable caller-defined identity for a chart pane.
pub struct PaneId(u64);

impl PaneId {
    /// Identity of the primary pane retained by every chart model.
    pub const PRIMARY: Self = Self(0);

    /// Creates a pane identifier from a caller-provided integer.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the integer value used to identify this pane.
    pub const fn value(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Layout metadata for one pane.
pub struct Pane {
    id: PaneId,
    height_weight: f64,
}

impl Pane {
    /// Returns the stable identity of this pane.
    pub const fn id(self) -> PaneId {
        self.id
    }

    /// Returns the relative height weight used by multi-pane layout.
    pub const fn height_weight(self) -> f64 {
        self.height_weight
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Errors returned by pane registration and series assignment.
pub enum PaneCollectionError {
    /// A pane identifier is already registered.
    DuplicatePaneId(PaneId),
    /// The requested pane does not exist.
    UnknownPaneId(PaneId),
    /// The primary pane cannot be removed.
    PrimaryPaneCannotBeRemoved,
    /// A pane with assigned series cannot be removed.
    PaneHasAssignedSeries(PaneId),
    /// Pane height weight must be finite and greater than zero.
    InvalidHeightWeight,
}

#[derive(Debug, Clone, PartialEq)]
/// Ordered pane registry and explicit series-to-pane assignments.
pub struct PaneCollection {
    panes: Vec<Pane>,
    assignments: Vec<(SeriesId, PaneId)>,
}

impl Default for PaneCollection {
    fn default() -> Self {
        Self {
            panes: vec![Pane {
                id: PaneId::PRIMARY,
                height_weight: 1.0,
            }],
            assignments: Vec::new(),
        }
    }
}

impl PaneCollection {
    /// Creates a registry containing only the primary pane.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns panes in stable layout order.
    pub fn panes(&self) -> &[Pane] {
        &self.panes
    }

    /// Returns the number of registered panes.
    pub fn len(&self) -> usize {
        self.panes.len()
    }

    /// Returns whether the registry contains no panes.
    ///
    /// A pane collection always retains its primary pane, so this method always returns `false`.
    pub const fn is_empty(&self) -> bool {
        false
    }

    /// Returns whether the pane identity is registered.
    pub fn contains(&self, id: PaneId) -> bool {
        self.panes.iter().any(|pane| pane.id == id)
    }

    /// Returns the pane assigned to a series, defaulting to the primary pane.
    pub fn pane_for_series(&self, series_id: SeriesId) -> PaneId {
        self.assignments
            .iter()
            .find_map(|(id, pane)| (*id == series_id).then_some(*pane))
            .unwrap_or(PaneId::PRIMARY)
    }

    /// Returns the series explicitly assigned to a pane in assignment order.
    pub fn series_for_pane(&self, pane_id: PaneId) -> impl Iterator<Item = SeriesId> + '_ {
        self.assignments
            .iter()
            .filter_map(move |(series_id, assigned_pane)| {
                (*assigned_pane == pane_id).then_some(*series_id)
            })
    }

    /// Registers a new pane at the end of layout order.
    pub fn add_pane(&mut self, id: PaneId, height_weight: f64) -> Result<(), PaneCollectionError> {
        if !height_weight.is_finite() || height_weight <= 0.0 {
            return Err(PaneCollectionError::InvalidHeightWeight);
        }
        if self.contains(id) {
            return Err(PaneCollectionError::DuplicatePaneId(id));
        }
        self.panes.push(Pane { id, height_weight });
        Ok(())
    }

    /// Updates a pane's relative height weight.
    pub fn set_height_weight(
        &mut self,
        id: PaneId,
        height_weight: f64,
    ) -> Result<(), PaneCollectionError> {
        if !height_weight.is_finite() || height_weight <= 0.0 {
            return Err(PaneCollectionError::InvalidHeightWeight);
        }
        let pane = self
            .panes
            .iter_mut()
            .find(|pane| pane.id == id)
            .ok_or(PaneCollectionError::UnknownPaneId(id))?;
        pane.height_weight = height_weight;
        Ok(())
    }

    /// Removes an empty non-primary pane.
    pub fn remove_pane(&mut self, id: PaneId) -> Result<Option<Pane>, PaneCollectionError> {
        if id == PaneId::PRIMARY {
            return Err(PaneCollectionError::PrimaryPaneCannotBeRemoved);
        }
        if self.assignments.iter().any(|(_, pane)| *pane == id) {
            return Err(PaneCollectionError::PaneHasAssignedSeries(id));
        }
        let Some(index) = self.panes.iter().position(|pane| pane.id == id) else {
            return Ok(None);
        };
        Ok(Some(self.panes.remove(index)))
    }

    /// Assigns a series to a registered pane and returns its previous pane.
    pub fn assign_series(
        &mut self,
        series_id: SeriesId,
        pane_id: PaneId,
    ) -> Result<PaneId, PaneCollectionError> {
        if !self.contains(pane_id) {
            return Err(PaneCollectionError::UnknownPaneId(pane_id));
        }
        if let Some((_, current)) = self.assignments.iter_mut().find(|(id, _)| *id == series_id) {
            let previous = *current;
            *current = pane_id;
            return Ok(previous);
        }
        self.assignments.push((series_id, pane_id));
        Ok(PaneId::PRIMARY)
    }

    /// Removes a series assignment and returns its previous pane.
    pub fn unassign_series(&mut self, series_id: SeriesId) -> Option<PaneId> {
        let index = self
            .assignments
            .iter()
            .position(|(id, _)| *id == series_id)?;
        Some(self.assignments.remove(index).1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_pane_is_stable_and_cannot_be_removed() {
        let mut panes = PaneCollection::new();
        assert_eq!(panes.pane_for_series(SeriesId::new(1)), PaneId::PRIMARY);
        assert_eq!(
            panes.remove_pane(PaneId::PRIMARY),
            Err(PaneCollectionError::PrimaryPaneCannotBeRemoved)
        );
        assert_eq!(panes.panes()[0].height_weight(), 1.0);
    }

    #[test]
    fn pane_assignments_are_stable_and_removal_requires_empty_pane() {
        let mut panes = PaneCollection::new();
        let pane_id = PaneId::new(2);
        let series_id = SeriesId::new(7);
        panes.add_pane(pane_id, 2.0).unwrap();
        assert_eq!(panes.assign_series(series_id, pane_id), Ok(PaneId::PRIMARY));
        assert_eq!(panes.pane_for_series(series_id), pane_id);
        assert_eq!(
            panes.remove_pane(pane_id),
            Err(PaneCollectionError::PaneHasAssignedSeries(pane_id))
        );
        assert_eq!(panes.assign_series(series_id, PaneId::PRIMARY), Ok(pane_id));
        assert_eq!(panes.pane_for_series(series_id), PaneId::PRIMARY);
        assert_eq!(panes.remove_pane(pane_id).unwrap().unwrap().id(), pane_id);
    }

    #[test]
    fn invalid_weights_and_unknown_panes_do_not_mutate_registry() {
        let mut panes = PaneCollection::new();
        let pane_id = PaneId::new(3);
        assert_eq!(
            panes.add_pane(pane_id, f64::NAN),
            Err(PaneCollectionError::InvalidHeightWeight)
        );
        assert_eq!(
            panes.assign_series(SeriesId::new(1), pane_id),
            Err(PaneCollectionError::UnknownPaneId(pane_id))
        );
        assert_eq!(panes.len(), 1);
        panes.add_pane(pane_id, 1.5).unwrap();
        assert_eq!(
            panes.set_height_weight(pane_id, 0.0),
            Err(PaneCollectionError::InvalidHeightWeight)
        );
        panes.set_height_weight(pane_id, 3.0).unwrap();
        assert_eq!(panes.panes()[1].height_weight(), 3.0);
    }
}
