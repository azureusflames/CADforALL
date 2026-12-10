//! Mesh → STEP AP214 faceted B-rep export.
//!
//! Triangles with the same face id that are coplanar and edge-connected are
//! merged into planar polygon faces (with holes). Each closed connected
//! component becomes a MANIFOLD_SOLID_BREP (inner void shells become
//! BREP_WITH_VOIDS); open components go into a SHELL_BASED_SURFACE_MODEL.
//! Every body is written as its own PRODUCT; colours as STYLED_ITEMs.

mod patches;
mod shells;
mod simplify;
mod writer;
#[cfg(test)]
pub(crate) mod tests;

use crate::common::weld::weld_mesh;
use crate::{IoError, MeshBody, Result};
use cad_mesh::Mesh;
use patches::{group_patches, patch_faces, PolyFace};
use std::collections::HashMap;
use writer::{real, refs, string, Emitter};

#[derive(Clone, Debug)]
pub struct StepWriteOptions {
    pub file_name: String,
    pub author: String,
    pub organization: String,
    /// Merge collinear boundary vertices of merged faces.
    pub simplify_edges: bool,
}

impl Default for StepWriteOptions {
    fn default() -> Self {
        StepWriteOptions { file_name: "model.step".into(), author: String::new(), organization: String::new(), simplify_edges: true }
    }
}

struct Ctx {
    e: Emitter,
    geom_ctx: u64,
    product_ctx: u64,
    pd_ctx: u64,
}

/// Write bodies (world space) as an AP214 STEP file.
pub fn write(bodies: &[MeshBody], opts: &StepWriteOptions) -> Result<String> {
    if bodies.iter().all(|b| b.mesh.triangles.is_empty()) {
        return Err(IoError::Empty);
    }
    let mut c = Ctx { e: Emitter::new(), geom_ctx: 0, product_ctx: 0, pd_ctx: 0 };
    let app = c.e.add("APPLICATION_CONTEXT('core data for automotive mechanical design processes')");
    c.e.add(format!("APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,#{app})"));
    c.product_ctx = c.e.add(format!("PRODUCT_CONTEXT('',#{app},'mechanical')"));
    c.pd_ctx = c.e.add(format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')"));
    let len = c.e.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))");
    let ang = c.e.add("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))");
    let sol = c.e.add("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())");
    let unc = c.e.add(format!("UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-06),#{len},'distance_accuracy_value','confusion accuracy')"));
    c.geom_ctx = c.e.add(format!(
        "(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{unc}))GLOBAL_UNIT_ASSIGNED_CONTEXT((#{len},#{ang},#{sol}))REPRESENTATION_CONTEXT('Context #1','3D Context with UNIT and UNCERTAINTY'))"
    ));
    let mut styled = Vec::new();
    for (i, b) in bodies.iter().enumerate() {
        let mut m = b.world_mesh();
        let n = m.positions.len();
        m.triangles.retain(|t| t.iter().all(|&v| (v as usize) < n));
        if m.triangles.is_empty() {
            continue;
        }
        m.face_ids.resize(m.triangles.len(), 0);
        let name = if b.name.is_empty() { format!("body{i}") } else { b.name.clone() };
        let items = body_items(&mut c, &mut m, &name, opts);
        if let Some(col) = b.color {
            for &it in &items.1 {
                styled.push(style(&mut c.e, it, col));
            }
        }
        product(&mut c, &name, items);
    }
    if !styled.is_empty() {
        c.e.add(format!("MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION('',{},#{})", refs(&styled), c.geom_ctx));
    }
    let mut s = String::from("ISO-10303-21;\nHEADER;\n");
    s += "FILE_DESCRIPTION(('CADforALL faceted B-rep export'),'2;1');\n";
    s += &format!(
        "FILE_NAME({},'{}',({}),({}),'CADforALL cad-io','CADforALL','');\n",
        string(&opts.file_name), writer::timestamp(), string(&opts.author), string(&opts.organization)
    );
    s += "FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));\nENDSEC;\nDATA;\n";
    s += &c.e.out;
    s += "ENDSEC;\nEND-ISO-10303-21;\n";
    Ok(s)
}

