//! Delete faces and heal the gap by extending the neighbouring faces.
//!
//! The gap left by the deleted faces is bounded by vertex loops; every
//! boundary half-edge belongs to one neighbour face and consecutive
//! half-edges of the same neighbour form a *run*. Three cases are healed:
//!
//! * **Fill** — every loop is a single run that is an inner loop of a planar
//!   face (holes, pockets, bosses): the loops are dropped and the planar
//!   faces re-triangulated without them.
//! * **Rails** — two loops (closed fillet / chamfer chains): each boundary
//!   vertex moves onto the intersection of its own faces with the nearest
//!   face of the other loop, collapsing the blend into a sharp edge.
//! * **Strip** — one loop of ≥ 2 runs (open fillet / chamfer chains): two
//!   *end* runs are chosen (blend-transversal, short), the runs between them
//!   form two rail sequences that are intersected as above; end vertices go
//!   to the corner of their face with both rails.
//!
//! Anything else is reported as not healable.

use super::rebuild::{describe, size_of, Edit};
use super::solve::{solve_point, Target};
use super::topo::{boundary_loops, MeshTopo};
use crate::error::{KResult, KernelError};
use crate::solid::Solid;
use cad_core::{DVec3, FaceTag};
use cad_geom::Surface;
use std::collections::HashSet;

/// Boundary loop of the gap with the neighbour face of every half-edge
/// `(loop[i], loop[i+1])`.
struct GapLoop {
    verts: Vec<u32>,
    nb: Vec<usize>,
}

impl GapLoop {
    /// Runs as (face, first half-edge index, count).
    fn runs(&self) -> Vec<(usize, usize, usize)> {
        let n = self.nb.len();
        let start = (0..n).find(|&i| self.nb[i] != self.nb[(i + n - 1) % n]);
        let Some(start) = start else { return vec![(self.nb[0], 0, n)] };
        let mut runs: Vec<(usize, usize, usize)> = Vec::new();
        for k in 0..n {
            let i = (start + k) % n;
            match runs.last_mut() {
                Some(r) if r.0 == self.nb[i] => r.2 += 1,
                _ => runs.push((self.nb[i], i, 1)),
            }
        }
        runs
    }
    fn faces(&self) -> Vec<usize> {
        let mut f = self.nb.clone();
        f.sort_unstable();
        f.dedup();
        f
    }
}

/// Delete `faces` and heal the body by extending the adjacent faces.
pub fn delete_faces(s: &Solid, feature: u64, faces: &[FaceTag]) -> KResult<Solid> {
    let _ = feature;
    let del = super::change::face_indices(s, faces)?;
    if del.len() >= s.faces.len() {
        return Err(KernelError::InvalidInput("cannot delete every face".into()));
    }
    let m = &s.mesh;
    let topo = MeshTopo::new(m);
    let is_del = |f: usize| del.contains(&f);
    let raw = boundary_loops(m, &topo, &|t| is_del(m.face_ids[t] as usize));
    let mut loops: Vec<GapLoop> = Vec::new();
    for verts in raw {
        let n = verts.len();
        let mut nb = Vec::with_capacity(n);
        for i in 0..n {
            let f = topo
                .face_across(m, verts[i], verts[(i + 1) % n])
                .ok_or_else(|| KernelError::Failed("body is not closed".into()))?;
            nb.push(f);
        }
        loops.push(GapLoop { verts, nb });
    }
    if loops.is_empty() {
        return Err(KernelError::Failed("the selected faces form a closed body; nothing to heal".into()));
    }
    let mut edit = Edit::new(s, &topo);
    for &f in &del {
        edit.removed[f] = true;
    }
    let fill: Vec<bool> = loops.iter().map(|l| is_fill_loop(s, &topo, l)).collect();
    if fill.iter().all(|x| *x) {
        for l in &loops {
            edit.retri[l.nb[0]] = true;
            edit.fill.extend(l.verts.iter().copied());
        }
        return edit.finish().map_err(|e| heal_error(s, &del, e));
    }
    let open: Vec<usize> = (0..loops.len()).filter(|&i| !fill[i]).collect();
    for (i, l) in loops.iter().enumerate() {
        if fill[i] {
            edit.retri[l.nb[0]] = true;
            edit.fill.extend(l.verts.iter().copied());
        }
    }
    match open[..] {
        [a, b] => {
            let (la, lb) = (&loops[a], &loops[b]);
            collapse_rail(s, &topo, &mut edit, la, &la.faces(), &lb.faces(), None)?;
            collapse_rail(s, &topo, &mut edit, lb, &lb.faces(), &la.faces(), None)?;
        }
        [a] if loops[a].runs().len() >= 2 => strip(s, &topo, &mut edit, &loops[a])?,
        _ => {
            return Err(KernelError::Failed(format!(
                "cannot heal the gap left by {} (only holes, pockets, bosses, fillets and chamfers can be healed)",
                del.iter().map(|f| describe(s, *f)).collect::<Vec<_>>().join(", ")
            )))
        }
    }
    edit.mark_moved_planar();
    for l in loops.iter().zip(&fill).filter(|(_, f)| **f).map(|(l, _)| l) {
        edit.retri[l.nb[0]] = true;
    }
    edit.finish().map_err(|e| heal_error(s, &del, e))
}

