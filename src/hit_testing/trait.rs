//! Hit-test object and result contracts.

use super::HitResult;
use super::HitTestContext;

/// Contract implemented by objects that can resolve pointer hits.
pub trait HitTestable {
    /// Returns a hit when the pointer context intersects this object.
    fn hit_test(&self, ctx: &HitTestContext) -> Option<HitResult>;
}
