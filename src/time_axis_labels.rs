use std::collections::HashSet;

use crate::tick_mark_formatter::{TickMarkFormatOptions, TickMarkFormatter, format_tick_mark};
use crate::tick_marks::{TickMarkSelectionRequest, TickMarks};
use crate::time_axis_layout::{
    TimeAxisLabelCandidate, TimeAxisLabelLayout, TimeAxisLabelLayoutConfig, layout_time_axis_labels,
};
pub fn build_time_axis_labels(
    tick_marks: &mut TickMarks,
    selection: TickMarkSelectionRequest,
    indices_with_data: &HashSet<usize>,
    format_options: TickMarkFormatOptions,
    formatter: Option<&dyn TickMarkFormatter>,
    layout: TimeAxisLabelLayoutConfig,
    mut coordinate_for_index: impl FnMut(usize) -> Option<f64>,
) -> Vec<TimeAxisLabelLayout> {
    let selected = tick_marks.build_visible(selection, indices_with_data);
    let candidates = selected
        .into_iter()
        .filter_map(|mark| {
            let coordinate = coordinate_for_index(mark.index)?;
            Some(TimeAxisLabelCandidate {
                index: mark.index,
                coordinate,
                label: format_tick_mark(mark.timestamp_ms, mark.weight, format_options, formatter),
                weight: mark.weight,
            })
        })
        .collect::<Vec<_>>();

    layout_time_axis_labels(&candidates, layout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tick_mark_formatter::TickMarkType;
    use crate::time::TickMarkWeight;

    struct PrefixFormatter;

    impl TickMarkFormatter for PrefixFormatter {
        fn format(&self, timestamp_ms: i64, mark_type: TickMarkType) -> Option<String> {
            Some(format!("{mark_type:?}:{timestamp_ms}"))
        }
    }

    fn fixture() -> (TickMarks, HashSet<usize>) {
        let timestamps = (0..12).map(|index| index * 60_000).collect::<Vec<_>>();
        let weights = (0..12)
            .map(|index| {
                if index % 4 == 0 {
                    TickMarkWeight::Hour1
                } else {
                    TickMarkWeight::Minute1
                }
            })
            .collect::<Vec<_>>();
        let mut marks = TickMarks::new();
        marks.set_time_scale_points(&timestamps, &weights, 0);
        (marks, HashSet::new())
    }

    fn selection() -> TickMarkSelectionRequest {
        TickMarkSelectionRequest {
            spacing: 1.0,
            max_label_width: 2.0,
            first_visible_index: 0,
            last_visible_index: 11,
            ignore_whitespace_indices: false,
            indices_with_data_revision: 0,
        }
    }

    fn layout() -> TimeAxisLabelLayoutConfig {
        TimeAxisLabelLayoutConfig {
            bar_spacing: 4.0,
            max_label_width: 20.0,
            first_index: 0,
            last_index: 11,
            earliest_second_label_index: 2,
            second_last_label_index: 9,
            fix_left_edge: true,
            fix_right_edge: true,
            all_scaling_and_scrolling_disabled: false,
        }
    }

    #[test]
    fn composes_selection_formatting_coordinates_and_layout() {
        let (mut marks, data) = fixture();
        let labels = build_time_axis_labels(
            &mut marks,
            selection(),
            &data,
            TickMarkFormatOptions {
                time_visible: true,
                seconds_visible: false,
            },
            None,
            layout(),
            |index| Some(index as f64 * 10.0),
        );

        assert!(!labels.is_empty());
        assert!(labels.iter().all(|label| label.coordinate.is_finite()));
        assert!(labels.iter().all(|label| !label.label.is_empty()));
        assert!(labels.windows(2).all(|pair| pair[0].index < pair[1].index));
    }

    #[test]
    fn custom_formatter_is_used_by_the_composed_pipeline() {
        let (mut marks, data) = fixture();
        let labels = build_time_axis_labels(
            &mut marks,
            selection(),
            &data,
            TickMarkFormatOptions::default(),
            Some(&PrefixFormatter),
            layout(),
            |index| Some(index as f64),
        );

        assert!(labels.iter().all(|label| {
            label.label.starts_with("Time:") || label.label.starts_with("DayOfMonth:")
        }));
    }

    #[test]
    fn missing_coordinates_exclude_only_the_unmappable_tick() {
        let (mut marks, data) = fixture();
        let labels = build_time_axis_labels(
            &mut marks,
            selection(),
            &data,
            TickMarkFormatOptions::default(),
            None,
            layout(),
            |index| (index != 4).then_some(index as f64),
        );

        assert!(labels.iter().all(|label| label.index != 4));
    }

    #[test]
    fn whitespace_policy_is_applied_before_labels_are_formatted() {
        let (mut marks, _) = fixture();
        let data = [0, 4, 8].into_iter().collect::<HashSet<_>>();
        let labels = build_time_axis_labels(
            &mut marks,
            TickMarkSelectionRequest {
                ignore_whitespace_indices: true,
                indices_with_data_revision: 1,
                ..selection()
            },
            &data,
            TickMarkFormatOptions::default(),
            None,
            layout(),
            |index| Some(index as f64),
        );

        assert!(labels.iter().all(|label| data.contains(&label.index)));
    }

    #[test]
    fn layout_range_is_respected_after_tick_selection() {
        let (mut marks, data) = fixture();
        let labels = build_time_axis_labels(
            &mut marks,
            selection(),
            &data,
            TickMarkFormatOptions::default(),
            None,
            TimeAxisLabelLayoutConfig {
                first_index: 4,
                last_index: 8,
                ..layout()
            },
            |index| Some(index as f64),
        );

        assert!(labels.iter().all(|label| (4..=8).contains(&label.index)));
    }
}
