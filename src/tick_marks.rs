use std::collections::{BTreeMap, HashSet};

use crate::time::TickMarkWeight;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TickMark {
    pub index: usize,
    pub timestamp_ms: i64,
    pub weight: TickMarkWeight,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MarksCache {
    max_indexes_per_mark: usize,
    indices_with_data_id: u64,
    check_indices_for_data: bool,
    marks: Vec<TickMark>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TickMarkSelectionRequest {
    pub spacing: f64,
    pub max_label_width: f64,
    pub first_visible_index: usize,
    pub last_visible_index: usize,
    pub ignore_whitespace_indices: bool,
    pub indices_with_data_revision: u64,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TickMarks {
    marks_by_weight: BTreeMap<TickMarkWeight, Vec<TickMark>>,
    cache: Option<MarksCache>,
    uniform_distribution: bool,
}

impl TickMarks {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_uniform_distribution(&mut self, uniform: bool) {
        if self.uniform_distribution != uniform {
            self.uniform_distribution = uniform;
            self.cache = None;
        }
    }

    pub fn set_time_scale_points(
        &mut self,
        timestamps_ms: &[i64],
        weights: &[TickMarkWeight],
        first_changed_index: usize,
    ) {
        assert_eq!(timestamps_ms.len(), weights.len());
        let first_changed_index = first_changed_index.min(timestamps_ms.len());
        self.remove_marks_since_index(first_changed_index);
        self.cache = None;
        for index in first_changed_index..timestamps_ms.len() {
            self.marks_by_weight
                .entry(weights[index])
                .or_default()
                .push(TickMark {
                    index,
                    timestamp_ms: timestamps_ms[index],
                    weight: weights[index],
                });
        }
    }

    pub fn build(
        &mut self,
        spacing: f64,
        max_width: f64,
        check_indices_for_data: bool,
        indices_with_data: &HashSet<usize>,
        indices_with_data_id: u64,
    ) -> &[TickMark] {
        if !spacing.is_finite() || spacing <= 0.0 || !max_width.is_finite() || max_width < 0.0 {
            return &[];
        }
        let max_indexes_per_mark = (max_width / spacing).ceil().min(usize::MAX as f64) as usize;
        let rebuild = self.cache.as_ref().is_none_or(|cache| {
            cache.max_indexes_per_mark != max_indexes_per_mark
                || cache.indices_with_data_id != indices_with_data_id
                || cache.check_indices_for_data != check_indices_for_data
        });
        if rebuild {
            let marks = self.build_marks_impl(
                max_indexes_per_mark,
                check_indices_for_data,
                indices_with_data,
            );
            self.cache = Some(MarksCache {
                max_indexes_per_mark,
                indices_with_data_id,
                check_indices_for_data,
                marks,
            });
        }
        self.cache
            .as_ref()
            .map_or(&[], |cache| cache.marks.as_slice())
    }

    /// Builds the visible subset using the time-scale whitespace policy.
    ///
    /// The expensive weighted selection remains cached by build; viewport filtering
    /// is deliberately applied afterwards because scrolling does not change mark priority.
    pub fn build_visible(
        &mut self,
        request: TickMarkSelectionRequest,
        indices_with_data: &HashSet<usize>,
    ) -> Vec<TickMark> {
        if request.first_visible_index > request.last_visible_index {
            return Vec::new();
        }

        self.build(
            request.spacing,
            request.max_label_width,
            request.ignore_whitespace_indices,
            indices_with_data,
            request.indices_with_data_revision,
        )
        .iter()
        .copied()
        .filter(|mark| {
            (request.first_visible_index..=request.last_visible_index).contains(&mark.index)
        })
        .collect()
    }
    pub fn invalidate(&mut self) {
        self.cache = None;
    }

    fn remove_marks_since_index(&mut self, since_index: usize) {
        if since_index == 0 {
            self.marks_by_weight.clear();
            return;
        }
        self.marks_by_weight.retain(|_, marks| {
            let split = marks.partition_point(|mark| mark.index < since_index);
            marks.truncate(split);
            !marks.is_empty()
        });
    }

    fn build_marks_impl(
        &self,
        max_indexes_per_mark: usize,
        check_indices_for_data: bool,
        indices_with_data: &HashSet<usize>,
    ) -> Vec<TickMark> {
        let included =
            |mark: &TickMark| !check_indices_for_data || indices_with_data.contains(&mark.index);
        let mut marks: Vec<TickMark> = Vec::new();
        for current_weight in self.marks_by_weight.iter().rev().map(|(_, marks)| marks) {
            let previous_marks = marks;
            marks = Vec::new();
            let mut previous_pointer = 0;
            let mut right_index = usize::MAX;
            let mut left_index = None;
            for mark in current_weight {
                while previous_pointer < previous_marks.len() {
                    let previous = previous_marks[previous_pointer];
                    if previous.index < mark.index && included(&previous) {
                        marks.push(previous);
                        previous_pointer += 1;
                        left_index = Some(previous.index);
                        right_index = usize::MAX;
                    } else {
                        right_index = previous.index;
                        break;
                    }
                }
                let right_distance = right_index.saturating_sub(mark.index);
                let left_distance =
                    left_index.map_or(usize::MAX, |left| mark.index.saturating_sub(left));
                if right_distance >= max_indexes_per_mark
                    && left_distance >= max_indexes_per_mark
                    && included(mark)
                {
                    marks.push(*mark);
                    left_index = Some(mark.index);
                } else if self.uniform_distribution {
                    return previous_marks;
                }
            }
            for previous in previous_marks.iter().skip(previous_pointer) {
                if included(previous) {
                    marks.push(*previous);
                }
            }
        }
        marks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> TickMarks {
        let timestamps = (0..20).map(|index| index * 60_000).collect::<Vec<_>>();
        let weights = (0..20)
            .map(|index| {
                if index % 5 == 0 {
                    TickMarkWeight::Hour1
                } else {
                    TickMarkWeight::Minute1
                }
            })
            .collect::<Vec<_>>();
        let mut marks = TickMarks::new();
        marks.set_time_scale_points(&timestamps, &weights, 0);
        marks
    }

    #[test]
    fn higher_weight_marks_take_precedence_and_lower_weights_fill_gaps() {
        let mut marks = sample();
        let selected = marks.build(1.0, 3.0, false, &HashSet::new(), 0);
        assert!(
            selected
                .iter()
                .any(|mark| mark.weight == TickMarkWeight::Hour1)
        );
        assert!(
            selected
                .windows(2)
                .all(|pair| pair[0].index < pair[1].index)
        );
        assert!(
            selected
                .windows(2)
                .all(|pair| pair[1].index - pair[0].index >= 3)
        );
    }

    #[test]
    fn data_filter_excludes_indices_without_data() {
        let mut marks = sample();
        let data = [0, 5, 10, 15].into_iter().collect::<HashSet<_>>();
        let selected = marks.build(1.0, 2.0, true, &data, 1);
        assert!(selected.iter().all(|mark| data.contains(&mark.index)));
    }

    #[test]
    fn cache_rebuilds_when_spacing_or_data_revision_changes() {
        let mut marks = sample();
        let dense = marks.build(1.0, 2.0, false, &HashSet::new(), 0).len();
        let sparse = marks.build(1.0, 8.0, false, &HashSet::new(), 0).len();
        assert!(dense >= sparse);
        let data = [0, 10].into_iter().collect::<HashSet<_>>();
        let filtered = marks.build(1.0, 2.0, true, &data, 1);
        assert!(filtered.iter().all(|mark| data.contains(&mark.index)));
    }

    #[test]
    fn incremental_updates_preserve_prefix_and_replace_changed_suffix() {
        let mut marks = sample();
        let _ = marks.build(1.0, 2.0, false, &HashSet::new(), 0);
        let timestamps = (0..22).map(|index| index * 60_000).collect::<Vec<_>>();
        let weights = (0..22)
            .map(|index| {
                if index % 5 == 0 {
                    TickMarkWeight::Hour1
                } else {
                    TickMarkWeight::Minute1
                }
            })
            .collect::<Vec<_>>();
        marks.set_time_scale_points(&timestamps, &weights, 20);
        let selected = marks.build(1.0, 2.0, false, &HashSet::new(), 0);
        assert!(selected.iter().any(|mark| mark.index == 20));
    }

    #[test]
    fn visible_selection_filters_marks_without_rebuilding_weighted_cache() {
        let mut marks = sample();
        let data = HashSet::new();
        let request = TickMarkSelectionRequest {
            spacing: 1.0,
            max_label_width: 2.0,
            first_visible_index: 5,
            last_visible_index: 14,
            ignore_whitespace_indices: false,
            indices_with_data_revision: 0,
        };
        let visible = marks.build_visible(request, &data);
        assert!(!visible.is_empty());
        assert!(visible.iter().all(|mark| (5..=14).contains(&mark.index)));
        let cache = marks.cache.clone();
        let _ = marks.build_visible(
            TickMarkSelectionRequest {
                first_visible_index: 0,
                last_visible_index: 4,
                ..request
            },
            &data,
        );
        assert_eq!(marks.cache, cache);
    }

    #[test]
    fn visible_selection_applies_whitespace_filter_before_viewport_filter() {
        let mut marks = sample();
        let data = [5, 10].into_iter().collect::<HashSet<_>>();
        let request = TickMarkSelectionRequest {
            spacing: 1.0,
            max_label_width: 1.0,
            first_visible_index: 0,
            last_visible_index: 19,
            ignore_whitespace_indices: true,
            indices_with_data_revision: 7,
        };
        let visible = marks.build_visible(request, &data);
        assert!(visible.iter().all(|mark| data.contains(&mark.index)));
    }

    #[test]
    fn inverted_visible_range_returns_no_marks() {
        let mut marks = sample();
        let request = TickMarkSelectionRequest {
            spacing: 1.0,
            max_label_width: 2.0,
            first_visible_index: 10,
            last_visible_index: 5,
            ignore_whitespace_indices: false,
            indices_with_data_revision: 0,
        };
        assert!(marks.build_visible(request, &HashSet::new()).is_empty());
    }
    #[test]
    fn uniform_distribution_keeps_the_previous_weight_level_when_a_mark_conflicts() {
        let mut marks = sample();
        marks.set_uniform_distribution(true);
        let selected = marks.build(1.0, 2.0, false, &HashSet::new(), 0);
        assert!(
            selected
                .iter()
                .all(|mark| mark.weight == TickMarkWeight::Hour1)
        );
    }
}
