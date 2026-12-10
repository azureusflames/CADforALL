//! Exact STEP export round trips (ADR-025): write with the kernel writer,
//! read back with cad-io's STEP importer, compare volume / watertightness /
//! surface types.

use cad_core::{DMat4, DVec3, FaceTag, Role};
use cad_kernel::*;
use std::f64::consts::PI;

struct Rt {
    text: String,
    volume: f64,
    watertight: bool,
    report: StepReport,
}

fn round_trip(name: &str, s: &Solid) -> Rt {
    let (text, log) = step_export_logged(&[(name, s)]);
    for l in &log {
        eprintln!("fallback: {l}");
    }
    let opts = cad_io::step::ImportOptions { relative_chord: 2e-5, chord_tol: None, angle_tol: 0.06 };
    let bodies = cad_io::step::read_with(&text, &opts).expect("re-import");
    assert_eq!(bodies.len(), 1);
    let m = bodies[0].world_mesh();
    let nf = text.matches("ADVANCED_FACE(").count().max(text.matches("FACE_SURFACE(").count());
    let mut per = vec![0usize; nf.max(1)];
    for &f in &m.face_ids {
        if (f as usize) < per.len() {
            per[f as usize] += 1;
        }
    }
    let empty: Vec<usize> = (0..per.len()).filter(|&i| per[i] == 0).collect();
    if !empty.is_empty() {
        eprintln!("{name}: faces not tessellated on re-import: {empty:?} of {nf}");
    }
    Rt { volume: m.volume(), watertight: is_watertight(&m), text, report: step_report(s) }
}

fn count(t: &str, e: &str) -> usize {
    t.matches(&format!("{e}(")).count()
}

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs()
}

#[test]
fn sphere_exact() {
    let s = primitives::sphere(1, 25.0).unwrap();
    let r = round_trip("sphere", &s);
    assert!(step_is_exact(&s), "{:?}", r.report);
    assert_eq!(count(&r.text, "ADVANCED_FACE"), 1);
    assert_eq!(count(&r.text, "SPHERICAL_SURFACE"), 1);
    let v = 4.0 / 3.0 * PI * 25f64.powi(3);
    assert!(rel(r.volume, v) < 5e-3, "volume {} vs {}", r.volume, v);
    assert!(r.watertight);
}

#[test]
fn torus_exact() {
    let s = primitives::torus(1, 20.0, 5.0).unwrap();
    let r = round_trip("torus", &s);
    assert!(step_is_exact(&s), "{:?}", r.report);
    assert_eq!(count(&r.text, "TOROIDAL_SURFACE"), 1);
    let v = 2.0 * PI * PI * 20.0 * 25.0;
    assert!(rel(r.volume, v) < 5e-3, "volume {} vs {}", r.volume, v);
    assert!(r.watertight);
}

fn cyl_z(id: u64, r: f64, z0: f64, h: f64) -> Solid {
    primitives::cylinder(id, r, h).unwrap().transformed(&DMat4::from_translation(DVec3::new(0.0, 0.0, z0)))
}

#[test]
fn sphere_minus_cylinder_exact() {
    let s = primitives::sphere(1, 25.0).unwrap();
    let d = boolean(&s, &cyl_z(2, 8.0, -40.0, 80.0), BoolOp::Difference).unwrap();
    let r = round_trip("sphere_hole", &d);
    assert!(step_is_exact(&d), "{:?}", r.report);
    assert_eq!(count(&r.text, "SPHERICAL_SURFACE"), 1);
    assert_eq!(count(&r.text, "CYLINDRICAL_SURFACE"), 1);
    let h = (25f64 * 25.0 - 64.0).sqrt();
    // Sphere minus the cylinder and its two caps (spherical caps of height 25 - h).
    let cap = |hh: f64| PI * hh * hh * (3.0 * 25.0 - hh) / 3.0;
    let v = 4.0 / 3.0 * PI * 25f64.powi(3) - PI * 64.0 * 2.0 * h - 2.0 * cap(25.0 - h);
    assert!(rel(r.volume, v) < 5e-3, "volume {} vs {}", r.volume, v);
    assert!(r.watertight);
}

