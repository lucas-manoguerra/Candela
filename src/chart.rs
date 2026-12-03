//! High-level chart facade and opaque typed series handles.
//!
//! The facade owns chart identity and lifecycle while delegating all chart-domain
//! validation and data mutation to ChartModel.

use crate::chart_model::{ChartModel, ChartModelError};
use crate::histogram::{HistogramPoint, HistogramSeries};
use crate::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use crate::series_collection::ChartSeriesRef;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, Weak};

/// Errors returned by the high-level chart facade and its series handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartError {
    /// The chart owner has been dropped.
    ChartDropped,
    /// The chart has been explicitly removed.
    ChartRemoved,
    /// The series was removed from its chart.
    SeriesRemoved,
    /// The registered series does not match the handle's type.
    WrongSeriesKind,
    /// The chart exhausted its internal series identity space.
    SeriesIdExhausted,
    /// The chart state lock was poisoned by a panic while it was held.
    SynchronizationPoisoned,
    /// The authoritative chart model rejected an operation.
    Model(ChartModelError),
}

impl From<ChartModelError> for ChartError {
    fn from(error: ChartModelError) -> Self {
        Self::Model(error)
    }
}

impl fmt::Display for ChartError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChartDropped => formatter.write_str("the chart owner has been dropped"),
            Self::ChartRemoved => formatter.write_str("the chart has been removed"),
            Self::SeriesRemoved => formatter.write_str("the series has been removed"),
            Self::WrongSeriesKind => {
                formatter.write_str("the series kind does not match this handle")
            }
            Self::SeriesIdExhausted => {
                formatter.write_str("the chart exhausted its series identity space")
            }
            Self::SynchronizationPoisoned => {
                formatter.write_str("the chart state lock is poisoned")
            }
            Self::Model(error) => write!(
                formatter,
                "the chart model rejected the operation: {error:?}"
            ),
        }
    }
}

impl std::error::Error for ChartError {}

#[derive(Debug)]
struct ChartState {
    model: ChartModel,
    next_series_id: u64,
    removed: bool,
}

impl Default for ChartState {
    fn default() -> Self {
        Self {
            model: ChartModel::new(),
            next_series_id: 1,
            removed: false,
        }
    }
}

/// High-level owner of a chart and its registered series.
///
/// Cloning a chart creates another owner of the same state. Series handles are
/// weak references: they do not keep the chart alive and become invalid when
/// the final chart owner is dropped.
#[derive(Clone)]
pub struct Chart {
    state: Arc<Mutex<ChartState>>,
}

impl Default for Chart {
    fn default() -> Self {
        Self::new()
    }
}

impl Chart {
    /// Creates an empty chart with default model state.
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(ChartState::default())),
        }
    }

    fn lock_state(&self) -> Result<MutexGuard<'_, ChartState>, ChartError> {
        let state = self
            .state
            .lock()
            .map_err(|_| ChartError::SynchronizationPoisoned)?;
        if state.removed {
            return Err(ChartError::ChartRemoved);
        }
        Ok(state)
    }

    fn allocate_series_id(state: &mut ChartState) -> Result<SeriesId, ChartError> {
        let next = state.next_series_id;
        state.next_series_id = next.checked_add(1).ok_or(ChartError::SeriesIdExhausted)?;
        Ok(SeriesId::new(next))
    }

    /// Adds an empty candlestick series and returns its typed handle.
    pub fn add_candlestick_series(&self) -> Result<CandlestickSeriesHandle, ChartError> {
        let mut state = self.lock_state()?;
        let id = Self::allocate_series_id(&mut state)?;
        state.model.add_series(CandlestickSeries::new(id))?;
        Ok(CandlestickSeriesHandle {
            inner: SeriesHandleCore {
                state: Arc::downgrade(&self.state),
                id,
            },
        })
    }

    /// Adds an empty histogram series and returns its typed handle.
    pub fn add_histogram_series(&self) -> Result<HistogramSeriesHandle, ChartError> {
        let mut state = self.lock_state()?;
        let id = Self::allocate_series_id(&mut state)?;
        state.model.add_histogram_series(HistogramSeries::new(id))?;
        Ok(HistogramSeriesHandle {
            inner: SeriesHandleCore {
                state: Arc::downgrade(&self.state),
                id,
            },
        })
    }

    /// Returns the number of series currently registered in the chart.
    pub fn series_count(&self) -> Result<usize, ChartError> {
        Ok(self.lock_state()?.model.iter_series().count())
    }

    /// Removes the chart and invalidates every series handle associated with it.
    ///
    /// Removal is idempotent. Cloned Chart values observe the same removed state.
    pub fn remove(&self) -> Result<(), ChartError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| ChartError::SynchronizationPoisoned)?;
        state.model = ChartModel::new();
        state.removed = true;
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct SeriesHandleCore {
    state: Weak<Mutex<ChartState>>,
    id: SeriesId,
}

