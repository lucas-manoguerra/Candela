#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Rect {
    pub fn new(left: f64, top: f64, right: f64, bottom: f64) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn width(self) -> f64 {
        self.right - self.left
    }

    pub fn height(self) -> f64 {
        self.bottom - self.top
    }

    pub fn is_valid(self) -> bool {
        self.left.is_finite()
            && self.top.is_finite()
            && self.right.is_finite()
            && self.bottom.is_finite()
            && self.right > self.left
            && self.bottom > self.top
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneRect {
    pub index: usize,
    pub rect: Rect,
}

#[derive(Debug, Clone)]
pub struct ChartLayout {
    pub full: Rect,
    pub plot: Rect,
    pub price_axis_left: Rect,
    pub price_axis_right: Rect,
    pub time_axis: Rect,
    pub volume_panel: Rect,
    pub additional_panes: Vec<PaneRect>,
}

impl ChartLayout {
    pub fn compute(full_width: f64, full_height: f64) -> Self {
        Self::compute_with_left_price_axis(full_width, full_height, false)
    }

    pub fn compute_with_left_price_axis(
        full_width: f64,
        full_height: f64,
        show_left_price_axis: bool,
    ) -> Self {
        if !full_width.is_finite()
            || !full_height.is_finite()
            || full_width <= 0.0
            || full_height <= 0.0
        {
            return Self::empty();
        }

        let full = Rect::new(0.0, 0.0, full_width, full_height);

        let left_gutter = (full_width * 0.012).clamp(8.0, 16.0).min(full_width * 0.12);
        let price_axis_width = (full_width * 0.09).clamp(56.0, 96.0).min(full_width * 0.35);
        let title_height = (full_height * 0.02).clamp(4.0, 12.0);
        let minimum_plot_height = 16.0;
        let minimum_time_axis_height = 12.0;
        let minimum_volume_panel_height = 18.0;
        let mut time_axis_height = (full_height * 0.075).clamp(12.0, 40.0);
        let mut volume_panel_height = (full_height * 0.14).clamp(18.0, 72.0);

        let available_for_bottom = full_height - title_height - minimum_plot_height;
        let minimum_bottom = minimum_time_axis_height + minimum_volume_panel_height;
        if available_for_bottom < minimum_bottom {
            return Self::empty();
        }

        let distributable = available_for_bottom - minimum_bottom;
        let desired_extra = (time_axis_height - minimum_time_axis_height)
            + (volume_panel_height - minimum_volume_panel_height);
        if desired_extra > distributable {
            let factor = distributable / desired_extra;
            time_axis_height =
                minimum_time_axis_height + (time_axis_height - minimum_time_axis_height) * factor;
            volume_panel_height = minimum_volume_panel_height
                + (volume_panel_height - minimum_volume_panel_height) * factor;
        }

        let plot_left = left_gutter
            + if show_left_price_axis {
                price_axis_width
            } else {
                0.0
            };
        let plot_right = full_width - price_axis_width;
        let plot_top = title_height;
        let plot_bottom = full_height - time_axis_height - volume_panel_height;

        let plot = Rect::new(plot_left, plot_top, plot_right, plot_bottom);
        if plot.width() < 24.0 || plot.height() < 16.0 {
            return Self::empty();
        }

        let price_axis_left = Rect::new(0.0, plot_top, plot_left, plot_bottom);
        let price_axis_right = Rect::new(plot_right, plot_top, full_width, plot_bottom);
        let volume_panel = Rect::new(
            plot_left,
            plot_bottom,
            plot_right,
            plot_bottom + volume_panel_height,
        );
        let time_axis = Rect::new(plot_left, volume_panel.bottom, plot_right, full_height);

        Self {
            full,
            plot,
            price_axis_left,
            price_axis_right,
            time_axis,
            volume_panel,
            additional_panes: Vec::new(),
        }
    }

    pub fn empty() -> Self {
        let zero = Rect::new(0.0, 0.0, 0.0, 0.0);
        Self {
            full: zero,
            plot: zero,
            price_axis_left: zero,
            price_axis_right: zero,
            time_axis: zero,
            volume_panel: zero,
            additional_panes: Vec::new(),
        }
    }

    pub fn is_valid(&self) -> bool {
        if !self.full.is_valid()
            || !self.plot.is_valid()
            || !self.price_axis_left.is_valid()
            || !self.price_axis_right.is_valid()
            || !self.volume_panel.is_valid()
            || !self.time_axis.is_valid()
            || self.plot.width() < 24.0
            || self.plot.height() < 16.0
            || self.volume_panel.height() < 18.0
            || self.time_axis.height() < 12.0
        {
            return false;
        }

        let within_full = |rect: Rect| {
            rect.left >= self.full.left
                && rect.top >= self.full.top
                && rect.right <= self.full.right
                && rect.bottom <= self.full.bottom
        };

        [
            self.plot,
            self.price_axis_left,
            self.price_axis_right,
            self.volume_panel,
            self.time_axis,
        ]
        .into_iter()
        .all(&within_full)
            && self.price_axis_left.left == self.full.left
            && self.price_axis_left.right == self.plot.left
            && self.price_axis_left.top == self.plot.top
            && self.price_axis_left.bottom == self.plot.bottom
            && self.price_axis_right.left == self.plot.right
            && self.price_axis_right.right == self.full.right
            && self.price_axis_right.top == self.plot.top
            && self.price_axis_right.bottom == self.plot.bottom
            && self.volume_panel.left == self.plot.left
            && self.volume_panel.right == self.plot.right
            && self.volume_panel.top == self.plot.bottom
            && self.time_axis.left == self.plot.left
            && self.time_axis.right == self.plot.right
            && self.time_axis.top == self.volume_panel.bottom
            && self.time_axis.bottom == self.full.bottom
            && self
                .additional_panes
                .iter()
                .all(|pane| pane.rect.is_valid() && within_full(pane.rect))
    }

    pub fn plot_width(&self) -> f64 {
        self.plot.width()
    }

    pub fn plot_height(&self) -> f64 {
        self.plot.height()
    }
}

impl Default for ChartLayout {
    fn default() -> Self {
        Self::empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_computes_valid_rects() {
        let layout = ChartLayout::compute(1920.0, 1080.0);
        assert!(layout.is_valid());
        assert_eq!(layout.full.width(), 1920.0);
        assert_eq!(layout.full.height(), 1080.0);
        assert!(layout.plot.width() > 0.0);
        assert!(layout.plot.height() > 0.0);
        assert!(layout.plot.left >= layout.full.left);
        assert!(layout.plot.right <= layout.full.right);
        assert!(layout.plot.top >= layout.full.top);
        assert!(layout.plot.bottom <= layout.full.bottom);
    }

    #[test]
    fn layout_empty_for_invalid_dimensions() {
        let layout = ChartLayout::compute(0.0, 1080.0);
        assert!(!layout.is_valid());
        assert_eq!(layout.plot.width(), 0.0);
        assert_eq!(layout.plot.height(), 0.0);
    }

    #[test]
    fn layout_negative_dimensions_are_empty() {
        let layout = ChartLayout::compute(-100.0, 1080.0);
        assert!(!layout.is_valid());
    }

    #[test]
    fn layout_non_finite_dimensions_are_empty() {
        let layout = ChartLayout::compute(f64::NAN, 1080.0);
        assert!(!layout.is_valid());
        let layout = ChartLayout::compute(1920.0, f64::INFINITY);
        assert!(!layout.is_valid());
    }

    #[test]
    fn optional_left_price_axis_reserves_independent_layout_space() {
        let without_left = ChartLayout::compute(1200.0, 700.0);
        let with_left = ChartLayout::compute_with_left_price_axis(1200.0, 700.0, true);

        assert!(without_left.is_valid());
        assert!(with_left.is_valid());
        assert!(with_left.price_axis_left.width() >= 56.0);
        assert!(with_left.plot.left > without_left.plot.left);
        assert_eq!(with_left.price_axis_right, without_left.price_axis_right);
        assert!(with_left.plot.width() < without_left.plot.width());
    }

    #[test]
    fn price_scale_is_on_the_right_and_has_readable_width() {
        let layout = ChartLayout::compute(1024.0, 480.0);
        assert!(layout.is_valid());
        assert!(
            layout.plot.left < 20.0,
            "el margen izquierdo debe ser pequeño"
        );
        assert!(
            layout.price_axis_right.width() >= 64.0,
            "la escala derecha debe tener espacio para etiquetas"
        );
        assert!((layout.price_axis_right.right - layout.full.right).abs() < 1.0);
        assert!((layout.price_axis_right.left - layout.plot.right).abs() < 1.0);
    }

    #[test]
    fn compact_windows_reserve_less_width_for_the_price_axis() {
        let compact = ChartLayout::compute(360.0, 600.0);
        let desktop = ChartLayout::compute(800.0, 600.0);

        assert!(compact.is_valid());
        assert!(desktop.is_valid());
        assert_eq!(compact.price_axis_right.width(), 56.0);
        assert_eq!(desktop.price_axis_right.width(), 72.0);
        assert!(compact.plot.width() > 360.0 - 64.0 - 8.0);
    }

    #[test]
    fn volume_and_time_axis_have_separate_non_overlapping_regions() {
        let layout = ChartLayout::compute(1024.0, 480.0);
        assert!(layout.volume_panel.height() > 40.0);
        assert!(layout.time_axis.height() >= 24.0);
        assert!((layout.volume_panel.bottom - layout.time_axis.top).abs() < 1.0);
        assert!((layout.time_axis.bottom - layout.full.bottom).abs() < 1.0);
    }

    #[test]
    fn layout_remains_valid_in_a_small_window() {
        let layout = ChartLayout::compute(360.0, 180.0);
        assert!(layout.is_valid());
        assert!(layout.plot.width() >= 24.0);
        assert!(layout.plot.height() >= 16.0);
    }

    #[test]
    fn layout_regions_remain_aligned_across_responsive_dimensions() {
        let dimensions = [
            (360.0, 180.0),
            (480.0, 900.0),
            (800.0, 600.0),
            (1024.0, 300.0),
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2560.0, 1080.0),
        ];

        for (width, height) in dimensions {
            let layout = ChartLayout::compute(width, height);
            assert!(layout.is_valid(), "layout inválido para {width}x{height}");
            assert!(layout.plot.width() >= 24.0);
            assert!(layout.plot.height() >= 16.0);

            assert!((layout.plot.bottom - layout.volume_panel.top).abs() < 1.0);
            assert!((layout.volume_panel.bottom - layout.time_axis.top).abs() < 1.0);
            assert!((layout.plot.left - layout.volume_panel.left).abs() < 1.0);
            assert!((layout.plot.right - layout.volume_panel.right).abs() < 1.0);
            assert!((layout.time_axis.bottom - height).abs() < 1.0);

            for rect in [
                layout.plot,
                layout.price_axis_left,
                layout.price_axis_right,
                layout.volume_panel,
                layout.time_axis,
            ] {
                assert!(rect.left >= 0.0 && rect.top >= 0.0);
                assert!(rect.right <= width && rect.bottom <= height);
            }
        }
    }

    #[test]
    fn layout_rejects_windows_that_cannot_fit_minimum_regions() {
        let layout = ChartLayout::compute(360.0, 49.0);

        assert!(!layout.is_valid());
        assert_eq!(layout.plot.width(), 0.0);
    }

    #[test]
    fn layout_preserves_minimum_panel_heights_at_small_dimensions() {
        let layout = ChartLayout::compute(360.0, 54.0);

        assert!(layout.is_valid());
        assert!(layout.plot.height() >= 16.0);
        assert!(layout.volume_panel.height() >= 18.0);
        assert!(layout.time_axis.height() >= 12.0);
    }

    #[test]
    fn layout_validity_checks_every_required_region() {
        let mut layout = ChartLayout::compute(800.0, 600.0);
        layout.time_axis = Rect::new(8.0, 590.0, 792.0, 590.0);

        assert!(!layout.is_valid());
    }

    #[test]
    fn layout_validity_rejects_regions_outside_full_bounds() {
        let mut layout = ChartLayout::compute(800.0, 600.0);
        layout.price_axis_right.right += 1.0;

        assert!(!layout.is_valid());
    }

    #[test]
    fn layout_empty_default() {
        let layout = ChartLayout::default();
        assert!(!layout.is_valid());
        assert_eq!(layout.plot.width(), 0.0);
    }
}
