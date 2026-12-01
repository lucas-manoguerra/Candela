//! Composition of visible time ticks, formatting, coordinates, and edge layout.

use std::collections::HashSet;

use crate::tick_mark_formatter::{TickMarkFormatOptions, TickMarkFormatter};
use crate::tick_mark_label_cache::TickMarkLabelCache;
use crate::tick_marks::{TickMarkSelectionRequest, TickMarks};
use crate::time_axis_layout::{
    TimeAxisLabelCandidate, TimeAxisLabelLayout, TimeAxisLabelLayoutConfig, layout_time_axis_labels,
};

pub struct TimeAxisLabelBuildRequest<'a> {
    pub selection: TickMarkSelectionRequest,
    pub indices_with_data: &'a HashSet<usize>,
    pub format_options: TickMarkFormatOptions,
    pub formatter_revision: u64,
    pub layout: TimeAxisLabelLayoutConfig,
}

pub fn build_time_axis_labels(
    tick_marks: &mut TickMarks,
    label_cache: &mut TickMarkLabelCache,
    request: TimeAxisLabelBuildRequest<'_>,
    formatter: Option<&dyn TickMarkFormatter>,
    mut coordinate_for_index: impl FnMut(usize) -> Option<f64>,
) -> Vec<TimeAxisLabelLayout> {
    let selected = tick_marks.build_visible(request.selection, request.indices_with_data);
    let candidates = selected
        .into_iter()
        .filter_map(|mark| {
            let coordinate = coordinate_for_index(mark.index)?;
            Some(TimeAxisLabelCandidate {
                index: mark.index,
                coordinate,
                label: label_cache.format(
                    mark.timestamp_ms,
                    mark.weight,
                    request.format_options,
                    request.formatter_revision,
                    formatter,
                ),
                weight: mark.weight,
            })
        })
        .collect::<Vec<_>>();

    layout_time_axis_labels(&candidates, request.layout)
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

    fn request<'a>(
        selection: TickMarkSelectionRequest,
        indices_with_data: &'a HashSet<usize>,
        format_options: TickMarkFormatOptions,
        formatter_revision: u64,
        layout: TimeAxisLabelLayoutConfig,
    ) -> TimeAxisLabelBuildRequest<'a> {
        TimeAxisLabelBuildRequest {
            selection,
            indices_with_data,
            format_options,
            formatter_revision,
            layout,
        }
    }

    #[test]
    fn composes_selection_formatting_coordinates_and_layout() {
        let (mut marks, data) = fixture();
        let mut cache = TickMarkLabelCache::default();
        let labels = build_time_axis_labels(
            &mut marks,
            &mut cache,
            request(
                selection(),
                &data,
                TickMarkFormatOptions {
                    time_visible: true,
                    seconds_visible: false,
                },
                0,
                layout(),
            ),
            None,
            |index| Some(index as f64 * 10.0),
        );

        assert!(!labels.is_empty());
        assert!(labels.iter().all(|label| label.coordinate.is_finite()));
        assert!(labels.iter().all(|label| !label.label.is_empty()));
        assert!(labels.windows(2).all(|pair| pair[0].index < pair[1].index));
        assert!(!cache.is_empty());
    }

    #[test]
    fn custom_formatter_is_used_by_the_composed_pipeline() {
        let (mut marks, data) = fixture();
        let mut cache = TickMarkLabelCache::default();
        let labels = build_time_axis_labels(
            &mut marks,
            &mut cache,
            request(
                selection(),
                &data,
                TickMarkFormatOptions::default(),
                1,
                layout(),
            ),
            Some(&PrefixFormatter),
            |index| Some(index as f64),
        );

        assert!(labels.iter().all(|label| {
            label.label.starts_with("Time:") || label.label.starts_with("DayOfMonth:")
        }));
    }

    #[test]
    fn missing_coordinates_exclude_only_the_unmappable_tick() {
        let (mut marks, data) = fixture();
        let mut cache = TickMarkLabelCache::default();
        let labels = build_time_axis_labels(
            &mut marks,
            &mut cache,
            request(
                selection(),
                &data,
                TickMarkFormatOptions::default(),
                0,
                layout(),
            ),
            None,
            |index| (index != 4).then_some(index as f64),
        );

        assert!(labels.iter().all(|label| label.index != 4));
    }

    #[test]
    fn whitespace_policy_is_applied_before_labels_are_formatted() {
        let (mut marks, _) = fixture();
        let data = [0, 4, 8].into_iter().collect::<HashSet<_>>();
        let mut cache = TickMarkLabelCache::default();
        let labels = build_time_axis_labels(
            &mut marks,
            &mut cache,
            request(
                TickMarkSelectionRequest {
                    ignore_whitespace_indices: true,
                    indices_with_data_revision: 1,
                    ..selection()
                },
                &data,
                TickMarkFormatOptions::default(),
                0,
                layout(),
            ),
            None,
            |index| Some(index as f64),
        );

        assert!(labels.iter().all(|label| data.contains(&label.index)));
    }

    #[test]
    fn layout_range_is_respected_after_tick_selection() {
        let (mut marks, data) = fixture();
        let mut cache = TickMarkLabelCache::default();
        let labels = build_time_axis_labels(
            &mut marks,
            &mut cache,
            request(
                selection(),
                &data,
                TickMarkFormatOptions::default(),
                0,
                TimeAxisLabelLayoutConfig {
                    first_index: 4,
                    last_index: 8,
                    ..layout()
                },
            ),
            None,
            |index| Some(index as f64),
        );

        assert!(labels.iter().all(|label| (4..=8).contains(&label.index)));
    }
}
pub fn build_time_axis_labels_with_localization(
    tick_marks: &mut TickMarks,
    label_cache: &mut TickMarkLabelCache,
    mut request: TimeAxisLabelBuildRequest<'_>,
    localization: &crate::localization::ChartLocalization,
    coordinate_for_index: impl FnMut(usize) -> Option<f64>,
) -> Vec<TimeAxisLabelLayout> {
    request.format_options = crate::tick_mark_formatter::TickMarkFormatOptions {
        time_visible: localization.options().time_visible,
        seconds_visible: localization.options().seconds_visible,
    };
    request.formatter_revision = localization.revision();
    build_time_axis_labels(
        tick_marks,
        label_cache,
        request,
        Some(localization),
        coordinate_for_index,
    )
}
#[cfg(test)]
mod localization_integration_tests {
    use super::*;
    use crate::time::TickMarkWeight;

