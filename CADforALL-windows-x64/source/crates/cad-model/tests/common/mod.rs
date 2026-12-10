#![allow(dead_code)]
use cad_core::DVec2;
use cad_model::feature::*;
use cad_model::*;
use cad_sketch::{ConstraintKind, Sketch};

/// Rectangle sketch whose width is driven by an expression.
pub fn rect_sketch(w_expr: &str, h: f64) -> Sketch {
    let mut sk = Sketch::default();
    let lines = cad_sketch::ops::rectangle(&mut sk, DVec2::ZERO, DVec2::new(10.0, h));
    sk.add_dimension_expr(ConstraintKind::Length { line: lines[0] }, w_expr, 10.0);
    sk
}

pub fn first_region(s: &Session, studio: ItemId, sketch: FeatureId) -> RegionRef {
    let r = s.result(studio).unwrap().sketches.get(&sketch).expect("sketch solved");
    assert!(!r.regions.is_empty(), "sketch has no regions");
    RegionRef { sketch, region: r.regions[0].id }
}

pub fn extrude(regions: Vec<RegionRef>, depth: &str, op: OpKind) -> FeatureKind {
    FeatureKind::Extrude(ExtrudeFeature {
        regions,
        faces: vec![],
        end: EndCondition::Blind(Expr::new(depth)),
        second: None,
        flip: false,
        draft: None,
        op: BodyOp::new(op),
    })
}

pub fn volume(s: &Session, studio: ItemId) -> f64 {
    s.result(studio).unwrap().bodies.iter().map(|b| cad_kernel::mass_properties(&b.solid, 1.0).volume).sum()
}
