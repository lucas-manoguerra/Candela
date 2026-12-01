//! Hit-test object and result contracts.

use super::HitResult;
use super::{HitTestContext, PaneHitTestContext};

/// Contract implemented by objects that can resolve pointer hits.
pub trait HitTestable {
    /// Returns a hit when the pointer context intersects this object.
    fn hit_test(&self, ctx: &HitTestContext) -> Option<HitResult>;

    /// Returns a hit when the pointer intersects this object inside a selected pane.
    ///
    /// The default implementation preserves existing screen-space hit testers. Implementations
    /// that need pane-local data coordinates can override this method and use
    /// [`PaneHitTestContext::cursor_to_data`].
    fn hit_test_in_pane(&self, ctx: &PaneHitTestContext<'_>) -> Option<HitResult> {
        if !ctx.is_inside_plot() {
            return None;
        }
        self.hit_test(ctx.hit_test_context())
    }
}
