//! Model edges projected onto the sketch plane (snapping / "Use" tool).

use crate::backend::model::tess_cache::TessCache;
use cad_core::Plane;
use cad_geom::Curve2;
use cad_kernel::EdgeKind;
use cad_model::regen::RegenState;

/// Straight and circular edges of all bodies, projected onto `plane`.
/// Circles are kept only when their axis is normal to the plane.
pub fn projected_edges(state: &RegenState, plane: &Plane, cache: &TessCache) -> Vec<(u64, Curve2)> {
    let mut out = Vec::new();
    for b in &state.bodies {
        let n_edges = cache.peek(&b.solid).map(|m| m.edges.len()).unwrap_or(b.solid.edges.len());
        for (i, e) in b.solid.edges.iter().enumerate().take(n_edges) {
            let Some(info) = cad_kernel::edge_info(&b.solid, e.tag) else { continue };
            let id = (b.id.0 << 20) | i as u64;
            let c = match info.kind {
                EdgeKind::Line { a, b } => {
                    let (a, b) = (plane.to_local(a), plane.to_local(b));
                    if (a - b).length() < 1e-9 {
                        continue;
                    }
                    Curve2::Line { a, b }
                }
                EdgeKind::Circle { center, axis, radius } if axis.normalize_or_zero().cross(plane.normal).length() < 1e-6 => {
                    let c = plane.to_local(center);
                    if (info.start - info.end).length() < 1e-9 {
                        Curve2::Circle { center: c, radius }
                    } else {
                        let (s, t) = (plane.to_local(info.start) - c, plane.to_local(info.end) - c);
                        let ccw = axis.dot(plane.normal) > 0.0;
                        Curve2::Arc { center: c, radius, start_angle: s.y.atan2(s.x), end_angle: t.y.atan2(t.x), ccw }
                    }
                }
                _ => continue,
            };
            out.push((id, c));
        }
    }
    out
}