/// Returns (representation entity, styled solid/shell items).
fn body_items(c: &mut Ctx, m: &mut Mesh, name: &str, opts: &StepWriteOptions) -> (u64, Vec<u64>) {
    let bb = crate::common::body::merge_world(&[MeshBody::new("", m.clone())]);
    let diag = {
        let (mut lo, mut hi) = (cad_core::DVec3::splat(f64::INFINITY), cad_core::DVec3::splat(f64::NEG_INFINITY));
        bb.positions.iter().for_each(|p| { lo = lo.min(*p); hi = hi.max(*p); });
        (hi - lo).length().max(1e-9)
    };
    weld_mesh(m, (diag * 1e-9).max(1e-9));
    let shells = shells::split_shells(m);
    let owners = shells::void_owners(&shells);
    // Flip void shells so they are outward-oriented (written with orientation .F.).
    for (s, o) in shells.iter().zip(&owners) {
        if o.is_some() {
            for &t in &s.tris {
                m.triangles[t].swap(1, 2);
            }
        }
    }
    let pts: HashMap<u32, u64> = HashMap::new();
    let mut st = TopoState { pts, verts: HashMap::new(), edges: HashMap::new() };
    let mut shell_ids = Vec::new();
    for s in &shells {
        let sub = sub_mesh(m, &s.tris);
        let mut faces: Vec<PolyFace> = Vec::new();
        for p in group_patches(&sub, diag * 1e-7) {
            faces.extend(patch_faces(&sub, &p));
        }
        if opts.simplify_edges {
            simplify::remove_collinear(&mut faces, &sub.positions, diag * 1e-9);
        }
        let face_ids: Vec<u64> = faces.iter().map(|f| face(c, &mut st, &sub, f)).collect();
        let kind = if s.closed { "CLOSED_SHELL" } else { "OPEN_SHELL" };
        shell_ids.push(c.e.add(format!("{kind}('',{})", refs(&face_ids))));
    }
    let mut solids = Vec::new();
    let mut open = Vec::new();
    for (i, s) in shells.iter().enumerate() {
        if owners[i].is_some() {
            continue;
        }
        if !s.closed {
            open.push(shell_ids[i]);
            continue;
        }
        let voids: Vec<u64> = (0..shells.len()).filter(|&j| owners[j] == Some(i)).map(|j| shell_ids[j]).collect();
        if voids.is_empty() {
            solids.push(c.e.add(format!("MANIFOLD_SOLID_BREP({},#{})", string(name), shell_ids[i])));
        } else {
            let oriented: Vec<u64> = voids.iter().map(|v| c.e.add(format!("ORIENTED_CLOSED_SHELL('',*,#{v},.F.)"))).collect();
            solids.push(c.e.add(format!("BREP_WITH_VOIDS({},#{},{})", string(name), shell_ids[i], refs(&oriented))));
        }
    }
    let axis = c.e.axis2(cad_core::DVec3::ZERO, cad_core::DVec3::Z, cad_core::DVec3::X);
    let mut styled = solids.clone();
    if !open.is_empty() {
        let sbsm = c.e.add(format!("SHELL_BASED_SURFACE_MODEL({},{})", string(name), refs(&open)));
        styled.push(sbsm);
        if solids.is_empty() {
            let rep = c.e.add(format!("MANIFOLD_SURFACE_SHAPE_REPRESENTATION({},{},#{})", string(name), refs(&[axis, sbsm]), c.geom_ctx));
            return (rep, styled);
        }
        solids.push(sbsm);
    }
    let mut items = vec![axis];
    items.extend(&solids);
    let rep = c.e.add(format!("ADVANCED_BREP_SHAPE_REPRESENTATION({},{},#{})", string(name), refs(&items), c.geom_ctx));
    (rep, styled)
}

fn sub_mesh(m: &Mesh, tris: &[usize]) -> Mesh {
    Mesh {
        positions: m.positions.clone(),
        triangles: tris.iter().map(|&t| m.triangles[t]).collect(),
        face_ids: tris.iter().map(|&t| m.face_ids[t]).collect(),
    }
}

struct TopoState {
    pts: HashMap<u32, u64>,
    verts: HashMap<u32, u64>,
    /// (min, max) → (EDGE_CURVE id, start vertex index)
    edges: HashMap<(u32, u32), (u64, u32)>,
}