#[test]
fn box_minus_cylinder_exact() {
    let b = primitives::box_solid(1, 40.0, 30.0, 20.0).unwrap();
    let d = boolean(&b, &cyl_z(2, 6.0, -5.0, 30.0), BoolOp::Difference).unwrap();
    let r = round_trip("box_hole", &d);
    assert!(step_is_exact(&d), "{:?}", r.report);
    assert_eq!(count(&r.text, "CYLINDRICAL_SURFACE"), 1);
    assert_eq!(count(&r.text, "PLANE"), 6);
    assert_eq!(count(&r.text, "B_SPLINE_CURVE_WITH_KNOTS"), 0);
    let v = 40.0 * 30.0 * 20.0 - PI * 36.0 * 20.0;
    assert!(rel(r.volume, v) < 5e-3, "volume {} vs {}", r.volume, v);
    assert!(r.watertight);
}

fn box_edge(b: &Solid, f1: u64, f2: u64) -> EdgeTag {
    let (a, c) = (FaceTag::new(1, Role::Primitive, f1, 0), FaceTag::new(1, Role::Primitive, f2, 0));
    b.edges.iter().find(|e| (e.tag.a == a && e.tag.b == c) || (e.tag.a == c && e.tag.b == a)).unwrap().tag
}

#[test]
fn filleted_box_exact() {
    // Three edges meeting at a corner: three fillet cylinders + a sphere octant.
    let b = primitives::box_solid(1, 10.0, 10.0, 10.0).unwrap();
    let es = [box_edge(&b, 1, 5), box_edge(&b, 2, 5), box_edge(&b, 1, 2)];
    let r = 2.0;
    let f = fillet(&b, 9, &es, r).unwrap();
    let rt = round_trip("fillet_box", &f);
    assert!(step_is_exact(&f), "{:?}", rt.report);
    assert_eq!(count(&rt.text, "SPHERICAL_SURFACE"), 1);
    assert_eq!(count(&rt.text, "CYLINDRICAL_SURFACE"), 3);
    let edge = (1.0 - PI / 4.0) * r * r;
    let v = 1000.0 - (3.0 * edge * (10.0 - r) + (r * r * r - PI / 6.0 * r * r * r));
    assert!(rel(rt.volume, v) < 5e-3, "volume {} vs {}", rt.volume, v);
    assert!(rt.watertight);
}

#[test]
fn filleted_cylinder_torus_exact() {
    let c = primitives::cylinder(1, 5.0, 10.0).unwrap();
    let top = FaceTag::new(1, Role::Primitive, 2, 0);
    let e = c.edges.iter().find(|e| e.tag.a == top || e.tag.b == top).unwrap().tag;
    let f = fillet(&c, 9, &[e], 1.0).unwrap();
    let rt = round_trip("fillet_cyl", &f);
    assert!(step_is_exact(&f), "{:?}", rt.report);
    assert_eq!(count(&rt.text, "TOROIDAL_SURFACE"), 1);
    assert!(rel(rt.volume, f.volume()) < 5e-3, "volume {} vs {}", rt.volume, f.volume());
    assert!(rt.watertight);
}

#[test]
fn oblique_cut_gives_ellipse() {
    let c = primitives::cylinder(1, 10.0, 40.0).unwrap();
    let cutter = primitives::box_solid(2, 60.0, 60.0, 60.0).unwrap().transformed(
        &(DMat4::from_translation(DVec3::new(0.0, 0.0, 25.0)) * DMat4::from_rotation_x(0.5)),
    );
    let d = boolean(&c, &cutter, BoolOp::Difference).unwrap();
    let r = round_trip("cut_cyl", &d);
    assert!(step_is_exact(&d), "{:?}", r.report);
    assert!(count(&r.text, "ELLIPSE") >= 1);
    assert!(r.watertight);
}
