//! Alignment dowel positions on a cut: points inside the section with enough
//! material around a hole, spread apart (two per island when there is room).

use cad_core::{point_in_loops_even_odd, point_in_poly, point_segment_distance_2d, polygon_signed_area_2d as signed_area, DVec2, DVec3, Plane};
use cad_mesh::Mesh;

fn inside(loops: &[Vec<DVec2>], p: DVec2) -> bool {
    point_in_loops_even_odd(p, loops)
}

fn clearance(loops: &[Vec<DVec2>], p: DVec2) -> f64 {
    loops.iter().flat_map(|l| (0..l.len()).map(move |i| point_segment_distance_2d(p, l[i], l[(i + 1) % l.len()]))).fold(f64::MAX, f64::min)
}

/// Dowel centres (world, on `plane`) for the section of `mesh`: each needs
/// `hole_radius + wall` of material around it; up to `per_island` per
/// separate piece of the cut.
pub fn dowel_positions(mesh: &Mesh, plane: &Plane, hole_radius: f64, wall: f64, per_island: usize) -> Vec<DVec3> {
    let loops: Vec<Vec<DVec2>> = cad_mesh::section::section(mesh, plane)
        .into_iter()
        .filter(|s| s.closed && s.points.len() >= 3)
        .map(|s| s.to_2d(plane))
        .collect();
    if loops.is_empty() || per_island == 0 {
        return Vec::new();
    }
    let need = hole_radius + wall;
    let (mut lo, mut hi) = (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN));
    for p in loops.iter().flatten() {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let span = hi - lo;
    let axis_step = |len: f64| -> f64 { (len / 48.0).min(need * 0.5).max(len / 256.0).max(need * 0.15).max(1e-3) };
    let (step_x, step_y) = (axis_step(span.x), axis_step(span.y));
    // candidates grouped by the outer loop (island) containing them
    let outers: Vec<usize> = (0..loops.len()).filter(|&i| signed_area(&loops[i]) > 0.0).collect();
    let mut groups: Vec<Vec<(DVec2, f64)>> = vec![Vec::new(); outers.len()];
    let mut y = lo.y + step_y * 0.5;
    while y < hi.y {
        let mut x = lo.x + step_x * 0.5;
        while x < hi.x {
            let p = DVec2::new(x, y);
            if inside(&loops, p) {
                let c = clearance(&loops, p);
                if c >= need {
                    // smallest outer loop that contains p
                    let owner = outers
                        .iter()
                        .enumerate()
                        .filter(|(_, o)| point_in_poly(p, &loops[**o]))
                        .min_by(|a, b| signed_area(&loops[*a.1]).total_cmp(&signed_area(&loops[*b.1])))
                        .map(|(k, _)| k);
                    if let Some(k) = owner {
                        groups[k].push((p, c));
                    }
                }
            }
            x += step_x;
        }
        y += step_y;
    }
    let mut out = Vec::new();
    for g in groups.iter().filter(|g| !g.is_empty()) {
        let centroid = g.iter().map(|c| c.0).sum::<DVec2>() / g.len() as f64;
        let best = |from: DVec2| g.iter().copied().max_by(|a, b| a.0.distance(from).total_cmp(&b.0.distance(from))).unwrap();
        let p1 = best(centroid);
        let p2 = best(p1.0);
        if per_island >= 2 && p1.0.distance(p2.0) >= 4.0 * need {
            out.push(plane.to_world(p1.0));
            out.push(plane.to_world(p2.0));
        } else {
            let c = g.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            out.push(plane.to_world(c.0));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::DVec3;

    #[test]
    fn dowel_positions_finds_narrow_high_aspect_strip() {
        // 240 mm x 8 mm strip on XY plane; 3 mm dowel with 1.5 mm margin needs 3.0 mm wall distance (max available = 4.0 mm).
        let mut m = Mesh::default();
        let (x0, x1, y0, y1, z0, z1) = (0.0, 240.0, 0.0, 8.0, -10.0, 10.0);
        m.positions = vec![
            DVec3::new(x0, y0, z0), DVec3::new(x1, y0, z0), DVec3::new(x1, y1, z0), DVec3::new(x0, y1, z0),
            DVec3::new(x0, y0, z1), DVec3::new(x1, y0, z1), DVec3::new(x1, y1, z1), DVec3::new(x0, y1, z1),
        ];
        m.triangles = vec![
            [0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7],
            [0, 1, 5], [0, 5, 4], [2, 3, 7], [2, 7, 6],
            [1, 2, 6], [1, 6, 5], [3, 0, 4], [3, 4, 7],
        ];
        m.face_ids = vec![0; 12];
        let pts = dowel_positions(&m, &Plane::XY, 1.5, 1.5, 2);
        assert_eq!(pts.len(), 2, "expected 2 dowels on narrow strip, got {pts:?}");
    }
}
