//! Sweep fillet / chamfer sections along a chain into a tool piece: a
//! closed solid, or open at chain ends where a corner piece continues it.

use super::section::{section, Profile};
use super::station::Chain;
use crate::error::{KResult, KernelError};
use crate::solid::{FaceDef, Solid};
use cad_core::{Axis, DVec3, FaceTag, Plane, Role};
use cad_geom::{Curve3, NurbsSurface, Surface};
use cad_mesh::Mesh;
use std::f64::consts::PI;

pub struct ToolSpec {
    pub feature: u64,
    pub role: Role,
    /// Section profile per station.
    pub profiles: Vec<Profile>,
    /// Extension length before the first / after the last station (open chains).
    pub ext: (f64, f64),
    /// Leave the start / end cap out (a corner piece closes the tool there).
    pub open: [bool; 2],
    /// Arc segments of rounded sections.
    pub segs: usize,
    /// Push-out distance of the section's outer points.
    pub delta: f64,
}

/// A tool piece: faces and a mesh (closed unless `open` ends were requested).
pub struct ToolPiece {
    pub defs: Vec<FaceDef>,
    pub mesh: Mesh,
    /// Section points and rolling-ball centre at the first / last station.
    pub end_sections: [(Vec<DVec3>, DVec3); 2],
}

/// Arc segment count for a rounded section of radius `r` over the opening `angle`.
pub fn arc_segments(size: f64, r: f64, angle: f64) -> usize {
    crate::tess::TessParams::for_size(size).arc_segments(r, PI - angle).max(2)
}

type SampledChain = (Vec<Vec<DVec3>>, Vec<DVec3>, Vec<usize>, [(Vec<DVec3>, DVec3); 2]);

fn sample_chain_sections(chain: &Chain, spec: &ToolSpec) -> KResult<SampledChain> {
    let mut secs: Vec<Vec<DVec3>> = Vec::with_capacity(chain.stations.len() + 2);
    let mut centers: Vec<DVec3> = Vec::with_capacity(chain.stations.len() + 2);
    let mut owners: Vec<usize> = Vec::with_capacity(chain.stations.len() + 2);
    for (i, st) in chain.stations.iter().enumerate() {
        if st.angle() > PI - 1e-3 || st.angle() < 1e-3 {
            return Err(KernelError::Failed("edge between tangent faces cannot be filleted".into()));
        }
        let (p, c) = section(st, spec.profiles[i], spec.segs, spec.delta);
        secs.push(p);
        centers.push(c);
        owners.push(st.edge);
    }
    let end_sections = [(secs[0].clone(), centers[0]), (secs[secs.len() - 1].clone(), centers[centers.len() - 1])];
    if !chain.closed {
        let (first, last) = (chain.stations[0], *chain.stations.last().unwrap());
        if spec.ext.0 > 0.0 {
            let sh = -first.d * spec.ext.0;
            secs.insert(0, secs[0].iter().map(|p| *p + sh).collect());
            centers.insert(0, centers[0] + sh);
            owners.insert(0, first.edge);
        }
        if spec.ext.1 > 0.0 {
            let sh = last.d * spec.ext.1;
            let l = secs.len() - 1;
            secs.push(secs[l].iter().map(|p| *p + sh).collect());
            centers.push(centers[l] + sh);
            owners.push(last.edge);
        }
    }
    if secs.len() < 2 {
        return Err(KernelError::Failed("edge too short".into()));
    }
    Ok((secs, centers, owners, end_sections))
}

fn tool_face_defs(s: &Solid, chain: &Chain, spec: &ToolSpec, secs: &[Vec<DVec3>], centers: &[DVec3], owners: &[usize]) -> (Vec<FaceDef>, u32) {
    let constant = spec.profiles.iter().all(|p| *p == spec.profiles[0]);
    let chain_id = s.edges[chain.edges[0]].tag.hash64();
    let mut defs: Vec<FaceDef> = chain
        .edges
        .iter()
        .map(|&e| {
            let surf = if constant { new_surface(s, e, secs, centers, owners, spec.profiles[0]) } else { grid_surface(e, secs, owners) };
            FaceDef::new(FaceTag::new(spec.feature, spec.role, s.edges[e].tag.hash64(), 0), surf)
        })
        .collect();
    let aux0 = defs.len() as u32;
    for sub in 1..=4 {
        defs.push(FaceDef::new(FaceTag::new(spec.feature, spec.role, chain_id, 1000 + sub), Surface::Faceted));
    }
    let (ns, q) = (secs.len(), secs[0].len());
    for (sub, k) in [(5u32, 0usize), (6, ns - 1)] {
        let n = (secs[k][2] - secs[k][0]).cross(secs[k][q - 1] - secs[k][0]);
        let surf = Surface::Plane(Plane::from_normal(secs[k][0], n.normalize_or(DVec3::Z)));
        defs.push(FaceDef::new(FaceTag::new(spec.feature, spec.role, chain_id, 1000 + sub), surf));
    }
    (defs, aux0)
}

