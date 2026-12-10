//! What a Hole feature leaves in the regeneration state: hole positions and
//! the data for drawing callouts.

use super::place::HoleSite;
use crate::ids::{BodyId, FeatureId};
use cad_mech::hole::{hole_callout, hole_callout_lines, CalloutDepth, CalloutInput, HoleDims};

#[derive(Clone, Debug, PartialEq)]
pub struct HoleRecord {
    pub feature: FeatureId,
    /// Body each hole was cut into (aligned with `sites`; None = no body found).
    pub bodies: Vec<Option<BodyId>>,
    pub sites: Vec<HoleSite>,
    pub dims: HoleDims,
    pub depth: CalloutDepth,
    /// Thread length of tapped holes (None = full depth / through).
    pub tap_depth: Option<f64>,
}

impl HoleRecord {
    fn input(&self, symbols: bool) -> CalloutInput<'_> {
        CalloutInput { count: self.sites.len(), dims: &self.dims, depth: self.depth, tap_depth: self.tap_depth, symbols }
    }
    /// One-line callout, e.g. "4X ⌀6.6 THRU, ⌴ ⌀11 ↧ 6.5" (`symbols` =
    /// false gives "4X Ø6.6 THRU, CBORE Ø11 DEEP 6.5").
    pub fn callout(&self, symbols: bool) -> String {
        hole_callout(&self.input(symbols))
    }
    /// Callout split into lines (drill, counterbore/countersink, thread).
    pub fn callout_lines(&self, symbols: bool) -> Vec<String> {
        hole_callout_lines(&self.input(symbols))
    }
}
