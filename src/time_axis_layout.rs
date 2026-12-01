//! Edge-aware alignment of measured time-axis labels.

use crate::time::TickMarkWeight;

#[derive(Debug, Clone, PartialEq)]
pub struct TimeAxisLabelCandidate {
    pub index: usize,
    pub coordinate: f64,
    pub label: String,
    pub weight: TickMarkWeight,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeAxisLabelLayoutConfig {
    pub bar_spacing: f64,
    pub max_label_width: f64,
    pub first_index: usize,
    pub last_index: usize,
    pub earliest_second_label_index: usize,
    pub second_last_label_index: usize,
    pub fix_left_edge: bool,
    pub fix_right_edge: bool,
    pub all_scaling_and_scrolling_disabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeAxisLabelLayout {
    pub index: usize,
    pub coordinate: f64,
    pub label: String,
    pub weight: TickMarkWeight,
    pub needs_edge_alignment: bool,
}

pub fn layout_time_axis_labels(
    candidates: &[TimeAxisLabelCandidate],
    config: TimeAxisLabelLayoutConfig,
) -> Vec<TimeAxisLabelLayout> {
    if !config.bar_spacing.is_finite()
        || config.bar_spacing <= 0.0
        || !config.max_label_width.is_finite()
        || config.max_label_width < 0.0
        || config.first_index > config.last_index
    {
        return Vec::new();
    }

    let all_edges_fixed = config.all_scaling_and_scrolling_disabled;
    let fix_left = config.fix_left_edge || all_edges_fixed;
    let fix_right = config.fix_right_edge || all_edges_fixed;
    let align_edges = config.bar_spacing <= config.max_label_width / 2.0
        || config.all_scaling_and_scrolling_disabled;

    candidates
        .iter()
        .filter(|candidate| {
            (config.first_index..=config.last_index).contains(&candidate.index)
                && candidate.coordinate.is_finite()
        })
        .map(|candidate| TimeAxisLabelLayout {
            index: candidate.index,
            coordinate: candidate.coordinate,
            label: candidate.label.clone(),
            weight: candidate.weight,
            needs_edge_alignment: align_edges
                && ((fix_left && candidate.index <= config.earliest_second_label_index)
                    || (fix_right && candidate.index >= config.second_last_label_index)),
        })
        .collect()
}

pub fn align_time_axis_label_coordinate(
    coordinate: f64,
    measured_label_width: f64,
    axis_width: f64,
) -> f64 {
    if !coordinate.is_finite()
        || !measured_label_width.is_finite()
        || measured_label_width < 0.0
        || !axis_width.is_finite()
        || axis_width <= 0.0
    {
        return coordinate;
    }

    let left = (coordinate - measured_label_width / 2.0).floor() + 0.5;
    if left < 0.0 {
        coordinate + left.abs()
    } else if left + measured_label_width > axis_width {
        coordinate - (axis_width - (left + measured_label_width)).abs()
    } else {
        coordinate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(index: usize, coordinate: f64) -> TimeAxisLabelCandidate {
        TimeAxisLabelCandidate {
            index,
            coordinate,
            label: format!("label-{index}"),
            weight: TickMarkWeight::Day,
        }
    }

    fn config() -> TimeAxisLabelLayoutConfig {
        TimeAxisLabelLayoutConfig {
            bar_spacing: 4.0,
            max_label_width: 80.0,
            first_index: 10,
            last_index: 100,
            earliest_second_label_index: 30,
            second_last_label_index: 80,
            fix_left_edge: true,
            fix_right_edge: true,
            all_scaling_and_scrolling_disabled: false,
        }
    }

    #[test]
    fn only_visible_marks_are_returned() {
        let result = layout_time_axis_labels(
            &[
                candidate(9, 5.0),
                candidate(10, 10.0),
                candidate(100, 90.0),
                candidate(101, 95.0),
            ],
            config(),
        );
        assert_eq!(
            result.iter().map(|item| item.index).collect::<Vec<_>>(),
            [10, 100]
        );
    }

    #[test]
    fn fixed_edges_request_alignment_only_near_the_edges() {
        let result = layout_time_axis_labels(
            &[candidate(10, 2.0), candidate(31, 50.0), candidate(80, 98.0)],
            config(),
        );
        assert!(result[0].needs_edge_alignment);
        assert!(!result[1].needs_edge_alignment);
        assert!(result[2].needs_edge_alignment);
    }

    #[test]
    fn freely_scrollable_edges_do_not_request_alignment() {
        let mut options = config();
        options.fix_left_edge = false;
        options.fix_right_edge = false;
        let result = layout_time_axis_labels(&[candidate(10, 2.0), candidate(100, 98.0)], options);
        assert!(result.iter().all(|item| !item.needs_edge_alignment));
    }

    #[test]
    fn sufficient_bar_spacing_disables_edge_alignment() {
        let mut options = config();
        options.bar_spacing = 50.0;
        let result = layout_time_axis_labels(&[candidate(10, 2.0)], options);
        assert!(!result[0].needs_edge_alignment);
    }

    #[test]
    fn all_scaling_disabled_fixes_both_edges() {
        let mut options = config();
        options.fix_left_edge = false;
        options.fix_right_edge = false;
        options.all_scaling_and_scrolling_disabled = true;
        let result = layout_time_axis_labels(&[candidate(10, 2.0), candidate(100, 98.0)], options);
        assert!(result.iter().all(|item| item.needs_edge_alignment));
    }

    #[test]
    fn measured_label_is_shifted_inside_left_and_right_edges() {
        assert_eq!(align_time_axis_label_coordinate(2.0, 20.0, 100.0), 9.5);
        assert_eq!(align_time_axis_label_coordinate(98.0, 20.0, 100.0), 89.5);
        assert_eq!(align_time_axis_label_coordinate(50.0, 20.0, 100.0), 50.0);
    }

    #[test]
    fn invalid_measurements_leave_coordinate_unchanged() {
        assert_eq!(align_time_axis_label_coordinate(4.0, f64::NAN, 100.0), 4.0);
        assert_eq!(align_time_axis_label_coordinate(4.0, 10.0, 0.0), 4.0);
    }

    #[test]
    fn invalid_layout_configuration_returns_no_labels() {
        let mut options = config();
        options.bar_spacing = f64::NAN;
        assert!(layout_time_axis_labels(&[candidate(10, 2.0)], options).is_empty());
    }
}
