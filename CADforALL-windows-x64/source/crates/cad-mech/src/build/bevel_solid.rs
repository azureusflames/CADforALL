//! Bevel gear solid with proper back and front cones.
//!
//! The back-face section (Tredgold projection of the virtual spur tooth)
//! is lifted onto the back cone — the cone through the pitch circle whose
//! generatrix is perpendicular to the pitch cone — between the root and
//! the tip; inside the root the back face is a flat disc (seam circle just
//! inside the root). Every tooth point then moves along its line toward
//! the pitch-cone apex, so the toe end is the scaled back cone. Spiral
//! bevels additionally rotate the section by θ(l) = (tan β / sin δ) ln(l / L)
//! (a logarithmic spiral of constant spiral angle β on the pitch cone).
//! The bore (holes) stays a straight cylinder.

use super::sample::{curve_points, sample, Tol};
use super::stack::{attach_surfaces, grid_surface, last_of, side_surface, Motion, Stack};
use crate::error::{invalid, MResult};
use crate::gear::{bevel, source, GearSpec};
use cad_core::{Axis, DVec2, DVec3, FaceTag, Plane, Role};
use cad_geom::{Curve2, Region2, Surface};
use cad_kernel::tess::{triangulate_polygon, ShellBuilder};
use cad_kernel::Solid;
use std::collections::HashMap;
use std::f64::consts::FRAC_PI_2;

