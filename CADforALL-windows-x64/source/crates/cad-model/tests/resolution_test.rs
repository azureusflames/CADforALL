//! Model resolution (ADR-025): presets change triangle counts monotonically,
//! volumes converge to the analytic value, face/edge references survive a
//! resolution change, and exports regenerate without touching the document.

use cad_model::feature::*;
use cad_model::*;
use std::collections::BTreeSet;
use std::f64::consts::PI;

fn prim(shape: PrimitiveShape, op: OpKind, targets: Vec<BodyId>) -> FeatureKind {
    FeatureKind::Primitive(PrimitiveFeature { shape, plane: PlaneRef::Top, op: BodyOp { kind: op, targets } })
}

fn e(s: &str) -> Expr {
    Expr::new(s)
}

/// Sphere body + box with a filleted through hole.
fn model() -> (Session, ItemId) {
    let mut s = Session::default();
    let st = s.doc.studios[0].id;
    s.add_feature(st, prim(PrimitiveShape::Sphere { radius: e("25 mm") }, OpKind::New, vec![]), Some("Sphere".into()));
    let bx = s.add_feature(st, prim(PrimitiveShape::Box { x: e("40 mm"), y: e("30 mm"), z: e("20 mm") }, OpKind::New, vec![]), None).unwrap();
    let body = BodyId(bx.0);
    s.add_feature(st, prim(PrimitiveShape::Cylinder { radius: e("6 mm"), height: e("30 mm") }, OpKind::Remove, vec![body]), None);
    let res = s.result(st).unwrap();
    let solid = &res.body(body).unwrap().solid;
    // The hole's top edge: between the box top (primitive face 5) and the cylinder side.
    let top = solid.faces.iter().find(|f| f.tag.role == cad_core::Role::Primitive && f.tag.index == 5 && f.tag.feature == bx.0).unwrap().tag;
    let edge = solid.edges.iter().find(|x| (x.tag.a == top || x.tag.b == top) && x.is_closed()).expect("hole edge").tag;
    s.add_feature(st, FeatureKind::Fillet(FilletFeature::new(vec![EdgeRef { body, tag: edge }], e("1.5 mm"))), None);
    assert!(s.result(st).unwrap().errors.is_empty(), "{:?}", s.result(st).unwrap().errors);
    (s, st)
}

fn tags(s: &Session, st: ItemId) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for b in &s.result(st).unwrap().bodies {
        for f in &b.solid.faces {
            out.insert(format!("{:?}/{:?}", b.id, f.tag));
        }
    }
    out
}

fn tris(s: &Session, st: ItemId) -> usize {
    s.result(st).unwrap().bodies.iter().map(|b| b.solid.mesh.triangles.len()).sum()
}

fn sphere_volume(s: &Session, st: ItemId) -> f64 {
    let b = &s.result(st).unwrap().bodies[0];
    b.solid.volume()
}

#[test]
fn presets_monotonic_converging_and_tag_stable() {
    let (mut s, st) = model();
    let presets = [ResolutionPreset::Coarse, ResolutionPreset::Normal, ResolutionPreset::Fine, ResolutionPreset::Ultra];
    let exact = 4.0 / 3.0 * PI * 25f64.powi(3);
    let mut prev_tris = 0;
    let mut prev_err = f64::INFINITY;
    let mut tag_sets = Vec::new();
    for p in presets {
        let t = std::time::Instant::now();
        s.set_resolution(ModelResolution::preset(p));
        let res = s.result(st).unwrap();
        assert!(res.errors.is_empty(), "{p:?}: {:?}", res.errors);
        let n = tris(&s, st);
        let err = (sphere_volume(&s, st) - exact).abs() / exact;
        eprintln!("{p:?}: {n} triangles, sphere volume error {:.4} %, regen {:?}", err * 100.0, t.elapsed());
        assert!(n > prev_tris, "{p:?}: {n} <= {prev_tris}");
        assert!(err < prev_err, "{p:?}: error {err} >= {prev_err}");
        prev_tris = n;
        prev_err = err;
        tag_sets.push(tags(&s, st));
    }
    assert!(prev_err < 5e-4, "Ultra sphere volume error {prev_err}");
    for t in &tag_sets[1..] {
        assert_eq!(t, &tag_sets[0], "face tags changed with the resolution");
    }
    // Undo restores the previous resolution (it is a document edit).
    s.undo();
    assert_eq!(s.doc.resolution.preset, ResolutionPreset::Fine);
}

#[test]
fn export_regeneration_leaves_document_alone() {
    let (s, st) = model();
    let before = cad_model::file::to_string(&s.doc).unwrap();
    let undo = s.history.can_undo();
    let q = ExportQuality::preset(ExportPreset::PrintUltra);
    let t = std::time::Instant::now();
    let fine = cad_model::export::regenerate_for_export(&s.doc, st, &q, None).unwrap();
    eprintln!("export regen at {}: {:?}", q.summary(), t.elapsed());
    assert_eq!(cad_model::file::to_string(&s.doc).unwrap(), before);
    assert_eq!(s.history.can_undo(), undo);
    let n_model = tris(&s, st);
    let n_fine: usize = fine.bodies.iter().map(|b| b.solid.mesh.triangles.len()).sum();
    assert!(n_fine > 3 * n_model, "{n_fine} vs {n_model}");
    for b in &fine.bodies {
        assert!(cad_kernel::is_watertight(&b.solid.mesh), "body {:?} not watertight at export quality", b.id);
    }
    // Same bodies and face tags as the model.
    let model_tags: BTreeSet<String> = tags(&s, st);
    let fine_tags: BTreeSet<String> = fine.bodies.iter().flat_map(|b| b.solid.faces.iter().map(move |f| format!("{:?}/{:?}", b.id, f.tag))).collect();
    assert_eq!(model_tags, fine_tags);
    // Sphere deviation: Print (ultra) = 0.001 mm chord → volume error ≈ 2·0.001/25.
    let exact = 4.0 / 3.0 * PI * 25f64.powi(3);
    let v = fine.bodies[0].solid.volume();
    assert!((v - exact).abs() / exact < 2e-4, "volume {v}");
    // Cancelled before the first feature: nothing is returned.
    let cancel = std::sync::atomic::AtomicBool::new(true);
    assert!(cad_model::export::regenerate_for_export(&s.doc, st, &q, Some(&cancel)).is_none());
    // The estimate is in the right ballpark.
    let solids: Vec<&cad_kernel::Solid> = s.result(st).unwrap().bodies.iter().map(|b| b.solid.as_ref()).collect();
    let est = cad_model::export::estimate(&solids, &s.doc.resolution, &q);
    let ratio = est.triangles as f64 / n_fine as f64;
    assert!(ratio > 0.4 && ratio < 2.5, "estimate {} vs {n_fine}", est.triangles);
}

#[test]
fn old_files_keep_normal_resolution() {
    let (s, _) = model();
    let mut v: serde_json::Value = serde_json::from_str(&cad_model::file::to_string(&s.doc).unwrap()).unwrap();
    v.as_object_mut().unwrap().remove("resolution");
    let doc = cad_model::file::from_str(&v.to_string()).unwrap();
    assert_eq!(doc.resolution.preset, ResolutionPreset::Normal);
    assert_eq!(Document::new("x").resolution.preset, ResolutionPreset::Fine);
}
