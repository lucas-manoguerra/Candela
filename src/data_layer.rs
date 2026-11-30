use crate::series::SeriesId;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesDataKind {
    Line,
    Area,
    Baseline,
    Bar,
    Candlestick,
    Histogram,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SeriesDataValue {
    Single(f64),
    Ohlc {
        open: f64,
        high: f64,
        low: f64,
        close: f64,
    },
}
impl SeriesDataValue {
    fn is_valid(self) -> bool {
        match self {
            Self::Single(v) => v.is_finite(),
            Self::Ohlc {
                open,
                high,
                low,
                close,
            } => {
                open.is_finite()
                    && high.is_finite()
                    && low.is_finite()
                    && close.is_finite()
                    && low <= high
                    && (low..=high).contains(&open)
                    && (low..=high).contains(&close)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeriesDataItem {
    timestamp_ms: i64,
    value: Option<SeriesDataValue>,
}
impl SeriesDataItem {
    pub const fn new(timestamp_ms: i64, value: SeriesDataValue) -> Self {
        Self {
            timestamp_ms,
            value: Some(value),
        }
    }
    pub const fn whitespace(timestamp_ms: i64) -> Self {
        Self {
            timestamp_ms,
            value: None,
        }
    }
    pub const fn timestamp_ms(self) -> i64 {
        self.timestamp_ms
    }
    pub const fn value(self) -> Option<SeriesDataValue> {
        self.value
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IndexedSeriesData {
    pub time_index: usize,
    pub item: SeriesDataItem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataLayerError {
    UnknownSeries(SeriesId),
    DuplicateTime(i64),
    OutOfOrderTime {
        previous_timestamp_ms: i64,
        incoming_timestamp_ms: i64,
    },
    InvalidValue(i64),
    ValueKindMismatch(i64),

    HistoricalTimeNotFound(i64),
    HistoricalUpdateWithConflation,
}
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TimeScaleChanges {
    pub first_changed_index: Option<usize>,
    pub points: Vec<TimeScalePoint>,
    pub base_index: Option<usize>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeScalePoint {
    pub index: usize,
    pub timestamp_ms: i64,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesUpdateKind {
    Replacement,
    Realtime,
    Historical,
    Removal,
    Pop,
    TimeScaleReindex,
}
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesChanges {
    pub series_id: SeriesId,
    pub kind: SeriesUpdateKind,
    pub full_replace: bool,
    pub data: Vec<IndexedSeriesData>,
    pub removed_time_indices: Vec<usize>,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DataUpdateResponse {
    pub series: Vec<SeriesChanges>,
    pub time_scale: TimeScaleChanges,
}

#[derive(Debug, Clone, PartialEq)]
struct SeriesState {
    kind: SeriesDataKind,
    rows: Vec<SeriesDataItem>,
    conflation_enabled: bool,
}
impl SeriesState {
    fn last_time(&self) -> Option<i64> {
        self.rows.last().map(|r| r.timestamp_ms)
    }
}

/// Owns normalized rows and the shared horizontal time index. No renderer or app state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DataLayer {
    series: BTreeMap<SeriesId, SeriesState>,
    time_points: Vec<i64>,
    time_indices: BTreeMap<i64, usize>,
}
impl DataLayer {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn len(&self) -> usize {
        self.series.len()
    }
    pub fn is_empty(&self) -> bool {
        self.series.is_empty()
    }
    pub fn time_points(&self) -> &[i64] {
        &self.time_points
    }
    pub fn time_index(&self, time: i64) -> Option<usize> {
        self.time_indices.get(&time).copied()
    }
    pub fn series_kind(&self, id: SeriesId) -> Option<SeriesDataKind> {
        self.series.get(&id).map(|state| state.kind)
    }
    pub fn series_data(&self, id: SeriesId) -> Option<&[SeriesDataItem]> {
        self.series.get(&id).map(|s| s.rows.as_slice())
    }
    pub fn set_conflation_enabled(
        &mut self,
        id: SeriesId,
        enabled: bool,
    ) -> Result<(), DataLayerError> {
        self.series
            .get_mut(&id)
            .ok_or(DataLayerError::UnknownSeries(id))?
            .conflation_enabled = enabled;
        Ok(())
    }
    /// Replaces data. Input must already be strictly ascending; it is never silently sorted.
    pub fn set_series_data(
        &mut self,
        id: SeriesId,
        kind: SeriesDataKind,
        rows: impl IntoIterator<Item = SeriesDataItem>,
    ) -> Result<DataUpdateResponse, DataLayerError> {
        let rows = Self::validate_rows(kind, rows)?;
        let old = self.series.get(&id).cloned();
        let mut next = self.clone();
        next.series.insert(
            id,
            SeriesState {
                kind,
                rows: rows.clone(),
                conflation_enabled: old.is_some_and(|s| s.conflation_enabled),
            },
        );
        let first = next.rebuild_time_scale();
        *self = next;
        Ok(DataUpdateResponse {
            series: self.series_changes(id, SeriesUpdateKind::Replacement, first.is_some(), None),
            time_scale: self.time_changes(first),
        })
    }
    pub fn remove_series(&mut self, id: SeriesId) -> Result<DataUpdateResponse, DataLayerError> {
        if !self.series.contains_key(&id) {
            return Err(DataLayerError::UnknownSeries(id));
        }
        let mut next = self.clone();
        next.series.remove(&id);
        let first = next.rebuild_time_scale();
        *self = next;
        Ok(DataUpdateResponse {
            series: self.series_changes(id, SeriesUpdateKind::Removal, first.is_some(), None),
            time_scale: self.time_changes(first),
        })
    }
    /// Appends/replaces the latest row; historical updates must target an existing shared time point.
    pub fn update_series_data(
        &mut self,
        id: SeriesId,
        row: SeriesDataItem,
        historical: bool,
    ) -> Result<DataUpdateResponse, DataLayerError> {
        let state = self
            .series
            .get(&id)
            .ok_or(DataLayerError::UnknownSeries(id))?;
        if historical && state.conflation_enabled {
            return Err(DataLayerError::HistoricalUpdateWithConflation);
        }
        Self::validate_typed_item(state.kind, row)?;
        let last = state.last_time();
        if !historical && last.is_some_and(|t| row.timestamp_ms < t) {
            return Err(DataLayerError::OutOfOrderTime {
                previous_timestamp_ms: last.unwrap(),
                incoming_timestamp_ms: row.timestamp_ms,
            });
        }
        if historical && !self.time_indices.contains_key(&row.timestamp_ms) {
            return Err(DataLayerError::HistoricalTimeNotFound(row.timestamp_ms));
        }
        let mut next = self.clone();
        let rows = &mut next.series.get_mut(&id).unwrap().rows;
        let kind = if historical {
            match rows.binary_search_by_key(&row.timestamp_ms, |r| r.timestamp_ms) {
                Ok(i) => rows[i] = row,
                Err(i) => rows.insert(i, row),
            }
            SeriesUpdateKind::Historical
        } else if last == Some(row.timestamp_ms) {
            *rows.last_mut().unwrap() = row;
            SeriesUpdateKind::Realtime
        } else {
            rows.push(row);
            SeriesUpdateKind::Realtime
        };
        let first = next.rebuild_time_scale();
        *self = next;
        Ok(DataUpdateResponse {
            series: self.series_changes(id, kind, first.is_some(), Some(&[row])),
            time_scale: self.time_changes(first),
        })
    }
    pub fn pop_series_data(
        &mut self,
        id: SeriesId,
        count: usize,
    ) -> Result<(Vec<SeriesDataItem>, DataUpdateResponse), DataLayerError> {
        let state = self
            .series
            .get(&id)
            .ok_or(DataLayerError::UnknownSeries(id))?;
        if count == 0 || state.rows.is_empty() {
            return Ok((Vec::new(), self.empty_response()));
        }
        let mut next = self.clone();
        let rows = &mut next.series.get_mut(&id).unwrap().rows;
        let n = count.min(rows.len());
        let mut popped = rows.split_off(rows.len() - n);
        popped.reverse();
        let first = next.rebuild_time_scale();
        *self = next;
        Ok((
            popped,
            DataUpdateResponse {
                series: self.series_changes(
                    id,
                    SeriesUpdateKind::Pop,
                    first.is_some(),
                    Some(
                        self.series
                            .get(&id)
                            .map(|s| s.rows.as_slice())
                            .unwrap_or(&[]),
                    ),
                ),
                time_scale: self.time_changes(first),
            },
        ))
    }
    fn empty_response(&self) -> DataUpdateResponse {
        DataUpdateResponse {
            series: Vec::new(),
            time_scale: self.time_changes(None),
        }
    }
    fn series_changes(
        &self,
        updated_id: SeriesId,
        updated_kind: SeriesUpdateKind,
        reindex_all: bool,
        incremental: Option<&[SeriesDataItem]>,
    ) -> Vec<SeriesChanges> {
        if reindex_all {
            let mut changes: Vec<_> = self
                .series
                .iter()
                .filter(|(_, state)| !state.rows.is_empty())
                .map(|(id, state)| SeriesChanges {
                    series_id: *id,
                    kind: if *id == updated_id {
                        updated_kind
                    } else {
                        SeriesUpdateKind::TimeScaleReindex
                    },
                    full_replace: true,
                    data: self.index_rows(&state.rows),
                    removed_time_indices: Vec::new(),
                })
                .collect();
            if !changes.iter().any(|change| change.series_id == updated_id) {
                changes.push(SeriesChanges {
                    series_id: updated_id,
                    kind: updated_kind,
                    full_replace: true,
                    data: Vec::new(),
                    removed_time_indices: Vec::new(),
                });
            }
            return changes;
        }

        let full_replace = incremental.is_none()
            || matches!(
                updated_kind,
                SeriesUpdateKind::Replacement | SeriesUpdateKind::Pop | SeriesUpdateKind::Removal
            );
        let source_rows = incremental.or_else(|| {
            self.series
                .get(&updated_id)
                .map(|state| state.rows.as_slice())
        });
        let data = source_rows
            .map(|rows| self.index_rows(rows))
            .unwrap_or_default();
        let removed_time_indices = if full_replace {
            Vec::new()
        } else {
            source_rows
                .into_iter()
                .flatten()
                .filter(|row| row.value.is_none())
                .filter_map(|row| self.time_index(row.timestamp_ms))
                .collect()
        };
        vec![SeriesChanges {
            series_id: updated_id,
            kind: updated_kind,
            full_replace,
            data,
            removed_time_indices,
        }]
    }
    fn validate_rows(
        kind: SeriesDataKind,
        rows: impl IntoIterator<Item = SeriesDataItem>,
    ) -> Result<Vec<SeriesDataItem>, DataLayerError> {
        let mut out = Vec::new();
        let mut prev = None;
        for row in rows {
            Self::validate_typed_item(kind, row)?;
            if let Some(p) = prev {
                if row.timestamp_ms == p {
                    return Err(DataLayerError::DuplicateTime(row.timestamp_ms));
                }
                if row.timestamp_ms < p {
                    return Err(DataLayerError::OutOfOrderTime {
                        previous_timestamp_ms: p,
                        incoming_timestamp_ms: row.timestamp_ms,
                    });
                }
            }
            prev = Some(row.timestamp_ms);
            out.push(row);
        }
        Ok(out)
    }
    fn validate_typed_item(
        kind: SeriesDataKind,
        row: SeriesDataItem,
    ) -> Result<(), DataLayerError> {
        Self::validate_item(row)?;
        let matches = matches!(
            (kind, row.value),
            (_, None)
                | (
                    SeriesDataKind::Line
                        | SeriesDataKind::Area
                        | SeriesDataKind::Baseline
                        | SeriesDataKind::Histogram,
                    Some(SeriesDataValue::Single(_)),
                )
                | (
                    SeriesDataKind::Bar | SeriesDataKind::Candlestick,
                    Some(SeriesDataValue::Ohlc { .. }),
                )
                | (SeriesDataKind::Custom, Some(_))
        );
        if matches {
            Ok(())
        } else {
            Err(DataLayerError::ValueKindMismatch(row.timestamp_ms))
        }
    }
    fn validate_item(row: SeriesDataItem) -> Result<(), DataLayerError> {
        if row.value.is_some_and(|v| !v.is_valid()) {
            return Err(DataLayerError::InvalidValue(row.timestamp_ms));
        }
        Ok(())
    }
    fn rebuild_time_scale(&mut self) -> Option<usize> {
        let old = self.time_points.clone();
        let new: Vec<i64> = self
            .series
            .values()
            .flat_map(|s| s.rows.iter().map(|r| r.timestamp_ms))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let first = if old == new {
            None
        } else {
            Some(old.iter().zip(&new).take_while(|(a, b)| a == b).count())
        };
        self.time_points = new;
        self.time_indices = self
            .time_points
            .iter()
            .enumerate()
            .map(|(i, t)| (*t, i))
            .collect();
        first
    }
    fn index_rows(&self, rows: &[SeriesDataItem]) -> Vec<IndexedSeriesData> {
        rows.iter()
            .filter(|item| item.value.is_some())
            .filter_map(|item| {
                self.time_index(item.timestamp_ms)
                    .map(|time_index| IndexedSeriesData {
                        time_index,
                        item: *item,
                    })
            })
            .collect()
    }
    fn time_changes(&self, first: Option<usize>) -> TimeScaleChanges {
        let base = self
            .series
            .values()
            .flat_map(|s| s.rows.iter())
            .filter(|r| r.value.is_some())
            .filter_map(|r| self.time_index(r.timestamp_ms))
            .max();
        let points = first
            .map(|_| {
                self.time_points
                    .iter()
                    .enumerate()
                    .map(|(index, timestamp_ms)| TimeScalePoint {
                        index,
                        timestamp_ms: *timestamp_ms,
                    })
                    .collect()
            })
            .unwrap_or_default();
        TimeScaleChanges {
            first_changed_index: first,
            points,
            base_index: base,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn id(v: u64) -> SeriesId {
        SeriesId::new(v)
    }
    fn val(t: i64, v: f64) -> SeriesDataItem {
        SeriesDataItem::new(t, SeriesDataValue::Single(v))
    }
    fn ws(t: i64) -> SeriesDataItem {
        SeriesDataItem::whitespace(t)
    }
    #[test]
    fn shared_time_scale_unions_sparse_series_and_whitespace() {
        let mut d = DataLayer::new();
        let a = d
            .set_series_data(
                id(1),
                SeriesDataKind::Line,
                [val(10, 1.), ws(30), val(50, 5.)],
            )
            .unwrap();
        let b = d
            .set_series_data(id(2), SeriesDataKind::Histogram, [val(20, 2.), val(50, 3.)])
            .unwrap();
        assert_eq!(d.time_points(), &[10, 20, 30, 50]);
        assert_eq!(a.time_scale.base_index, Some(2));
        assert_eq!(b.time_scale.first_changed_index, Some(1));
        assert_eq!(
            b.time_scale
                .points
                .iter()
                .map(|point| point.timestamp_ms)
                .collect::<Vec<_>>(),
            vec![10, 20, 30, 50]
        );
        assert_eq!(
            b.time_scale
                .points
                .iter()
                .map(|point| point.timestamp_ms)
                .collect::<Vec<_>>(),
            vec![10, 20, 30, 50]
        );
        let histogram = b
            .series
            .iter()
            .find(|change| change.series_id == id(2))
            .unwrap();
        assert_eq!(
            histogram
                .data
                .iter()
                .map(|row| row.time_index)
                .collect::<Vec<_>>(),
            vec![1, 3]
        );
        assert!(b.series.iter().any(|change| change.series_id == id(1)
            && change.kind == SeriesUpdateKind::TimeScaleReindex
            && change.full_replace));
    }
    #[test]
    fn set_data_rejects_unsorted_and_duplicate_rows_atomically() {
        let mut d = DataLayer::new();
        d.set_series_data(id(1), SeriesDataKind::Line, [val(10, 1.)])
            .unwrap();
        let before = d.clone();
        assert_eq!(
            d.set_series_data(id(1), SeriesDataKind::Line, [val(20, 2.), val(10, 1.)]),
            Err(DataLayerError::OutOfOrderTime {
                previous_timestamp_ms: 20,
                incoming_timestamp_ms: 10
            })
        );
        assert_eq!(
            d.set_series_data(id(1), SeriesDataKind::Line, [val(20, 2.), val(20, 3.)]),
            Err(DataLayerError::DuplicateTime(20))
        );
        assert_eq!(d, before);
    }
    #[test]
    fn realtime_updates_replace_latest_append_and_reject_older() {
        let mut d = DataLayer::new();
        d.set_series_data(id(1), SeriesDataKind::Line, [val(10, 1.), val(20, 2.)])
            .unwrap();
        let replacement = d.update_series_data(id(1), val(20, 3.), false).unwrap();
        assert!(!replacement.series[0].full_replace);
        assert_eq!(replacement.series[0].data.len(), 1);
        d.update_series_data(id(1), val(30, 4.), false).unwrap();
        assert_eq!(
            d.series_data(id(1)).unwrap(),
            &[val(10, 1.), val(20, 3.), val(30, 4.)]
        );
        assert_eq!(
            d.update_series_data(id(1), val(15, 1.5), false),
            Err(DataLayerError::OutOfOrderTime {
                previous_timestamp_ms: 30,
                incoming_timestamp_ms: 15
            })
        );
    }
    #[test]
    fn historical_update_requires_shared_existing_time() {
        let mut d = DataLayer::new();
        d.set_series_data(id(1), SeriesDataKind::Line, [val(10, 1.), val(30, 3.)])
            .unwrap();
        d.set_series_data(id(2), SeriesDataKind::Histogram, [val(20, 2.)])
            .unwrap();
        d.update_series_data(id(1), val(20, 1.5), true).unwrap();
        assert_eq!(
            d.series_data(id(1)).unwrap(),
            &[val(10, 1.), val(20, 1.5), val(30, 3.)]
        );
        assert_eq!(
            d.update_series_data(id(1), val(25, 2.5), true),
            Err(DataLayerError::HistoricalTimeNotFound(25))
        );
    }
    #[test]
    fn whitespace_only_rows_extend_scale_not_base_index() {
        let mut d = DataLayer::new();
        let r = d
            .set_series_data(id(1), SeriesDataKind::Line, [val(10, 1.), ws(20), ws(30)])
            .unwrap();
        assert_eq!(d.time_points(), &[10, 20, 30]);
        assert_eq!(r.time_scale.base_index, Some(0));
        assert_eq!(r.series[0].data.len(), 1);
    }
    #[test]
    fn replacement_and_removal_keep_other_series_points() {
        let mut d = DataLayer::new();
        d.set_series_data(id(1), SeriesDataKind::Line, [val(10, 1.), val(20, 2.)])
            .unwrap();
        d.set_series_data(id(2), SeriesDataKind::Histogram, [val(20, 3.), val(30, 4.)])
            .unwrap();
        d.set_series_data(id(1), SeriesDataKind::Line, [val(40, 5.)])
            .unwrap();
        assert_eq!(d.time_points(), &[20, 30, 40]);
        d.remove_series(id(1)).unwrap();
        assert_eq!(d.time_points(), &[20, 30]);
    }
    #[test]
    fn pop_removes_rows_without_removing_points_owned_by_other_series() {
        let mut d = DataLayer::new();
        d.set_series_data(
            id(1),
            SeriesDataKind::Line,
            [val(10, 1.), val(20, 2.), val(30, 3.)],
        )
        .unwrap();
        d.set_series_data(id(2), SeriesDataKind::Histogram, [val(30, 4.), val(40, 5.)])
            .unwrap();
        let (popped, r) = d.pop_series_data(id(1), 2).unwrap();
        assert_eq!(popped, vec![val(30, 3.), val(20, 2.)]);
        assert_eq!(d.time_points(), &[10, 30, 40]);
        assert_eq!(r.time_scale.first_changed_index, Some(1));
        assert!(r.series[0].full_replace);
    }
    #[test]
    fn conflation_blocks_historical_updates() {
        let mut d = DataLayer::new();
        d.set_series_data(id(1), SeriesDataKind::Line, [val(10, 1.)])
            .unwrap();
        d.set_conflation_enabled(id(1), true).unwrap();
        assert_eq!(
            d.update_series_data(id(1), val(10, 2.), true),
            Err(DataLayerError::HistoricalUpdateWithConflation)
        );
    }
    #[test]
    fn invalid_values_do_not_mutate_data() {
        let mut d = DataLayer::new();
        assert_eq!(
            d.set_series_data(id(1), SeriesDataKind::Line, [val(10, f64::NAN)]),
            Err(DataLayerError::InvalidValue(10))
        );
        assert!(d.is_empty());
    }
    #[test]
    fn incremental_whitespace_update_explicitly_removes_the_previous_plot_row() {
        let mut layer = DataLayer::new();
        layer
            .set_series_data(id(1), SeriesDataKind::Line, [val(10, 1.0), val(20, 2.0)])
            .unwrap();

        let response = layer.update_series_data(id(1), ws(20), false).unwrap();
        let change = response
            .series
            .iter()
            .find(|change| change.series_id == id(1))
            .unwrap();

        assert!(!change.full_replace);
        assert!(change.data.is_empty());
        assert_eq!(change.removed_time_indices, vec![1]);
        assert_eq!(layer.series_data(id(1)).unwrap(), &[val(10, 1.0), ws(20)]);
    }
    #[test]
    fn empty_pop_response_keeps_current_base_index() {
        let mut layer = DataLayer::new();
        layer
            .set_series_data(id(1), SeriesDataKind::Line, [val(10, 1.0), val(20, 2.0)])
            .unwrap();

        let (popped, response) = layer.pop_series_data(id(1), 0).unwrap();

        assert!(popped.is_empty());
        assert!(response.series.is_empty());
        assert_eq!(response.time_scale.base_index, Some(1));
        assert!(response.time_scale.points.is_empty());
    }
    #[test]
    fn series_kind_rejects_incompatible_value_shapes() {
        let mut layer = DataLayer::new();
        assert_eq!(
            layer.set_series_data(id(1), SeriesDataKind::Candlestick, [val(10, 1.0)]),
            Err(DataLayerError::ValueKindMismatch(10))
        );
        assert_eq!(
            layer.set_series_data(
                id(2),
                SeriesDataKind::Line,
                [SeriesDataItem::new(
                    10,
                    SeriesDataValue::Ohlc {
                        open: 1.0,
                        high: 2.0,
                        low: 0.0,
                        close: 1.5,
                    }
                )],
            ),
            Err(DataLayerError::ValueKindMismatch(10))
        );
        assert!(layer.is_empty());
    }
    #[test]
    fn unknown_series_is_an_error() {
        let mut d = DataLayer::new();
        assert_eq!(
            d.remove_series(id(1)),
            Err(DataLayerError::UnknownSeries(id(1)))
        );
        assert_eq!(
            d.update_series_data(id(1), val(1, 1.), false),
            Err(DataLayerError::UnknownSeries(id(1)))
        );
        assert_eq!(
            d.pop_series_data(id(1), 1),
            Err(DataLayerError::UnknownSeries(id(1)))
        );
    }
}
