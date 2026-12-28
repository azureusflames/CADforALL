//! Corner blends: all 12 edges of a box, unequal radii, setback, chamfer
//! corners, variable-radius fillets.
mod common;
use cad_core::{EdgeTag, FaceTag, Role};
use cad_geom::Surface;
use cad_kernel::*;
use common::*;
use std::f64::consts::PI;

fn rounded_box_volume(a: f64, b: f64, c: f64, r: f64) -> f64 {
    let (x, y, z) = (a - 2.0 * r, b - 2.0 * r, c - 2.0 * r);
    x * y * z + 2.0 * r * (x * y + y * z + x * z) + PI * r * r * (x + y + z) + 4.0 / 3.0 * PI * r * r * r
}

fn box_edge(b: &Solid, f1: u64, f2: u64) -> EdgeTag {
    let (a, c) = (FaceTag::new(1, Role::Primitive, f1, 0), FaceTag::new(1, Role::Primitive, f2, 0));
    b.edges.iter().find(|e| (e.tag.a == a && e.tag.b == c) || (e.tag.a == c && e.tag.b == a)).unwrap().tag
}

#[test]
fn box_all_edges_fillet() {
    let b = primitives::box_solid(1, 20.0, 30.0, 40.0).unwrap();
    let all: Vec<_> = b.edges.iter().map(|e| e.tag).collect();
    assert_eq!(all.len(), 12);
    let r = 3.0;
    let f = fillet(&b, 9, &all, r).unwrap();
    assert_valid(&f);
    let want = rounded_box_volume(20.0, 30.0, 40.0, r);
    assert!(rel_eq(f.volume(), want, 2e-3), "{} vs {want}", f.volume());
    let spheres = f.faces.iter().filter(|x| matches!(x.surface, Surface::Sphere { .. })).count();
    assert_eq!(spheres, 8);
    let cyl = f.faces.iter().filter(|x| matches!(x.surface, Surface::Cylinder { .. })).count();
    assert_eq!(cyl, 12);
    assert_eq!(f.faces.len(), 6 + 12 + 8);
    // Exact STEP stays valid.
    let rep = step_report(&f);
    assert_eq!(rep.exact_faces, rep.faces, "{:?}", rep.fallback);
}

#[test]
fn corner_unequal_radii_and_setback() {
    let b = primitives::box_solid(1, 20.0, 20.0, 20.0).unwrap();
    let es = [box_edge(&b, 1, 5), box_edge(&b, 2, 5), box_edge(&b, 1, 2)];
    let spec = FilletSpec { radius: 2.0, radius_points: vec![], smooth: false, setback: 1.5 };
    let f = fillet_with(&b, 9, &es, &spec).unwrap();
    assert_valid(&f);
    let base = fillet(&b, 9, &es, 2.0).unwrap();
    // A setback blend removes more material than the sphere corner but less
    // than the full edges' wedges.
    assert!(f.volume() < base.volume() && f.volume() > 8000.0 - 3.0 * 20.0 * 4.0, "{} {}", f.volume(), base.volume());
    // Unequal radii at the corner (variable radius 2 -> 3 along each edge,
    // so the ends meeting at the corner differ): general corner patch.
    let var = FilletSpec { radius: 2.0, radius_points: vec![(0.0, 2.0), (1.0, 3.0)], smooth: false, setback: 1.0 };
    let u = fillet_with(&b, 9, &es, &var).unwrap();
    assert_valid(&u);
    let big = fillet(&b, 9, &es, 3.0).unwrap();
    assert!(u.volume() < base.volume() && u.volume() > big.volume(), "{} {} {}", u.volume(), base.volume(), big.volume());
    assert!(u.faces.iter().any(|f| f.tag.role == Role::Fillet && f.tag.sub == 0 && matches!(f.surface, Surface::Faceted)));
    // Two filleted edges meeting at a sharp third edge: mitred, valid.
    let two = fillet(&b, 9, &es[..2], 2.0).unwrap();
    assert_valid(&two);
}

#[test]
fn chamfer_box_corner() {
    let b = primitives::box_solid(1, 20.0, 20.0, 20.0).unwrap();
    let es = [box_edge(&b, 1, 5), box_edge(&b, 2, 5), box_edge(&b, 1, 2)];
    let c = chamfer(&b, 9, &es, 2.0, 2.0).unwrap();
    assert_valid(&c);
    // Three edge prisms (2*2/2 * (20-2) each, trimmed at the setbacks) plus
    // the corner piece: removed = 3 * 2 * 18 + corner tetra-like 4/3 - ...
    let removed = b.volume() - c.volume();
    let want = 3.0 * 2.0 * 18.0 + 2.0 * 2.0 * 2.0 - 4.0 / 3.0;
    assert!(rel_eq(removed, want, 1e-6), "{removed} vs {want}");
    assert!(c.faces.iter().filter(|f| f.tag.role == Role::Chamfer && matches!(f.surface, Surface::Plane(_))).count() >= 4);
}

