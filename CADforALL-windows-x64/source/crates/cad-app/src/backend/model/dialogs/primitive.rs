//! Primitive solids (box, cylinder, cone, sphere, torus) on a plane.

use super::fields::*;
use super::Built;
use crate::icons::Icon;
use crate::scene::pick_result::SelectKind::*;
use crate::ui::widgets::dialog::{FeatureDialog, QuantityKind};
use cad_model::feature::{PrimitiveFeature, PrimitiveShape};
use cad_model::{FeatureKind, PlaneRef, Selection};

const SHAPES: &[&str] = &["Box", "Cylinder", "Cone", "Sphere", "Torus"];
/// Quantity fields visible per shape.
const SHAPE_FIELDS: [&[&str]; 5] = [&["x", "y", "z"], &["radius", "height"], &["r1", "r2", "height"], &["radius"], &["major", "minor"]];
const ALL_FIELDS: &[&str] = &["x", "y", "z", "radius", "height", "r1", "r2", "major", "minor"];

pub fn dialog() -> FeatureDialog {
    use QuantityKind::Length as L;
    let d = FeatureDialog::new("primitive", "Primitive", Icon::Body);
    let d = with_op(d)
        .choice("shape", "Shape", SHAPES)
        .selection("plane", "Placement plane (empty = Top)", &[Plane, Face], Some(1))
        .optional()
        .quantity("x", "Length (X)", L, "20 mm")
        .quantity("y", "Width (Y)", L, "20 mm")
        .quantity("z", "Height (Z)", L, "20 mm")
        .quantity("radius", "Radius", L, "10 mm")
        .quantity("r1", "Bottom radius", L, "10 mm")
        .quantity("r2", "Top radius", L, "5 mm")
        .quantity("height", "Height", L, "20 mm")
        .quantity("major", "Major radius", L, "20 mm")
        .quantity("minor", "Minor radius", L, "5 mm");
    with_targets(d)
}

pub fn build(prefill: Option<&FeatureKind>, pre: &[Selection], _ctx: &ConvCtx) -> Built {
    let mut d = dialog();
    let mut refs = FieldRefs::new();
    if let Some(FeatureKind::Primitive(f)) = prefill {
        let (i, vals): (usize, Vec<(&str, &cad_model::Expr)>) = match &f.shape {
            PrimitiveShape::Box { x, y, z } => (0, vec![("x", x), ("y", y), ("z", z)]),
            PrimitiveShape::Cylinder { radius, height } => (1, vec![("radius", radius), ("height", height)]),
            PrimitiveShape::Cone { r1, r2, height } => (2, vec![("r1", r1), ("r2", r2), ("height", height)]),
            PrimitiveShape::Sphere { radius } => (3, vec![("radius", radius)]),
            PrimitiveShape::Torus { major, minor } => (4, vec![("major", major), ("minor", minor)]),
        };
        set_choice(&mut d, "shape", i);
        for (k, e) in vals {
            set_expr(&mut d, k, e);
        }
        if f.plane != PlaneRef::Top {
            refs.insert("plane".into(), vec![plane_sel(&f.plane)]);
        }
        set_choice(&mut d, "op", op_index(f.op.kind));
        refs.insert("targets".into(), body_sels(&f.op.targets));
    } else {
        refs.insert("plane".into(), pre_filter(pre, |s| matches!(s, Selection::Plane(_))).into_iter().take(1).collect());
    }
    Built { dialog: d, refs }
}

pub fn refresh(d: &mut FeatureDialog) {
    let shown = SHAPE_FIELDS[choice(d, "shape").min(4)];
    for k in ALL_FIELDS {
        set_visible(d, k, shown.contains(k));
    }
    refresh_targets(d);
}

pub fn to_kind(d: &FeatureDialog, r: &FieldRefs, _ctx: &ConvCtx) -> Result<FeatureKind, String> {
    let e = |k| expr(d, k);
    let shape = match choice(d, "shape") {
        0 => PrimitiveShape::Box { x: e("x")?, y: e("y")?, z: e("z")? },
        1 => PrimitiveShape::Cylinder { radius: e("radius")?, height: e("height")? },
        2 => PrimitiveShape::Cone { r1: e("r1")?, r2: e("r2")?, height: e("height")? },
        3 => PrimitiveShape::Sphere { radius: e("radius")? },
        _ => PrimitiveShape::Torus { major: e("major")?, minor: e("minor")? },
    };
    let plane = plane(refs(r, "plane")).unwrap_or(PlaneRef::Top);
    Ok(FeatureKind::Primitive(PrimitiveFeature { shape, plane, op: read_op(d, r) }))
}