fn tessellate_tool_mesh(chain: &Chain, secs: &[Vec<DVec3>], owners: &[usize], aux0: u32, open: [bool; 2]) -> Mesh {
    let (ns, q) = (secs.len(), secs[0].len());
    let strip_face = |j: usize, owner: usize| -> u32 {
        let arc_end = q - 2;
        if (2..arc_end).contains(&j) {
            chain.edges.iter().position(|&e| e == owner).unwrap_or(0) as u32
        } else {
            aux0 + match j {
                0 => 0,
                1 => 1,
                x if x == arc_end => 2,
                _ => 3,
            }
        }
    };
    let mut m = Mesh::new();
    for sec in secs {
        m.positions.extend_from_slice(sec);
    }
    let idx = |i: usize, j: usize| (i * q + j) as u32;
    let nquads = if chain.closed { ns } else { ns - 1 };
    for i in 0..nquads {
        let i2 = (i + 1) % ns;
        for j in 0..q {
            let j2 = (j + 1) % q;
            let f = strip_face(j, owners[i]);
            m.triangles.push([idx(i, j), idx(i, j2), idx(i2, j2)]);
            m.triangles.push([idx(i, j), idx(i2, j2), idx(i2, j)]);
            m.face_ids.extend([f, f]);
        }
    }
    if !chain.closed {
        for j in 1..q - 1 {
            m.triangles.push([idx(0, 0), idx(0, j + 1), idx(0, j)]);
            m.triangles.push([idx(ns - 1, 0), idx(ns - 1, j), idx(ns - 1, j + 1)]);
            m.face_ids.extend([aux0 + 4, aux0 + 5]);
        }
    }
    if m.volume() < 0.0 {
        for t in &mut m.triangles {
            t.swap(1, 2);
        }
    }
    let drop: Vec<u32> = [(open[0], aux0 + 4), (open[1], aux0 + 5)].iter().filter(|x| x.0).map(|x| x.1).collect();
    if !drop.is_empty() {
        let keep: Vec<usize> = (0..m.triangles.len()).filter(|&i| !drop.contains(&m.face_ids[i])).collect();
        m.triangles = keep.iter().map(|&i| m.triangles[i]).collect();
        m.face_ids = keep.iter().map(|&i| m.face_ids[i]).collect();
    }
    m
}

pub fn build_tool(s: &Solid, chain: &Chain, spec: &ToolSpec) -> KResult<ToolPiece> {
    let (secs, centers, owners, end_sections) = sample_chain_sections(chain, spec)?;
    let (defs, aux0) = tool_face_defs(s, chain, spec, &secs, &centers, &owners);
    let mesh = tessellate_tool_mesh(chain, &secs, &owners, aux0, spec.open);
    Ok(ToolPiece { defs, mesh, end_sections })
}

/// Fitted grid surface of the new face along edge `e` (variable sections).
fn grid_surface(e: usize, secs: &[Vec<DVec3>], owners: &[usize]) -> Surface {
    let q = secs[0].len();
    let ns = secs.len();
    let mut idxs: Vec<usize> = (0..ns).filter(|&i| owners[i] == e).collect();
    if let Some(&last) = idxs.last()
        && last + 1 < ns
        && !idxs.contains(&(last + 1))
    {
        idxs.push(last + 1);
    }
    let rows: Vec<Vec<DVec3>> = idxs.into_iter().map(|i| secs[i][2..q - 1].to_vec()).collect();
    if rows.len() < 2 { Surface::Faceted } else { Surface::Nurbs(NurbsSurface::from_grid_bilinear(&rows)) }
}

/// Exact surface of the new face along edge `e` where recognisable.
fn new_surface(s: &Solid, e: usize, secs: &[Vec<DVec3>], centers: &[DVec3], owners: &[usize], prof: Profile) -> Surface {
    let ed = &s.edges[e];
    let Some(i0) = owners.iter().position(|&o| o == e) else { return Surface::Faceted };
    let planar = ed.faces.iter().all(|&f| matches!(s.faces[f].surface, Surface::Plane(_)));
    let q = secs[0].len();
    let (a, b) = (secs[i0][2], secs[i0][q - 2]);
    match (&ed.curve, prof) {
        (Curve3::Line { a: p, b: p2 }, Profile::Round(r)) if planar => Surface::cylinder(Axis::new(centers[i0], *p2 - *p), r),
        (Curve3::Line { a: p, b: p2 }, Profile::Flat(..)) if planar => {
            let d = *p2 - *p;
            Surface::Plane(Plane::new(a, (b - a).cross(d), b - a))
        }
        (Curve3::Arc { center, normal, .. }, Profile::Round(r)) => {
            let c = centers[i0];
            let z = (c - *center).dot(*normal);
            let ap = *center + *normal * z;
            Surface::torus(Axis::new(ap, *normal), (c - ap).length(), r)
        }
        (Curve3::Arc { center, normal, .. }, Profile::Flat(..)) => {
            let zr = |p: DVec3| {
                let z = (p - *center).dot(*normal);
                (z, (p - *center - *normal * z).length())
            };
            let ((za, ra), (zb, rb)) = (zr(a), zr(b));
            let tol = 1e-9 * (1.0 + ra + rb);
            if (za - zb).abs() < tol {
                Surface::Plane(Plane::from_normal(*center + *normal * za, *normal))
            } else if (ra - rb).abs() < tol {
                Surface::cylinder(Axis::new(*center, *normal), ra)
            } else {
                Surface::Cone {
                    axis: Axis::new(*center + *normal * za, *normal),
                    ref_dir: cad_core::any_perpendicular(*normal),
                    radius: ra,
                    half_angle: ((rb - ra) / (zb - za)).atan(),
                }
            }
        }
        _ => grid_surface(e, secs, owners),
    }
}
