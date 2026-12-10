//! Finding the two lines meeting at a corner point.

use crate::error::{SketchError, SketchResult};
use crate::model::{Geometry, Sketch};

/// Two lines meeting at a corner: `(line, end point id used by that line, other end id)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner {
    pub line_a: u64,
    pub end_a: u64,
    pub far_a: u64,
    pub line_b: u64,
    pub end_b: u64,
    pub far_b: u64,
}

/// Find exactly two lines ending at `point` (directly or through coincidence).
pub fn find_corner(sk: &Sketch, point: u64) -> SketchResult<Corner> {
    let lines: Vec<(u64, u64, u64)> = sk
        .curves_at_point(point)
        .into_iter()
        .filter_map(|(c, p)| match sk.geometry(c) {
            Some(Geometry::Line { p1, p2 }) => Some((c, p, if *p1 == p { *p2 } else { *p1 })),
            _ => None,
        })
        .collect();
    if lines.len() != 2 {
        return Err(SketchError::Unsupported(format!("corner needs exactly two lines, found {}", lines.len())));
    }
    Ok(Corner {
        line_a: lines[0].0,
        end_a: lines[0].1,
        far_a: lines[0].2,
        line_b: lines[1].0,
        end_b: lines[1].1,
        far_b: lines[1].2,
    })
}
