use super::HitResult;
use super::HitTestContext;

pub trait HitTestable {
    fn hit_test(&self, ctx: &HitTestContext) -> Option<HitResult>;
}
