//! B-rep topology traversal: solids → shells → faces → loops → edges.

use super::build::Builder;
use crate::step::parser::Value;
use cad_core::DVec3;

/// One boundary loop of a face.
#[derive(Clone, Debug)]
pub enum LoopDef {
    /// (EDGE_CURVE id, traversed in its own direction)
    Edges(Vec<(u64, bool)>),
    Poly(Vec<DVec3>),
}

#[derive(Clone, Debug)]
pub struct FaceDef {
    /// SURFACE entity reference.
    pub surface: Option<Value>,
    /// Face normal == surface normal (after applying shell/face orientation).
    pub sense: bool,
    pub loops: Vec<LoopDef>,
}

const SOLIDS: [&str; 5] = ["MANIFOLD_SOLID_BREP", "BREP_WITH_VOIDS", "FACETED_BREP", "SHELL_BASED_SURFACE_MODEL", "FACETED_BREP_AND_BREP_WITH_VOIDS"];

pub fn is_solid_kind(k: &str) -> bool {
    SOLIDS.contains(&k)
}

/// (face entity id, flipped) of every face in a solid / surface model.
pub fn solid_faces(b: &Builder, solid: u64) -> Vec<(u64, bool)> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let Some(e) = b.f.get(solid) else { return out };
    match e.kind() {
        "MANIFOLD_SOLID_BREP" | "FACETED_BREP" => shell_faces(b, e.arg(1), false, &mut out, &mut seen, 0),
        "BREP_WITH_VOIDS" => {
            shell_faces(b, e.arg(1), false, &mut out, &mut seen, 0);
            for v in e.arg(2).and_then(|v| v.as_list()).unwrap_or(&[]) {
                shell_faces(b, Some(v), false, &mut out, &mut seen, 0);
            }
        }
        "SHELL_BASED_SURFACE_MODEL" => {
            for v in e.arg(1).and_then(|v| v.as_list()).unwrap_or(&[]) {
                shell_faces(b, Some(v), false, &mut out, &mut seen, 0);
            }
        }
        _ => {}
    }
    out
}

fn shell_faces(
    b: &Builder,
    shell: Option<&Value>,
    flip: bool,
    out: &mut Vec<(u64, bool)>,
    seen: &mut std::collections::HashSet<(u64, bool)>,
    depth: usize,
) {
    let Some(s) = b.get(shell) else { return };
    if depth > 32 || !seen.insert((s.id, flip)) {
        return;
    }
    match s.kind() {
        "CLOSED_SHELL" | "OPEN_SHELL" | "CONNECTED_FACE_SET" => {
            for f in s.arg(1).and_then(|v| v.as_list()).unwrap_or(&[]) {
                face_ref(b, f, flip, out, 0);
            }
        }
        "ORIENTED_CLOSED_SHELL" | "ORIENTED_OPEN_SHELL" => {
            let o = s.arg(3).and_then(|v| v.as_bool()).unwrap_or(true);
            shell_faces(b, s.arg(2), flip ^ !o, out, seen, depth + 1);
        }
        _ => {}
    }
}

fn face_ref(b: &Builder, f: &Value, flip: bool, out: &mut Vec<(u64, bool)>, depth: usize) {
    let Some(e) = b.get(Some(f)) else { return };
    if e.kind() == "ORIENTED_FACE" && depth < 4 {
        let o = e.arg(3).and_then(|v| v.as_bool()).unwrap_or(true);
        if let Some(inner) = e.arg(2) {
            face_ref(b, inner, flip ^ !o, out, depth + 1);
        }
    } else {
        out.push((e.id, flip));
    }
}

/// Read a face's surface reference, sense and loops.
pub fn face_def(b: &Builder, id: u64, flip: bool) -> Option<FaceDef> {
    let e = b.f.get(id)?;
    let same = e.arg(3).and_then(|v| v.as_bool()).unwrap_or(true);
    let mut loops = Vec::new();
    for bound in e.arg(1)?.as_list()?.iter().filter_map(|v| b.get(Some(v))) {
        let orient = bound.arg(2).and_then(|v| v.as_bool()).unwrap_or(true);
        let Some(lp) = b.get(bound.arg(1)) else { continue };
        match lp.kind() {
            "EDGE_LOOP" => {
                let mut edges: Vec<(u64, bool)> = Vec::new();
                for oe in lp.arg(1).and_then(|v| v.as_list()).unwrap_or(&[]).iter().filter_map(|v| b.get(Some(v))) {
                    match oe.kind() {
                        "ORIENTED_EDGE" => {
                            let fwd = oe.arg(4).and_then(|v| v.as_bool()).unwrap_or(true);
                            let mut target = b.get(oe.arg(3));
                            let mut fwd = fwd;
                            // Nested oriented edges.
                            let mut guard = 0;
                            while let Some(t) = target.filter(|t| t.kind() == "ORIENTED_EDGE" && guard < 4) {
                                fwd ^= !t.arg(4).and_then(|v| v.as_bool()).unwrap_or(true);
                                target = b.get(t.arg(3));
                                guard += 1;
                            }
                            if let Some(t) = target {
                                edges.push((t.id, fwd));
                            }
                        }
                        "EDGE_CURVE" => edges.push((oe.id, true)),
                        _ => {}
                    }
                }
                if !orient {
                    edges.reverse();
                    edges.iter_mut().for_each(|e| e.1 = !e.1);
                }
                loops.push(LoopDef::Edges(edges));
            }
            "POLY_LOOP" => {
                let mut pts: Vec<DVec3> =
                    lp.arg(1).and_then(|v| v.as_list()).unwrap_or(&[]).iter().filter_map(|p| b.point(Some(p))).collect();
                if !orient {
                    pts.reverse();
                }
                loops.push(LoopDef::Poly(pts));
            }
            _ => {} // VERTEX_LOOP: degenerate (apex/pole), nothing to sample
        }
    }
    Some(FaceDef { surface: e.arg(2).cloned(), sense: same ^ flip, loops })
}