fn heal_error(s: &Solid, del: &[usize], e: KernelError) -> KernelError {
    KernelError::Failed(format!(
        "cannot heal after deleting {}: {e}",
        del.iter().map(|f| describe(s, *f)).collect::<Vec<_>>().join(", ")
    ))
}

/// Single run on a planar face whose loop is not that face's outer loop.
fn is_fill_loop(s: &Solid, topo: &MeshTopo, l: &GapLoop) -> bool {
    let f = l.nb[0];
    if l.nb.iter().any(|&g| g != f) {
        return false;
    }
    let Surface::Plane(pl) = &s.faces[f].surface else { return false };
    let m = &s.mesh;
    let floops = boundary_loops(m, topo, &|t| m.face_ids[t] as usize == f);
    if floops.len() < 2 {
        return false;
    }
    let area = |lp: &[u32]| {
        let pts: Vec<_> = lp.iter().map(|v| pl.to_local(m.positions[*v as usize])).collect();
        crate::tess::cdt::polygon_area(&pts).abs()
    };
    let set: HashSet<u32> = l.verts.iter().copied().collect();
    let Some(mine) = floops.iter().find(|fl| fl.iter().all(|v| set.contains(v))) else { return false };
    let a = area(mine);
    floops.iter().any(|fl| !std::ptr::eq(fl, mine) && area(fl) > a)
}