#[test]
fn variable_radius_fillet_volume() {
    let b = primitives::box_solid(1, 10.0, 20.0, 30.0).unwrap();
    let e = box_edge(&b, 1, 5); // length 20
    let spec = FilletSpec { radius: 1.0, radius_points: vec![(0.0, 1.0), (1.0, 3.0)], smooth: false, setback: 1.0 };
    let f = fillet_with(&b, 9, &[e], &spec).unwrap();
    assert_valid(&f);
    let removed = b.volume() - f.volume();
    let k = 1.0 - PI / 4.0;
    let (lo, hi) = (k * 1.0 * 20.0, k * 9.0 * 20.0);
    // Linear radius 1..3: integral of r^2 over the edge = 20 * 13/3.
    let want = k * 20.0 * 13.0 / 3.0;
    assert!(removed > lo && removed < hi, "{removed}");
    assert!(rel_eq(removed, want, 0.03), "{removed} vs {want}");
    let ff = f.face(FaceTag::new(9, Role::Fillet, e.hash64(), 0)).unwrap();
    assert!(matches!(ff.surface, Surface::Nurbs(_)));
}

#[test]
fn curved_face_three_edge_corner_and_stadium_tangent_chain() {
    use cad_core::{DVec2, DVec3, Plane};
    use cad_geom::{Curve2, Loop2, Region2, Segment2};

    // Half-cylinder: flat front face + curved cylindrical wall + flat top face meet at 3-edge corners.
    let semi = Region2 {
        outer: Loop2 {
            segments: vec![
                Segment2 { curve: Curve2::Line { a: DVec2::new(-20.0, 0.0), b: DVec2::new(20.0, 0.0) }, source: 1 },
                Segment2 {
                    curve: Curve2::Arc { center: DVec2::ZERO, radius: 20.0, start_angle: 0.0, end_angle: PI, ccw: true },
                    source: 2,
                },
            ],
        },
        holes: vec![],
    };
    let hc = extrude(1, &Plane::XY, &[semi], DVec3::Z, 0.0, 30.0, 0.0).unwrap();
    let top_tag = FaceTag::new(1, Role::EndCap, 0, 0);
    let front_tag = FaceTag::new(1, Role::Side, 1, 0);
    let edges: Vec<_> = hc
        .edges
        .iter()
        .filter(|e| e.tag.a == top_tag || e.tag.b == top_tag || e.tag.a == front_tag || e.tag.b == front_tag)
        .map(|e| e.tag)
        .collect();
    let filleted_hc = fillet(&hc, 2, &edges, 2.0).unwrap();
    assert_valid(&filleted_hc);

    // Stadium/slot: 2 straight segments + 2 semicircular arcs -> filleting top perimeter must yield 2 cylinders + 2 tori.
    let slot = Region2 {
        outer: Loop2 {
            segments: vec![
                Segment2 { curve: Curve2::Line { a: DVec2::new(-15.0, -10.0), b: DVec2::new(15.0, -10.0) }, source: 1 },
                Segment2 {
                    curve: Curve2::Arc { center: DVec2::new(15.0, 0.0), radius: 10.0, start_angle: -PI / 2.0, end_angle: PI / 2.0, ccw: true },
                    source: 2,
                },
                Segment2 { curve: Curve2::Line { a: DVec2::new(15.0, 10.0), b: DVec2::new(-15.0, 10.0) }, source: 3 },
                Segment2 {
                    curve: Curve2::Arc { center: DVec2::new(-15.0, 0.0), radius: 10.0, start_angle: PI / 2.0, end_angle: 1.5 * PI, ccw: true },
                    source: 4,
                },
            ],
        },
        holes: vec![],
    };
    let st = extrude(3, &Plane::XY, &[slot], DVec3::Z, 0.0, 15.0, 0.0).unwrap();
    let st_top = FaceTag::new(3, Role::EndCap, 0, 0);
    let top_edges: Vec<_> = st.edges.iter().filter(|e| e.tag.a == st_top || e.tag.b == st_top).map(|e| e.tag).collect();
    assert_eq!(top_edges.len(), 4);
    let st_f = fillet(&st, 4, &top_edges, 2.0).unwrap();
    assert_valid(&st_f);
    let fillet_faces: Vec<_> = st_f.faces.iter().filter(|f| f.tag.role == Role::Fillet).collect();
    assert_eq!(fillet_faces.len(), 4);
    assert_eq!(fillet_faces.iter().filter(|f| matches!(f.surface, Surface::Cylinder { .. })).count(), 2);
    assert_eq!(fillet_faces.iter().filter(|f| matches!(f.surface, Surface::Torus { .. })).count(), 2);
}
