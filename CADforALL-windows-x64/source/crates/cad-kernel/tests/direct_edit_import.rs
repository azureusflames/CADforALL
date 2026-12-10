//! Direct edits on imported (mesh-derived) bodies, bosses, blind holes and
//! exact STEP export of the results.
mod common;
use cad_core::{DMat4, DVec3, FaceTag, Plane, Role};
use cad_geom::{Region2, Surface};
use cad_kernel::*;
use common::*;
use std::f64::consts::PI;

fn imported_box_hole() -> Solid {
    let text = include_str!("../../cad-io/src/step/import/fixtures/box_hole.step");
    let bodies = cad_io::step::import::read(text).unwrap();
    from_mesh(7, &bodies[0].world_mesh())
}

fn face_where(s: &Solid, pred: impl Fn(&Face, DVec3) -> bool) -> FaceTag {
    s.faces
        .iter()
        .enumerate()
        .find(|(i, f)| {
            let c = s.mesh.face_ids.iter().position(|x| *x as usize == *i).map(|t| s.mesh.triangle(t)[0]).unwrap();
            pred(f, c)
        })
        .unwrap()
        .1
        .tag
}

#[test]
fn edits_on_imported_step_body() {
    let s = imported_box_hole();
    assert_valid(&s);
    let v0 = s.volume();
    let top = face_where(&s, |f, c| matches!(&f.surface, Surface::Plane(p) if p.normal.z.abs() > 0.99) && c.z > 19.0);
    let hole = face_where(&s, |f, _| matches!(f.surface, Surface::Faceted));
    // Offset the top face up by 5 mm.
    let o = offset_faces(&s, 8, &[top], 5.0).unwrap();
    assert_valid(&o);
    assert!(rel_eq(o.volume(), v0 * 25.0 / 20.0, 1e-4), "{} vs {}", o.volume(), v0 * 1.25);
    // Delete the (faceted) hole: heals to the full block.
    let d = delete_faces(&s, 8, &[hole]).unwrap();
    assert_valid(&d);
    assert!(rel_eq(d.volume(), 40.0 * 40.0 * 20.0, 1e-9), "{}", d.volume());
    // Offset the faceted hole wall inward (grow the hole by 1 mm).
    let g = offset_faces(&s, 8, &[hole], -1.0).unwrap();
    assert_valid(&g);
    let want = 32000.0 - PI * 36.0 * 20.0;
    assert!(rel_eq(g.volume(), want, 5e-3), "{} vs {want}", g.volume());
    // Move the hole.
    let m = move_faces(&s, 8, &[hole], DMat4::from_translation(DVec3::new(-6.0, 4.0, 0.0))).unwrap();
    assert_valid(&m);
    assert!(rel_eq(m.volume(), v0, 1e-9));
    let tags = |x: &Solid| {
        let mut t: Vec<_> = x.faces.iter().map(|f| f.tag).collect();
        t.sort();
        t
    };
    assert_eq!(tags(&o), tags(&s));
    assert_eq!(tags(&m), tags(&s));
}

/// 30 x 30 x 5 plate with a cylindrical boss r=5, h=8 on top at (15, 15).
fn plate_with_boss() -> Solid {
    let plate = extrude(1, &Plane::XY, &[rect(0.0, 0.0, 30.0, 30.0)], DVec3::Z, 0.0, 5.0, 0.0).unwrap();
    let boss = extrude(2, &Plane::XY, &[circle(15.0, 15.0, 5.0)], DVec3::Z, 5.0, 13.0, 0.0).unwrap();
    boolean(&plate, &boss, BoolOp::Union).unwrap()
}

#[test]
fn boss_move_offset_delete() {
    if !booleans_available() {
        return;
    }
    let s = plate_with_boss();
    let boss: Vec<FaceTag> = s.faces.iter().filter(|f| f.tag.feature == 2).map(|f| f.tag).collect();
    assert_eq!(boss.len(), 2, "boss side + top");
    let v0 = s.volume();
    let m = move_faces(&s, 3, &boss, DMat4::from_translation(DVec3::new(6.0, 0.0, 2.0))).unwrap();
    assert_valid(&m);
    let boss_v = v0 - 4500.0;
    // Moving up by 2 lengthens the boss by 2 (side stretches down to the plate).
    assert!(rel_eq(m.volume() - 4500.0, boss_v * 10.0 / 8.0, 1e-4), "{}", m.volume());
    let side = boss.iter().copied().find(|t| matches!(s.face(*t).unwrap().surface, Surface::Cylinder { .. })).unwrap();
    let o = offset_faces(&s, 3, &[side], 1.0).unwrap();
    assert_valid(&o);
    assert!(rel_eq(o.volume() - 4500.0, boss_v * 36.0 / 25.0, 1e-3));
    let d = delete_faces(&s, 3, &boss).unwrap();
    assert_valid(&d);
    assert!(rel_eq(d.volume(), 4500.0, 1e-9), "{}", d.volume());
}

#[test]
fn blind_hole_delete_and_step_export() {
    if !booleans_available() {
        return;
    }
    let block = primitives::box_solid(1, 30.0, 30.0, 10.0).unwrap();
    let tool = extrude(2, &Plane::XY, &[circle(0.0, 0.0, 4.0)], DVec3::Z, 4.0, 12.0, 0.0).unwrap();
    let s = boolean(&block, &tool, BoolOp::Difference).unwrap();
    let hole: Vec<FaceTag> = s.faces.iter().filter(|f| f.tag.feature == 2).map(|f| f.tag).collect();
    assert_eq!(hole.len(), 2);
    let d = delete_faces(&s, 3, &hole).unwrap();
    assert_valid(&d);
    assert!(rel_eq(d.volume(), 9000.0, 1e-9));
    // Offset the hole wall and check the STEP export stays exact.
    let side = hole.iter().copied().find(|t| matches!(s.face(*t).unwrap().surface, Surface::Cylinder { .. })).unwrap();
    let o = offset_faces(&s, 3, &[side], -1.0).unwrap();
    let rep = step_report(&o);
    assert_eq!(rep.exact_faces, rep.faces, "faceted fallback: {:?}", rep.fallback);
    let text = step_export_solid("o", &o);
    let back = cad_io::step::import::read(&text).unwrap();
    let vb = back[0].world_mesh().volume();
    assert!(rel_eq(vb, o.volume(), 5e-3), "{vb} vs {}", o.volume());
}

#[test]
fn heal_reports_unhealable() {
    // Deleting the side of a plain cylinder leaves two caps that never meet.
    let c = primitives::cylinder(1, 5.0, 10.0).unwrap();
    let side = c.faces.iter().find(|f| matches!(f.surface, Surface::Cylinder { .. })).unwrap().tag;
    let e = delete_faces(&c, 2, &[side]).unwrap_err();
    assert!(e.to_string().contains("heal"), "{e}");
    let _ = Region2 { outer: rect_loop(0.0, 0.0, 1.0, 1.0, 1), holes: vec![] };
    let _ = Role::Fillet;
}
