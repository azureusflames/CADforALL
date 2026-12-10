//! SplitForPrint: cuts into pieces that fit a bed, dowel holes on both
//! sides of the cut, pins as separate parts.

use cad_model::feature::*;
use cad_model::*;

fn bar(s: &mut Session) -> (ItemId, BodyId) {
    let st = s.doc.studios[0].id;
    let shape = PrimitiveShape::Box { x: Expr::new("300 mm"), y: Expr::new("40 mm"), z: Expr::new("20 mm") };
    let id = s.add_feature(st, FeatureKind::Primitive(PrimitiveFeature { shape, plane: PlaneRef::Top, op: BodyOp::new(OpKind::New) }), None).unwrap();
    (st, BodyId(id.0))
}

#[test]
fn split_with_dowels() {
    let mut s = Session::default();
    let (st, b) = bar(&mut s);
    let v0 = s.result(st).unwrap().bodies[0].solid.volume();
    let f = SplitForPrintFeature {
        bodies: vec![b],
        cuts: vec![PrintCut { normal: [1.0, 0.0, 0.0], offset: Expr::new("0 mm") }],
        dowels: Some(DowelDef::default()),
    };
    s.add_feature(st, FeatureKind::SplitForPrint(f), None).unwrap();
    let res = s.result(st).unwrap();
    assert!(res.errors.is_empty(), "{:?}", res.errors);
    let pieces: Vec<_> = res.bodies.iter().filter(|b| !b.name.starts_with("Dowel")).collect();
    let pins: Vec<_> = res.bodies.iter().filter(|b| b.name.starts_with("Dowel")).collect();
    assert_eq!(pieces.len(), 2);
    assert_eq!(pins.len(), 2, "40 x 20 cut has room for two Ø4 dowels");
    for p in &pieces {
        assert!(cad_kernel::is_watertight(&p.solid.mesh));
        assert!(p.solid.bbox().size().x <= 150.0 + 1e-6);
    }
    // holes: Ø4.3, 6.15 mm deep, two per piece
    let hole = std::f64::consts::PI * 2.15f64.powi(2) * 6.15;
    let vp: f64 = pieces.iter().map(|p| p.solid.volume()).sum();
    assert!((v0 - vp - 4.0 * hole).abs() < 0.02 * 4.0 * hole + 1.0, "{v0} {vp} {}", 4.0 * hole);
    let pin = std::f64::consts::PI * 4.0 * 12.0;
    for p in &pins {
        assert!((p.solid.volume() - pin).abs() < 0.03 * pin);
    }
}

#[test]
fn split_without_dowels_three_pieces() {
    let mut s = Session::default();
    let (st, b) = bar(&mut s);
    let cuts = vec![PrintCut { normal: [1.0, 0.0, 0.0], offset: Expr::new("-50 mm") }, PrintCut { normal: [1.0, 0.0, 0.0], offset: Expr::new("50 mm") }];
    s.add_feature(st, FeatureKind::SplitForPrint(SplitForPrintFeature { bodies: vec![b], cuts, dowels: None }), None).unwrap();
    let res = s.result(st).unwrap();
    assert!(res.errors.is_empty(), "{:?}", res.errors);
    assert_eq!(res.bodies.len(), 3);
    for b in &res.bodies {
        let mut tags: Vec<_> = b.solid.faces.iter().map(|f| f.tag).collect();
        let n = tags.len();
        tags.sort_by_key(|t| t.hash64());
        tags.dedup();
        assert_eq!(tags.len(), n, "face tags unique within each piece");
    }
    // the middle piece has both cut faces
    assert!(res.bodies.iter().any(|b| b.solid.faces.iter().filter(|f| f.tag.role == cad_core::Role::Split).count() == 2));
}