pub fn bevel_solid(feature: u64, s: &GearSpec, region: &Region2, tol: Tol) -> MResult<Solid> {
    let delta = bevel::pitch_cone_angle(s);
    let r = s.module * s.teeth as f64 / 2.0;
    let big_l = bevel::cone_distance(s);
    let apex = DVec3::new(0.0, 0.0, bevel::apex_height(s));
    let s1 = s.face_width / big_l;
    if s1 >= 0.8 {
        return invalid("bevel face width too large for the cone (keep it below 80% of the cone distance)");
    }
    let loops = sample(region, tol)?;
    let outer = &loops[0];
    let r_min = outer.points.iter().map(|p| p.length()).fold(f64::INFINITY, f64::min);
    let r_seam = r_min * 0.985;
    let hole_ext = loops[1..].iter().flat_map(|l| l.points.iter()).map(|p| p.length()).fold(0.0, f64::max);
    if hole_ext >= r_seam * (1.0 - s1) * 0.98 {
        return invalid("bore does not fit inside the toe (small end) of the bevel gear");
    }
    let tan_d = delta.tan();
    let z_back = |rr: f64| (rr.max(r_min) - r) * tan_d;
    let z_flat = z_back(0.0);
    let spiral = s.hand.sign() * s.spiral_angle.tan() / delta.sin();
    let theta = |t: f64| spiral * (1.0 - t).ln();
    let n = if spiral == 0.0 { 1 } else { ((theta(s1).abs() / super::gear_solid::twist_step(r, 0.02)).ceil() as usize).clamp(2, 4000) };
    let stations: Vec<f64> = (0..=n).map(|i| s1 * i as f64 / n as f64).collect();
    let place = |p: DVec2, z0: f64, t: f64| -> DVec3 {
        let back = DVec3::new(p.x, p.y, z0);
        let q = apex + (back - apex) * (1.0 - t);
        let (sn, cs) = theta(t).sin_cos();
        DVec3::new(cs * q.x - sn * q.y, sn * q.x + cs * q.y, q.z)
    };
    let size = 2.0 * r + s.face_width;
    let mut b = ShellBuilder::new(size * 1e-10);
    let tooth: Vec<Vec<u32>> =
        stations.iter().map(|&t| outer.points.iter().map(|p| b.vertex(place(*p, z_back(p.length()), t))).collect()).collect();
    let seam_pts = curve_points(&Curve2::Circle { center: DVec2::ZERO, radius: r_seam }, tol);
    let seam_pts = &seam_pts[..seam_pts.len() - 1];
    let ends = [0.0, s1];
    let seam: Vec<Vec<u32>> = ends.iter().map(|&t| seam_pts.iter().map(|p| b.vertex(place(*p, z_flat, t))).collect()).collect();
    let z_front_flat = apex.z + (z_flat - apex.z) * (1.0 - s1);
    let holes: Vec<Vec<Vec<u32>>> = loops[1..]
        .iter()
        .map(|l| [z_flat, z_front_flat].iter().map(|&z| l.points.iter().map(|p| b.vertex(DVec3::new(p.x, p.y, z))).collect()).collect())
        .collect();
    let xy = |b: &ShellBuilder, ids: &[u32]| ids.iter().map(|v| b.position(*v).truncate()).collect::<Vec<DVec2>>();
    // Cones and discs at both ends.
    let half = FRAC_PI_2 - delta;
    for (k, front) in [(0usize, false), (1usize, true)] {
        let st = if front { stations.len() - 1 } else { 0 };
        let t = ends[k];
        let band_surf = Surface::Cone { axis: Axis::new(DVec3::new(0.0, 0.0, apex.z * t), DVec3::Z), ref_dir: DVec3::X, radius: r * (1.0 - t), half_angle: half };
        let band = b.add_face(FaceTag::new(feature, Role::Side, if front { source::FRONT_CONE } else { source::BACK_CONE }, 0), band_surf);
        let polys = vec![xy(&b, &tooth[st]), xy(&b, &seam[k])];
        let flat: Vec<u32> = tooth[st].iter().chain(&seam[k]).copied().collect();
        tris(&mut b, &triangulate_polygon(&polys), &flat, band, front);
        let zf = if front { z_front_flat } else { z_flat };
        let pl = Plane::new(DVec3::new(0.0, 0.0, zf), if front { DVec3::Z } else { DVec3::NEG_Z }, DVec3::X);
        let disc = b.add_face(FaceTag::new(feature, if front { Role::EndCap } else { Role::StartCap }, 0, 0), Surface::Plane(pl));
        let mut polys = vec![xy(&b, &seam[k])];
        let mut flat: Vec<u32> = seam[k].clone();
        for h in &holes {
            polys.push(xy(&b, &h[k]));
            flat.extend(&h[k]);
        }
        tris(&mut b, &triangulate_polygon(&polys), &flat, disc, front);
    }
    // Tooth sides (lines to the apex, or spirals) and bore walls.
    let mut deferred = HashMap::new();
    let none = |_: f64| 0.0;
    let fixed = Stack { feature, stations: vec![0.0, 1.0], motion: Motion::Twist(&none), moving: vec![] };
    for (li, l) in loops.iter().enumerate() {
        let ids: &Vec<Vec<u32>> = if li == 0 { &tooth } else { &holes[li - 1] };
        let np = l.points.len();
        let mut face_of: HashMap<usize, u32> = HashMap::new();
        for i in 0..np {
            let si = l.edge_segment[i];
            let f = match face_of.get(&si) {
                Some(f) => *f,
                None => {
                    let (src, sub, curve) = &l.segments[si];
                    let tag = FaceTag::new(feature, Role::Side, *src, *sub);
                    let exact = if li == 0 { None } else { side_surface(&fixed, curve, false) };
                    let surf = exact.unwrap_or_else(|| {
                        let cols: Vec<usize> = (0..np).filter(|&k| l.edge_segment[k] == si).chain([(last_of(l, si) + 1) % np]).collect();
                        deferred.insert(tag, grid_surface(&b, ids, &cols));
                        Surface::Faceted
                    });
                    let f = b.add_face(tag, surf);
                    face_of.insert(si, f);
                    f
                }
            };
            let j = (i + 1) % np;
            for k in 0..ids.len() - 1 {
                b.quad(ids[k][i], ids[k][j], ids[k + 1][j], ids[k + 1][i], f);
            }
        }
    }
    let mut sol = b.finish()?;
    sol.exact = false;
    attach_surfaces(&mut sol, &deferred);
    Ok(sol)
}

fn tris(b: &mut ShellBuilder, t: &[[usize; 3]], flat: &[u32], face: u32, front: bool) {
    for x in t {
        let (p, q, w) = (flat[x[0]], flat[x[1]], flat[x[2]]);
        if front { b.tri(p, q, w, face) } else { b.tri(p, w, q, face) }
    }
}
