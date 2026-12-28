//! "Stacked" extrusion: a planar region extruded along +Z through a list of
//! stations, with selected loops transformed per station.
//!
//! Quads join corresponding sample points of consecutive stations, so a
//! rotating loop sweeps helices (helical gears, worms, threads), a scaled
//! loop sweeps lines through an apex (bevel gears) and a radially clamped
//! loop follows a torus or cone (worm-wheel throat, thread chamfers). Caps
//! are planar CDTs of the first/last station. Side faces get
//! `Role::Side{index: segment source, sub: occurrence}`, caps
//! `StartCap/EndCap{index: 0}`.

use crate::error::{invalid, MResult};
use cad_core::{Axis, DVec2, DVec3, FaceTag, Plane, Role};
use super::sample::{sample, Sampled, Tol};
use cad_geom::{Curve2, NurbsSurface, Region2, Surface};
use cad_kernel::tess::{triangulate_polygon, ShellBuilder};
use cad_kernel::Solid;
use std::collections::HashMap;

/// How the moving loops change from station to station.
pub enum Motion<'a> {
    /// Pure rotation about the origin by `angle(z)` (keeps origin-centred
    /// arcs on exact cylinders).
    Twist(&'a dyn Fn(f64) -> f64),
    /// Arbitrary point map `(z, p) -> p'` (must keep the loop simple).
    Map(&'a dyn Fn(f64, DVec2) -> DVec2),
}

pub struct Stack<'a> {
    pub feature: u64,
    /// Station heights, strictly ascending (at least 2).
    pub stations: Vec<f64>,
    pub motion: Motion<'a>,
    /// Per loop (outer first, then holes): does it move?
    pub moving: Vec<bool>,
}

impl Stack<'_> {
    fn apply(&self, z: f64, p: DVec2, moving: bool) -> DVec2 {
        if !moving {
            return p;
        }
        match &self.motion {
            Motion::Twist(f) => {
                let (s, c) = f(z).sin_cos();
                DVec2::new(c * p.x - s * p.y, s * p.x + c * p.y)
            }
            Motion::Map(f) => f(z, p),
        }
    }
}

/// Build the stacked solid of one region.
pub fn stack_solid(st: &Stack, region: &Region2, tol: Tol) -> MResult<Solid> {
    let ns = st.stations.len();
    if ns < 2 || st.stations.windows(2).any(|w| w[1] - w[0] <= 1e-12) {
        return invalid("stack stations must ascend");
    }
    let loops = sample(region, tol)?;
    let size = region_size(region).max(st.stations[ns - 1] - st.stations[0]);
    let mut b = ShellBuilder::new(size * 1e-10);
    // Vertex ids [loop][station][point].
    let mut ids: Vec<Vec<Vec<u32>>> = Vec::new();
    for (li, l) in loops.iter().enumerate() {
        let mv = st.moving.get(li).copied().unwrap_or(false);
        // Fixed loops only need the two end stations (straight walls).
        let zs: Vec<f64> = if mv { st.stations.clone() } else { vec![st.stations[0], st.stations[ns - 1]] };
        let per: Vec<Vec<u32>> = zs
            .iter()
            .map(|&z| {
                l.points
                    .iter()
                    .map(|p| {
                        let q = st.apply(z, *p, mv);
                        b.vertex(DVec3::new(q.x, q.y, z))
                    })
                    .collect()
            })
            .collect();
        ids.push(per);
    }
    // Caps.
    for (k, end) in [(0usize, false), (ns - 1, true)] {
        let at = |l: &Vec<Vec<u32>>| if end { l.len() - 1 } else { 0 };
        let polys: Vec<Vec<DVec2>> = ids.iter().map(|l| l[at(l)].iter().map(|v| b.position(*v).truncate()).collect()).collect();
        let flat: Vec<u32> = ids.iter().flat_map(|l| l[at(l)].iter().copied()).collect();
        add_planar_cap(&mut b, st.feature, st.stations[k], end, &polys, &flat);
    }
    // Sides. Fitted (NURBS) surfaces are attached after assembly so the
    // kernel's orientation vote does not project dozens of points onto each.
    let mut deferred: HashMap<FaceTag, Surface> = HashMap::new();
    let mut exact = true;
    for (li, l) in loops.iter().enumerate() {
        let mv = st.moving.get(li).copied().unwrap_or(false);
        add_loop_sides(&mut b, st, l, &ids[li], mv, true, &mut deferred, &mut exact);
    }
    let mut s = b.finish()?;
    // Exact = every face is a plane / cylinder / full-resolution grid, so
    // the STEP writer can export it as an advanced B-rep.
    s.exact = exact;
    attach_surfaces(&mut s, &deferred);
    Ok(s)
}

/// Triangulate and emit a planar Z-cap (`end == true` -> `+Z` EndCap, else `-Z` StartCap).
pub(crate) fn add_planar_cap(b: &mut ShellBuilder, feature: u64, z: f64, end: bool, polys: &[Vec<DVec2>], flat: &[u32]) {
    let pl = Plane::new(DVec3::new(0.0, 0.0, z), if end { DVec3::Z } else { DVec3::NEG_Z }, DVec3::X);
    let role = if end { Role::EndCap } else { Role::StartCap };
    let f = b.add_face(FaceTag::new(feature, role, 0, 0), Surface::Plane(pl));
    for t in triangulate_polygon(polys) {
        let (x, y, w) = (flat[t[0]], flat[t[1]], flat[t[2]]);
        if end {
            b.tri(x, y, w, f);
        } else {
            b.tri(x, w, y, f);
        }
    }
}