/// Faces of `seq` ordered by distance from `p` (distance to the nearest
/// gap-loop vertex owned by that face).
fn nearest_faces(s: &Solid, topo: &MeshTopo, p: DVec3, seq: &[usize], verts: &[u32]) -> Vec<(f64, usize, u32)> {
    let mut out: Vec<(f64, usize, u32)> = seq
        .iter()
        .filter_map(|&f| {
            verts
                .iter()
                .filter(|&&v| topo.touches(v as usize, f))
                .map(|&v| ((s.mesh.positions[v as usize] - p).length(), v))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(d, v)| (d, f, v))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    out
}

fn target(s: &Solid, f: usize, p: DVec3, n: DVec3) -> Target {
    match &s.faces[f].surface {
        Surface::Faceted => Target::Plane { p, n },
        surf => Target::Surf(surf.clone()),
    }
}

/// Move every vertex of loop `l` onto its own faces and the nearest
/// partner faces. `force` (end runs) adds the nearest face of each listed
/// sequence unconditionally.
fn collapse_rail(
    s: &Solid,
    topo: &MeshTopo,
    edit: &mut Edit,
    l: &GapLoop,
    own_seq: &[usize],
    partner: &[usize],
    force: Option<&[&[usize]]>,
) -> KResult<()> {
    let _ = own_seq;
    let all_verts: Vec<u32> = edit_loop_vertices(edit, partner);
    for &v in &l.verts {
        place_vertex(s, topo, edit, v, partner, &all_verts, force)?;
    }
    Ok(())
}

/// All gap vertices (original positions) touching any of `faces`.
fn edit_loop_vertices(edit: &Edit, faces: &[usize]) -> Vec<u32> {
    let removed: Vec<usize> = (0..edit.removed.len()).filter(|&f| edit.removed[f]).collect();
    (0..edit.topo.vert_faces.len() as u32)
        .filter(|&v| {
            let vf = &edit.topo.vert_faces[v as usize];
            vf.iter().any(|(f, _)| removed.contains(f)) && vf.iter().any(|(f, _)| faces.contains(f))
        })
        .collect()
}

fn place_vertex(
    s: &Solid,
    topo: &MeshTopo,
    edit: &mut Edit,
    v: u32,
    partner: &[usize],
    partner_verts: &[u32],
    force: Option<&[&[usize]]>,
) -> KResult<()> {
    let p = s.mesh.positions[v as usize];
    let size = size_of(s);
    let mut targets: Vec<Target> = Vec::new();
    let mut normals: Vec<DVec3> = Vec::new();
    let mut used: Vec<usize> = Vec::new();
    for (f, n) in &topo.vert_faces[v as usize] {
        if edit.removed[*f] {
            continue;
        }
        targets.push(target(s, *f, p, *n));
        normals.push(s.faces[*f].outward_normal_at(p).unwrap_or(*n));
        used.push(*f);
    }
    let add = |f: usize, near: u32, targets: &mut Vec<Target>, normals: &mut Vec<DVec3>, used: &mut Vec<usize>| -> bool {
        if used.contains(&f) {
            return false;
        }
        let q = s.mesh.positions[near as usize];
        let mn = topo.vert_faces[near as usize].iter().find(|(g, _)| *g == f).map(|x| x.1).unwrap_or(DVec3::ZERO);
        let n = s.faces[f].outward_normal_at(p).unwrap_or(mn);
        if !normals.is_empty() && rank(normals) == rank(&[normals.as_slice(), &[n]].concat()) {
            return false;
        }
        targets.push(target(s, f, q, mn));
        normals.push(n);
        used.push(f);
        true
    };
    match force {
        Some(seqs) => {
            for seq in seqs {
                if seq.iter().any(|f| used.contains(f)) {
                    continue;
                }
                if let Some(&(_, f, nv)) = nearest_faces(s, topo, p, seq, partner_verts).first() {
                    add(f, nv, &mut targets, &mut normals, &mut used);
                }
            }
        }
        None => {
            let near = nearest_faces(s, topo, p, partner, partner_verts);
            if let Some(&(d1, f1, v1)) = near.first() {
                add(f1, v1, &mut targets, &mut normals, &mut used);
                for &(d, f, nv) in &near[1..] {
                    if d <= 2.0 * d1 + size * 1e-6 {
                        add(f, nv, &mut targets, &mut normals, &mut used);
                    }
                }
            }
        }
    }
    let (q, err) = solve_point(p, &targets, size * 1e-10);
    if err > size * 1e-7 || (q - p).length() > size {
        return Err(KernelError::Failed(format!(
            "the neighbouring faces do not meet near ({:.3}, {:.3}, {:.3})",
            p.x, p.y, p.z
        )));
    }
    edit.positions[v as usize] = q;
    Ok(())
}

/// Number of independent directions among unit normals.
fn rank(ns: &[DVec3]) -> usize {
    let mut basis: Vec<DVec3> = Vec::new();
    for n in ns {
        let mut r = *n;
        for b in &basis {
            r -= *b * r.dot(*b);
        }
        if r.length() > 1e-3 {
            basis.push(r.normalize());
        }
    }
    basis.len()
}

/// Open blend strip: pick the two end runs and collapse.
fn strip(s: &Solid, topo: &MeshTopo, edit: &mut Edit, l: &GapLoop) -> KResult<()> {
    let runs = l.runs();
    let k = runs.len();
    let m = &s.mesh;
    let n = l.verts.len();
    // Score per run: length, heavily penalised when the deleted face meets
    // the neighbour tangentially (rails of fillets are tangent).
    let score: Vec<f64> = runs
        .iter()
        .map(|&(f, i0, cnt)| {
            let mut len = 0.0;
            let mut tangent = 0usize;
            for j in 0..cnt {
                let i = (i0 + j) % n;
                let (a, b) = (l.verts[i], l.verts[(i + 1) % n]);
                len += (m.positions[b as usize] - m.positions[a as usize]).length();
                let mid = (m.positions[a as usize] + m.positions[b as usize]) * 0.5;
                let nd = topo.half.get(&(a, b)).map(|&t| {
                    let [x, y, z] = m.triangle(t);
                    (y - x).cross(z - x).normalize_or_zero()
                });
                let nn = s.faces[f].outward_normal_at(mid);
                if let (Some(nd), Some(nn)) = (nd, nn)
                    && nd.dot(nn) > 0.985
                {
                    tangent += 1;
                }
            }
            if tangent * 2 > cnt { len * 100.0 } else { len }
        })
        .collect();
    let (ends, rails): (Vec<usize>, [Vec<usize>; 2]) = if k == 2 {
        (vec![], [vec![runs[0].0], vec![runs[1].0]])
    } else if k == 3 {
        let e = (0..3).min_by(|a, b| score[*a].total_cmp(&score[*b])).unwrap();
        (vec![e], [vec![runs[(e + 1) % 3].0], vec![runs[(e + 2) % 3].0]])
    } else {
        let mut best: Option<(f64, usize, usize)> = None;
        for i in 0..k {
            for j in i + 2..k {
                if i == 0 && j == k - 1 {
                    continue;
                }
                let sc = score[i] + score[j];
                if best.is_none_or(|b| sc < b.0) {
                    best = Some((sc, i, j));
                }
            }
        }
        let (_, i, j) = best.unwrap();
        let a: Vec<usize> = (i + 1..j).map(|r| runs[r].0).collect();
        let b: Vec<usize> = (j + 1..k).chain(0..i).map(|r| runs[r].0).collect();
        (vec![i, j], [a, b])
    };
    let end_faces: Vec<usize> = ends.iter().map(|&e| runs[e].0).collect();
    let pa = edit_loop_vertices(edit, &rails[1]);
    let pb = edit_loop_vertices(edit, &rails[0]);
    let both: Vec<u32> = pa.iter().chain(&pb).copied().collect();
    for &v in &l.verts {
        let vf: Vec<usize> = topo.vert_faces[v as usize].iter().map(|x| x.0).filter(|f| !edit.removed[*f]).collect();
        let on_end = vf.iter().any(|f| end_faces.contains(f) && !rails[0].contains(f) && !rails[1].contains(f));
        if on_end {
            let seqs: [&[usize]; 2] = [&rails[0], &rails[1]];
            place_vertex(s, topo, edit, v, &[], &both, Some(&seqs))?;
        } else if vf.iter().any(|f| rails[0].contains(f)) {
            place_vertex(s, topo, edit, v, &rails[1], &pa, None)?;
        } else {
            place_vertex(s, topo, edit, v, &rails[0], &pb, None)?;
        }
    }
    Ok(())
}
