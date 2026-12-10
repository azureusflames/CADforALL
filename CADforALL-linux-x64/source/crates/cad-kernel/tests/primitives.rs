mod common;
use cad_core::{DMat4, DVec3, FaceTag, Role};
use cad_geom::Surface;
use cad_kernel::primitives::*;
use common::*;
use std::f64::consts::PI;

#[test]
fn box_dims_and_tags() {
    let b = box_solid(2, 4.0, 6.0, 8.0).unwrap();
    assert_valid(&b);
    assert!(rel_eq(b.volume(), 192.0, 1e-12));
    let bb = b.bbox();
    assert!(bb.min.abs_diff_eq(DVec3::new(-2.0, -3.0, 0.0), 1e-12));
    assert!(bb.max.abs_diff_eq(DVec3::new(2.0, 3.0, 8.0), 1e-12));
    for i in 0..6 {
        assert!(b.face(FaceTag::new(2, Role::Primitive, i, 0)).is_some(), "face {i}");
    }
    let top = b.face(FaceTag::new(2, Role::Primitive, 5, 0)).unwrap();
    let n = top.outward_normal_at(DVec3::new(0.0, 0.0, 8.0)).unwrap();
    assert!(n.abs_diff_eq(DVec3::Z, 1e-12));
}

#[test]
fn round_primitives_volumes() {
    let c = cylinder(1, 2.0, 5.0).unwrap();
    assert_valid(&c);
    assert!(rel_eq(c.volume(), PI * 20.0, 3e-3));
    assert_eq!(c.faces.len(), 3);
    let k = cone(1, 3.0, 1.0, 4.0).unwrap();
    assert_valid(&k);
    assert!(rel_eq(k.volume(), PI * 4.0 / 3.0 * (9.0 + 1.0 + 3.0), 4e-3));
    let k0 = cone(1, 3.0, 0.0, 4.0).unwrap();
    assert_valid(&k0);
    assert_eq!(k0.faces.len(), 2);
    let s = sphere(1, 2.0).unwrap();
    assert_valid(&s);
    assert!(rel_eq(s.volume(), 4.0 / 3.0 * PI * 8.0, 6e-3));
    assert!(matches!(s.faces[0].surface, Surface::Sphere { .. }));
    let t = torus(1, 4.0, 1.0).unwrap();
    assert_valid(&t);
    assert!(rel_eq(t.volume(), 2.0 * PI * PI * 4.0, 6e-3));
    assert!(box_solid(1, 0.0, 1.0, 1.0).is_err());
    assert!(torus(1, 1.0, 2.0).is_err());
}

#[test]
fn transformed_keeps_tags_and_surfaces() {
    let c = cylinder(1, 2.0, 5.0).unwrap();
    let m = DMat4::from_translation(DVec3::new(10.0, 0.0, 0.0)) * DMat4::from_rotation_x(PI / 2.0);
    let t = c.transformed(&m);
    assert_valid(&t);
    assert!(rel_eq(t.volume(), c.volume(), 1e-9));
    let side = t.face(FaceTag::new(1, Role::Primitive, 0, 0)).unwrap();
    match &side.surface {
        Surface::Cylinder { axis, radius, .. } => {
            assert!((radius - 2.0).abs() < 1e-12);
            assert!(axis.dir.abs_diff_eq(DVec3::NEG_Y, 1e-12));
        }
        s => panic!("{s:?}"),
    }
    let ser = serde_json::to_string(&t).unwrap();
    let back: cad_kernel::Solid = serde_json::from_str(&ser).unwrap();
    assert_eq!(back.faces.len(), t.faces.len());
}
