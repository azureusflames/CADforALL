//! A sample parametric part (used by `--demo-model` and the "demo scene"
//! startup option): variables → sketch → extrude → hole cut → fillets.

use cad_core::{DVec2, Role};
use cad_model::feature::*;
use cad_model::{BodyId, EdgeRef, Expr, FaceRef, FeatureKind, PlaneRef, RegionRef, Session};
use cad_sketch::{ConstraintKind, Sketch};

fn first_region(s: &Session, st: cad_model::ItemId, f: cad_model::FeatureId) -> Option<RegionRef> {
    let r = s.result(st)?.sketches.get(&f)?;
    Some(RegionRef { sketch: f, region: r.regions.first()?.id })
}

/// Build the demo document.
pub fn build() -> Session {
    let mut s = Session::default();
    s.doc.name = "Demo part".into();
    let st = s.doc.studios[0].id;
    let _ = s.set_variable("width", "60 mm");
    let _ = s.set_variable("depth", "40 mm");
    let mut sk = Sketch::default();
    let l = cad_sketch::ops::rectangle(&mut sk, DVec2::new(-30.0, -20.0), DVec2::new(30.0, 20.0));
    sk.add_dimension_expr(ConstraintKind::Length { line: l[0] }, "#width", 60.0);
    sk.add_dimension_expr(ConstraintKind::Length { line: l[1] }, "#depth", 40.0);
    let Some(base) = s.add_feature(st, FeatureKind::Sketch(SketchFeature { plane: PlaneRef::Top, sketch: sk }), Some("Base sketch".into())) else { return s };
    let Some(reg) = first_region(&s, st, base) else { return s };
    let ext = ExtrudeFeature { regions: vec![reg], faces: vec![], end: EndCondition::Blind(Expr::new("20 mm")), second: None, flip: false, draft: None, op: BodyOp::new(OpKind::New) };
    let Some(ex) = s.add_feature(st, FeatureKind::Extrude(ext), None) else { return s };
    let body = BodyId(ex.0);
    let top = s.result(st).and_then(|r| r.body(body)).and_then(|b| b.solid.faces.iter().find(|f| f.tag.role == Role::EndCap).map(|f| f.tag));
    if let Some(top) = top {
        let mut hole = Sketch::default();
        hole.add_circle(DVec2::ZERO, 8.0);
        if let Some(hs) = s.add_feature(st, FeatureKind::Sketch(SketchFeature { plane: PlaneRef::Face(FaceRef { body, tag: top }), sketch: hole }), Some("Hole sketch".into()))
            && let Some(r) = first_region(&s, st, hs) {
                let cut = ExtrudeFeature { regions: vec![r], faces: vec![], end: EndCondition::ThroughAll, second: None, flip: true, draft: None, op: BodyOp::new(OpKind::Remove) };
                s.add_feature(st, FeatureKind::Extrude(cut), Some("Hole".into()));
            }
    }
    let edges: Vec<EdgeRef> = s
        .result(st)
        .and_then(|r| r.body(body))
        .map(|b| b.solid.edges.iter().filter(|e| e.tag.a.role == Role::Side && e.tag.b.role == Role::Side).map(|e| EdgeRef { body, tag: e.tag }).collect())
        .unwrap_or_default();
    if !edges.is_empty() {
        s.add_feature(st, FeatureKind::Fillet(FilletFeature::new(edges, Expr::new("5 mm"))), None);
    }
    s.history.clear();
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn demo_model_regenerates_cleanly() {
        let s = super::build();
        let st = s.doc.studios[0].id;
        let res = s.result(st).unwrap();
        assert!(res.errors.is_empty(), "{:?}", res.errors);
        assert_eq!(s.doc.studios[0].features.len(), 5);
        assert_eq!(res.bodies.len(), 1);
        let v = cad_kernel::mass_properties(&res.bodies[0].solid, 1.0).volume;
        let hole = std::f64::consts::PI * 64.0 * 20.0;
        assert!(v < 60.0 * 40.0 * 20.0 - hole + 1.0 && v > 40000.0, "volume {v}");
        assert!(!s.is_dirty());
    }
}