impl SeriesHandleCore {
    fn with_state<R>(
        &self,
        operation: impl FnOnce(&mut ChartState) -> Result<R, ChartError>,
    ) -> Result<R, ChartError> {
        let state = self.state.upgrade().ok_or(ChartError::ChartDropped)?;
        let mut state = state
            .lock()
            .map_err(|_| ChartError::SynchronizationPoisoned)?;
        if state.removed {
            return Err(ChartError::ChartRemoved);
        }
        operation(&mut state)
    }

    fn remove(&self, expected_kind: SeriesKind) -> Result<(), ChartError> {
        self.with_state(|state| {
            ensure_series_kind(&state.model, self.id, expected_kind)?;
            state
                .model
                .remove_series(self.id)
                .map(|_| ())
                .ok_or(ChartError::SeriesRemoved)
        })
    }
}

#[derive(Debug, Clone, Copy)]
enum SeriesKind {
    Candlestick,
    Histogram,
}

fn ensure_series_kind(
    model: &ChartModel,
    id: SeriesId,
    expected_kind: SeriesKind,
) -> Result<(), ChartError> {
    match (model.series_by_id(id), expected_kind) {
        (Some(ChartSeriesRef::Candlestick(_)), SeriesKind::Candlestick)
        | (Some(ChartSeriesRef::Histogram(_)), SeriesKind::Histogram) => Ok(()),
        (Some(_), _) => Err(ChartError::WrongSeriesKind),
        (None, _) => Err(ChartError::SeriesRemoved),
    }
}

/// Opaque handle for a candlestick series owned by a Chart.
///
/// Clones refer to the same series. Removing the series invalidates all clones.
#[derive(Clone)]
pub struct CandlestickSeriesHandle {
    inner: SeriesHandleCore,
}

impl CandlestickSeriesHandle {
    /// Replaces all observations, preserving the model's timestamp ordering rules.
    pub fn set_data<I>(&self, points: I) -> Result<(), ChartError>
    where
        I: IntoIterator<Item = CandlestickPoint>,
    {
        self.inner.with_state(|state| {
            ensure_series_kind(&state.model, self.inner.id, SeriesKind::Candlestick)?;
            state
                .model
                .replace_candlestick_points(self.inner.id, points)?;
            Ok(())
        })
    }

    /// Replaces the latest observation or appends a newer observation.
    pub fn update(&self, point: CandlestickPoint) -> Result<(), ChartError> {
        self.inner.with_state(|state| {
            ensure_series_kind(&state.model, self.inner.id, SeriesKind::Candlestick)?;
            state
                .model
                .update_last_candlestick_point(self.inner.id, point)?;
            Ok(())
        })
    }

    /// Returns an owned copy of the series observations.
    pub fn data(&self) -> Result<Vec<CandlestickPoint>, ChartError> {
        self.inner
            .with_state(|state| match state.model.series_by_id(self.inner.id) {
                Some(ChartSeriesRef::Candlestick(series)) => Ok(series.points().to_vec()),
                Some(_) => Err(ChartError::WrongSeriesKind),
                None => Err(ChartError::SeriesRemoved),
            })
    }

