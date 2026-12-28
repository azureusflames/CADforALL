//! Chamfer a corner between two lines.

use super::corner::find_corner;
use super::fillet::{corner_frame, detach_corner};
use crate::error::{SketchError, SketchResult};
use crate::model::Sketch;

/// Cut the corner at `point` with a line at distances `d1` (first line) and `d2`
/// (second line) from the corner. Returns the chamfer line id.
pub fn chamfer(sk: &mut Sketch, point: u64, d1: f64, d2: f64) -> SketchResult<u64> {
    let c = find_corner(sk, point)?;
    let (p, ua, ub, la, lb) = corner_frame(sk, &c)?;
    if !d1.is_finite() || !d2.is_finite() || d1 <= 0.0 || d2 <= 0.0 || d1 >= la || d2 >= lb {
        return Err(SketchError::Degenerate("chamfer distance out of range".into()));
    }
    let pb = detach_corner(sk, &c);
    sk.set_point_pos(c.end_a, p + ua * d1);
    sk.set_point_pos(pb, p + ub * d2);
    Ok(sk.add_line_between(c.end_a, pb))
}