fn vertex(c: &mut Ctx, st: &mut TopoState, m: &Mesh, v: u32) -> u64 {
    if let Some(&id) = st.verts.get(&v) {
        return id;
    }
    let p = c.e.point(m.positions[v as usize]);
    st.pts.insert(v, p);
    let id = c.e.add(format!("VERTEX_POINT('',#{p})"));
    st.verts.insert(v, id);
    id
}

fn oriented_edge(c: &mut Ctx, st: &mut TopoState, m: &Mesh, a: u32, b: u32) -> u64 {
    let key = (a.min(b), a.max(b));
    let (ec, start) = match st.edges.get(&key) {
        Some(&e) => e,
        None => {
            let (va, vb) = (vertex(c, st, m, a), vertex(c, st, m, b));
            let (pa, pb) = (m.positions[a as usize], m.positions[b as usize]);
            let d = pb - pa;
            let len = d.length();
            let dir = c.e.direction(if len > 0.0 { d / len } else { cad_core::DVec3::X });
            let vec = c.e.add(format!("VECTOR('',#{dir},{})", real(len.max(1e-12))));
            let line = c.e.add(format!("LINE('',#{},#{vec})", st.pts[&a]));
            let ec = c.e.add(format!("EDGE_CURVE('',#{va},#{vb},#{line},.T.)"));
            st.edges.insert(key, (ec, a));
            (ec, a)
        }
    };
    let sense = if start == a { ".T." } else { ".F." };
    c.e.add(format!("ORIENTED_EDGE('',*,*,#{ec},{sense})"))
}

fn face(c: &mut Ctx, st: &mut TopoState, m: &Mesh, f: &PolyFace) -> u64 {
    let mut bounds = Vec::new();
    for (li, l) in f.loops.iter().enumerate() {
        let n = l.len();
        let oes: Vec<u64> = (0..n).map(|i| oriented_edge(c, st, m, l[i], l[(i + 1) % n])).collect();
        let lp = c.e.add(format!("EDGE_LOOP('',{})", refs(&oes)));
        let kind = if li == 0 { "FACE_OUTER_BOUND" } else { "FACE_BOUND" };
        bounds.push(c.e.add(format!("{kind}('',#{lp},.T.)")));
    }
    let x = cad_core::any_perpendicular(f.normal);
    let ax = c.e.axis2(f.origin, f.normal, x);
    let pl = c.e.add(format!("PLANE('',#{ax})"));
    c.e.add(format!("ADVANCED_FACE('',{},#{pl},.T.)", refs(&bounds)))
}

fn style(e: &mut Emitter, item: u64, col: [f32; 4]) -> u64 {
    let rgb = e.add(format!("COLOUR_RGB('',{},{},{})", real(col[0] as f64), real(col[1] as f64), real(col[2] as f64)));
    let fasc = e.add(format!("FILL_AREA_STYLE_COLOUR('',#{rgb})"));
    let fas = e.add(format!("FILL_AREA_STYLE('',(#{fasc}))"));
    let ssfa = e.add(format!("SURFACE_STYLE_FILL_AREA(#{fas})"));
    let sss = e.add(format!("SURFACE_SIDE_STYLE('',(#{ssfa}))"));
    let ssu = e.add(format!("SURFACE_STYLE_USAGE(.BOTH.,#{sss})"));
    let psa = e.add(format!("PRESENTATION_STYLE_ASSIGNMENT((#{ssu}))"));
    e.add(format!("STYLED_ITEM('color',(#{psa}),#{item})"))
}

fn product(c: &mut Ctx, name: &str, (rep, _): (u64, Vec<u64>)) {
    let n = string(name);
    let p = c.e.add(format!("PRODUCT({n},{n},'',(#{}))", c.product_ctx));
    c.e.add(format!("PRODUCT_RELATED_PRODUCT_CATEGORY('part',$,(#{p}))"));
    let pdf = c.e.add(format!("PRODUCT_DEFINITION_FORMATION('','',#{p})"));
    let pd = c.e.add(format!("PRODUCT_DEFINITION('design','',#{pdf},#{})", c.pd_ctx));
    let pds = c.e.add(format!("PRODUCT_DEFINITION_SHAPE('','',#{pd})"));
    c.e.add(format!("SHAPE_DEFINITION_REPRESENTATION(#{pds},#{rep})"));
}