    /// Returns the number of observations in the series.
    pub fn len(&self) -> Result<usize, ChartError> {
        self.inner
            .with_state(|state| match state.model.series_by_id(self.inner.id) {
                Some(ChartSeriesRef::Candlestick(series)) => Ok(series.len()),
                Some(_) => Err(ChartError::WrongSeriesKind),
                None => Err(ChartError::SeriesRemoved),
            })
    }

    /// Returns whether the series contains no observations.
    pub fn is_empty(&self) -> Result<bool, ChartError> {
        self.len().map(|len| len == 0)
    }

    /// Removes this series and invalidates every clone of this handle.
    pub fn remove(&self) -> Result<(), ChartError> {
        self.inner.remove(SeriesKind::Candlestick)
    }
}

/// Opaque handle for a histogram series owned by a Chart.
///
/// Clones refer to the same series. Removing the series invalidates all clones.
#[derive(Clone)]
pub struct HistogramSeriesHandle {
    inner: SeriesHandleCore,
}

impl HistogramSeriesHandle {
    /// Replaces all observations, preserving the model's timestamp ordering rules.
    pub fn set_data<I>(&self, points: I) -> Result<(), ChartError>
    where
        I: IntoIterator<Item = HistogramPoint>,
    {
        self.inner.with_state(|state| {
            ensure_series_kind(&state.model, self.inner.id, SeriesKind::Histogram)?;
            state
                .model
                .replace_histogram_points(self.inner.id, points)?;
            Ok(())
        })
    }

    /// Replaces the latest observation or appends a newer observation.
    pub fn update(&self, point: HistogramPoint) -> Result<(), ChartError> {
        self.inner.with_state(|state| {
            ensure_series_kind(&state.model, self.inner.id, SeriesKind::Histogram)?;
            state
                .model
                .update_last_histogram_point(self.inner.id, point)?;
            Ok(())
        })
    }

    /// Returns an owned copy of the series observations.
    pub fn data(&self) -> Result<Vec<HistogramPoint>, ChartError> {
        self.inner
            .with_state(|state| match state.model.series_by_id(self.inner.id) {
                Some(ChartSeriesRef::Histogram(series)) => Ok(series.points().to_vec()),
                Some(_) => Err(ChartError::WrongSeriesKind),
                None => Err(ChartError::SeriesRemoved),
            })
    }

    /// Returns the number of observations in the series.
    pub fn len(&self) -> Result<usize, ChartError> {
        self.inner
            .with_state(|state| match state.model.series_by_id(self.inner.id) {
                Some(ChartSeriesRef::Histogram(series)) => Ok(series.len()),
                Some(_) => Err(ChartError::WrongSeriesKind),
                None => Err(ChartError::SeriesRemoved),
            })
    }

    /// Returns whether the series contains no observations.
    pub fn is_empty(&self) -> Result<bool, ChartError> {
        self.len().map(|len| len == 0)
    }

    /// Removes this series and invalidates every clone of this handle.
    pub fn remove(&self) -> Result<(), ChartError> {
        self.inner.remove(SeriesKind::Histogram)
    }
}

impl fmt::Debug for Chart {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Chart").finish_non_exhaustive()
    }
}

impl fmt::Debug for CandlestickSeriesHandle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CandlestickSeriesHandle")
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for HistogramSeriesHandle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HistogramSeriesHandle")
            .finish_non_exhaustive()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[test]
    fn poisoned_state_lock_is_reported_as_a_domain_error() {
        let chart = Chart::new();
        let state = Arc::clone(&chart.state);

        let _ = catch_unwind(AssertUnwindSafe(|| {
            let _guard = state.lock().unwrap();
            panic!("poison chart state lock for test");
        }));

        assert_eq!(
            chart.series_count(),
            Err(ChartError::SynchronizationPoisoned)
        );
    }
}