    #[test]
    fn localized_pipeline_uses_icu4x_and_locale_revision_in_cache_key() {
        let timestamps = (0..8).map(|index| index * 60_000).collect::<Vec<_>>();
        let weights = vec![TickMarkWeight::Minute1; timestamps.len()];
        let mut marks = TickMarks::new();
        marks.set_time_scale_points(&timestamps, &weights, 0);
        let data = HashSet::new();
        let mut cache = TickMarkLabelCache::default();
        let request = || TimeAxisLabelBuildRequest {
            selection: TickMarkSelectionRequest {
                spacing: 1.0,
                max_label_width: 2.0,
                first_visible_index: 0,
                last_visible_index: 7,
                ignore_whitespace_indices: false,
                indices_with_data_revision: 0,
            },
            indices_with_data: &data,
            format_options: TickMarkFormatOptions::default(),
            formatter_revision: 0,
            layout: TimeAxisLabelLayoutConfig {
                bar_spacing: 4.0,
                max_label_width: 20.0,
                first_index: 0,
                last_index: 7,
                earliest_second_label_index: 1,
                second_last_label_index: 6,
                fix_left_edge: true,
                fix_right_edge: true,
                all_scaling_and_scrolling_disabled: false,
            },
        };
        let english =
            crate::localization::ChartLocalization::new(crate::localization::LocalizationOptions {
                locale: "en-US".into(),
                time_visible: true,
                ..Default::default()
            })
            .unwrap();
        let spanish =
            crate::localization::ChartLocalization::new(crate::localization::LocalizationOptions {
                locale: "es-AR".into(),
                time_visible: true,
                ..Default::default()
            })
            .unwrap();
        let first = build_time_axis_labels_with_localization(
            &mut marks,
            &mut cache,
            request(),
            &english,
            |index| Some(index as f64 * 10.0),
        );
        let second = build_time_axis_labels_with_localization(
            &mut marks,
            &mut cache,
            request(),
            &spanish,
            |index| Some(index as f64 * 10.0),
        );
        assert!(!first.is_empty());
        assert_eq!(first.len(), second.len());
        assert!(second.iter().all(|label| !label.label.is_empty()));
        assert!(cache.len() >= first.len() + second.len());
    }
}