/// Emit side-wall quads and analytic/deferred-NURBS surfaces for one sampled loop.
#[allow(clippy::too_many_arguments)]
pub(crate) fn add_loop_sides(
    b: &mut ShellBuilder,
    st: &Stack,
    l: &Sampled,
    loop_ids: &[Vec<u32>],
    moving: bool,
    allow_analytic: bool,
    deferred: &mut HashMap<FaceTag, Surface>,
    exact: &mut bool,
) {
    let np = l.points.len();
    let mut face_of: HashMap<usize, u32> = HashMap::new();
    for i in 0..np {
        let si = l.edge_segment[i];
        let f = match face_of.get(&si) {
            Some(f) => *f,
            None => {
                let (source, sub, curve) = &l.segments[si];
                let tag = FaceTag::new(st.feature, Role::Side, *source, *sub);
                let analytic = if allow_analytic { side_surface(st, curve, moving) } else { None };
                let surf = analytic.unwrap_or_else(|| {
                    let cols: Vec<usize> = (0..np).filter(|&k| l.edge_segment[k] == si).chain([(last_of(l, si) + 1) % np]).collect();
                    *exact &= !grid_subsampled(loop_ids.len(), cols.len());
                    deferred.insert(tag, grid_surface(b, loop_ids, &cols));
                    Surface::Faceted
                });
                let f = b.add_face(tag, surf);
                face_of.insert(si, f);
                f
            }
        };
        let j = (i + 1) % np;
        for k in 0..loop_ids.len() - 1 {
            b.quad(loop_ids[k][i], loop_ids[k][j], loop_ids[k + 1][j], loop_ids[k + 1][i], f);
        }
    }
}

/// Give faces their fitted surface and orientation flag (one projection
/// per face, at the centroid of its middle triangle).
pub(crate) fn attach_surfaces(s: &mut Solid, deferred: &HashMap<FaceTag, Surface>) {
    let mut tri_of: HashMap<usize, usize> = HashMap::new();
    let mut count: HashMap<usize, usize> = HashMap::new();
    for (i, &f) in s.mesh.face_ids.iter().enumerate() {
        let c = count.entry(f as usize).or_insert(0);
        *c += 1;
        if (*c).is_power_of_two() {
            tri_of.insert(f as usize, i);
        }
    }
    for (fi, face) in s.faces.iter_mut().enumerate() {
        let Some(surf) = deferred.get(&face.tag) else { continue };
        face.surface = surf.clone();
        if let Some(&t) = tri_of.get(&fi) {
            let [a, b, c] = s.mesh.triangle(t);
            let n = (b - a).cross(c - a);
            face.reversed = surf.normal_at_point((a + b + c) / 3.0).is_some_and(|sn| sn.dot(n) < 0.0);
        }
    }
}

pub(crate) fn last_of(l: &Sampled, si: usize) -> usize {
    (0..l.points.len()).rev().find(|&k| l.edge_segment[k] == si).unwrap_or(0)
}

/// Exact surface when the motion keeps it (fixed loops; origin-centred arcs
/// under pure rotation).
pub(crate) fn side_surface(st: &Stack, c: &Curve2, moving: bool) -> Option<Surface> {
    let twist = matches!(st.motion, Motion::Twist(_));
    match c {
        // Moving arcs stay exact cylinders only when the side would need a
        // sub-sampled grid anyway (long threads / worms); otherwise a full
        // bilinear grid keeps every edge on its faces for exact STEP export.
        Curve2::Arc { center, radius, .. } | Curve2::Circle { center, radius }
            if !moving || (twist && center.length() < 1e-12 && st.stations.len() > GRID_ROWS) =>
        {
            Some(Surface::Cylinder { axis: Axis::new(DVec3::new(center.x, center.y, 0.0), DVec3::Z), ref_dir: DVec3::X, radius: *radius })
        }
        Curve2::Line { a, b } if !moving => {
            let (a3, b3) = (DVec3::new(a.x, a.y, 0.0), DVec3::new(b.x, b.y, 0.0));
            Some(Surface::Plane(Plane::new(a3, (b3 - a3).cross(DVec3::Z), b3 - a3)))
        }
        _ => None,
    }
}

/// Largest grids attached without sub-sampling.
pub(crate) const GRID_ROWS: usize = 64;
const GRID_COLS: usize = 96;

/// True if a grid of this size would be sub-sampled (its surface then only
/// approximates the mesh, so the solid cannot be exported exactly).
pub(crate) fn grid_subsampled(rows: usize, cols: usize) -> bool {
    rows > GRID_ROWS || cols > GRID_COLS
}

/// Bilinear NURBS through a (sub-sampled) grid of the face's vertices.
pub(crate) fn grid_surface(b: &ShellBuilder, ids: &[Vec<u32>], cols: &[usize]) -> Surface {
    let rows = pick(ids.len(), GRID_ROWS);
    let cs = pick(cols.len(), GRID_COLS);
    let grid: Vec<Vec<DVec3>> = rows.iter().map(|&k| cs.iter().map(|&c| b.position(ids[k][cols[c]])).collect()).collect();
    Surface::Nurbs(NurbsSurface::from_grid_bilinear(&grid))
}

/// Up to `max` indices spread over 0..n, always including both ends.
fn pick(n: usize, max: usize) -> Vec<usize> {
    if n <= max {
        return (0..n).collect();
    }
    (0..max).map(|i| (i * (n - 1)) / (max - 1)).collect()
}

fn region_size(r: &Region2) -> f64 {
    let mut lo = DVec2::splat(f64::INFINITY);
    let mut hi = DVec2::splat(f64::NEG_INFINITY);
    for l in std::iter::once(&r.outer).chain(&r.holes) {
        for s in &l.segments {
            for i in 0..=8 {
                let p = s.curve.point_at(i as f64 / 8.0);
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
    }
    (hi - lo).length()
}
