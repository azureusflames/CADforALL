//! Alignment dowel positions on a cut: points inside the section with enough
//! material around a hole, spread apart (two per island when there is room).

use cad_core::{DVec2, DVec3, Plane};
use cad_mesh::Mesh;

fn inside(loops: &[Vec<DVec2>], p: DVec2) -> bool {
    let mut c = false;
    for l in loops {
        for i in 0..l.len() {
            let (a, b) = (l[i], l[(i + 1) % l.len()]);
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                c = !c;
            }
        }
    }
    c
}

fn seg_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-300)).clamp(0.0, 1.0);
    (a + ab * t).distance(p)
}

fn clearance(loops: &[Vec<DVec2>], p: DVec2) -> f64 {
    loops.iter().flat_map(|l| (0..l.len()).map(move |i| seg_dist(p, l[i], l[(i + 1) % l.len()]))).fold(f64::MAX, f64::min)
}

fn signed_area(l: &[DVec2]) -> f64 {
    (0..l.len()).map(|i| cad_core::cross2(l[i], l[(i + 1) % l.len()])).sum::<f64>() * 0.5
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
    let step = ((hi - lo).max_element() / 48.0).max(need * 0.25);
    // candidates grouped by the outer loop (island) containing them
    let outers: Vec<usize> = (0..loops.len()).filter(|&i| signed_area(&loops[i]) > 0.0).collect();
    let mut groups: Vec<Vec<(DVec2, f64)>> = vec![Vec::new(); outers.len()];
    let mut y = lo.y + step * 0.5;
    while y < hi.y {
        let mut x = lo.x + step * 0.5;
        while x < hi.x {
            let p = DVec2::new(x, y);
            if inside(&loops, p) {
                let c = clearance(&loops, p);
                if c >= need {
                    // smallest outer loop that contains p
                    let owner = outers
                        .iter()
                        .enumerate()
                        .filter(|(_, o)| inside(std::slice::from_ref(&loops[**o]), p))
                        .min_by(|a, b| signed_area(&loops[*a.1]).total_cmp(&signed_area(&loops[*b.1])))
                        .map(|(k, _)| k);
                    if let Some(k) = owner {
                        groups[k].push((p, c));
                    }
                }
            }
            x += step;
        }
        y += step;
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
