use super::bed::plan_split;
use super::dowel::dowel_positions;
use super::features::{small_features, SmallKind};
use super::frame::{rotation_matrix, rotation_to_z};
use super::orient::rank_orientations;
use super::overhang::{overhang_map, OverhangClass};
use super::summary::summary;
use super::thickness::thickness_map;
use super::PrintSettings;
use cad_core::{DMat4, DVec3, Plane};
use cad_mesh::primitives::{cuboid, cylinder};
use cad_mesh::{boolean, BoolOp, Mesh};

fn t_shape() -> Mesh {
    let stem = cuboid(DVec3::new(-5.0, -5.0, 0.0), DVec3::new(5.0, 5.0, 20.0));
    let bar = cuboid(DVec3::new(-20.0, -5.0, 20.0), DVec3::new(20.0, 5.0, 25.0));
    boolean(&stem, &bar, BoolOp::Union).unwrap()
}

fn class_area(m: &Mesh, cls: &[OverhangClass], k: OverhangClass) -> f64 {
    (0..m.triangles.len()).filter(|&i| cls[i] == k).map(|i| {
        let [a, b, c] = m.triangle(i);
        (b - a).cross(c - a).length() * 0.5
    }).sum()
}

#[test]
fn t_shape_overhangs() {
    let m = t_shape();
    let o = overhang_map(&m, DVec3::Z, 45.0);
    // the two arms of the bar hang 15 mm out over 10 mm depth each
    assert!((class_area(&m, &o.class, OverhangClass::Flat) - 300.0).abs() < 1e-6);
    assert!((o.bed_area - 100.0).abs() < 1e-6);
    assert!((o.support_area - 300.0).abs() < 1e-6);
    assert_eq!(class_area(&m, &o.class, OverhangClass::Overhang), 0.0);
    // upside down: the bar's top lies on the bed, the stem's end is a flat underside? no — it faces up now
    let o = overhang_map(&m, -DVec3::Z, 45.0);
    assert!((o.bed_area - 400.0).abs() < 1e-6);
    assert!(o.support_area < 1e-9, "T upside down needs no support: {}", o.support_area);
}

#[test]
fn leaning_faces_use_the_threshold() {
    // wedge: a 60° overhang (30° from horizontal) on one side
    let m = cad_mesh::primitives::frustum(DVec3::ZERO, 5.0, 15.0, 10.0, 64); // flares out: 45° walls
    let strict = overhang_map(&m, DVec3::Z, 40.0);
    let lax = overhang_map(&m, DVec3::Z, 50.0);
    assert!(class_area(&m, &strict.class, OverhangClass::Overhang) > 100.0);
    assert_eq!(class_area(&m, &lax.class, OverhangClass::Overhang), 0.0);
}

#[test]
fn thin_plate_flagged_thick_not() {
    let thin = cuboid(DVec3::ZERO, DVec3::new(30.0, 20.0, 0.5));
    let t = thickness_map(&thin, 0.8);
    assert!((t.min_thickness.unwrap() - 0.5).abs() < 1e-9);
    assert!(t.thin_area > 0.9 * 1200.0, "both big faces are thin: {}", t.thin_area);
    let thick = cuboid(DVec3::ZERO, DVec3::new(30.0, 20.0, 2.0));
    let t = thickness_map(&thick, 0.8);
    assert_eq!(t.thin_triangles, 0);
    assert!((t.min_thickness.unwrap() - 2.0).abs() < 1e-9);
    // a 2 mm plate with a 0.5 mm deep pocket floor left: only the pocket is thin
    let pocket = cuboid(DVec3::new(10.0, 5.0, 0.5), DVec3::new(20.0, 15.0, 3.0));
    let m = boolean(&thick, &pocket, BoolOp::Difference).unwrap();
    let t = thickness_map(&m, 0.8);
    assert!(t.thin_area > 150.0 && t.thin_area < 260.0, "pocket floor + its underside ≈ 200 mm²: {}", t.thin_area);
}

#[test]
fn orientation_picks_the_flat_face() {
    // 60 x 40 x 6 plate with a Ø10 x 20 boss on top: lay the plate's bottom on the bed
    let plate = cuboid(DVec3::new(-30.0, -20.0, 0.0), DVec3::new(30.0, 20.0, 6.0));
    let boss = cylinder(DVec3::new(0.0, 0.0, 5.0), 5.0, 21.0, 48);
    let m = boolean(&plate, &boss, BoolOp::Union).unwrap();
    // tilt it so no axis-aligned candidate is the answer by accident
    let tilt = DMat4::from_rotation_x(0.7) * DMat4::from_rotation_y(-0.4);
    let m = m.transformed(&tilt);
    let r = rank_orientations(&m, &PrintSettings::default());
    let want = tilt.transform_vector3(DVec3::Z);
    assert!(r[0].up.dot(want) > 0.999, "best {:?} ({})", r[0].up, r[0].label);
    assert!(r[0].face_id.is_some());
    assert!(r[0].support_area < 1e-6);
}

#[test]
fn rotation_brings_up_to_z() {
    for up in [DVec3::X, -DVec3::Y, DVec3::new(0.3, -0.5, 0.8).normalize(), -DVec3::Z, DVec3::new(-0.6, 0.0, -0.8)] {
        let r = rotation_matrix(up);
        assert!(r.transform_vector3(up).distance(DVec3::Z) < 1e-12, "{up:?}");
        let (a, b) = rotation_to_z(up);
        assert!(a.is_finite() && b.is_finite());
    }
}

#[test]
fn split_pieces_fit_the_bed() {
    let m = cuboid(DVec3::ZERO, DVec3::new(500.0, 100.0, 40.0));
    let s = PrintSettings::default();
    let plan = plan_split(&m, DVec3::Z, s.bed, s.bed_margin);
    assert!(!plan.fits);
    assert_eq!(plan.pieces, 3);
    let mut cuts: Vec<f64> = plan.planes.iter().map(|p| p.offset).collect();
    cuts.sort_by(f64::total_cmp);
    let mut edges = vec![0.0];
    edges.extend(cuts);
    edges.push(500.0);
    for w in edges.windows(2) {
        assert!(w[1] - w[0] <= s.bed[0] - 2.0 * s.bed_margin + 1e-9, "piece {}", w[1] - w[0]);
    }
    let small = cuboid(DVec3::ZERO, DVec3::new(100.0, 100.0, 40.0));
    assert!(plan_split(&small, DVec3::Z, s.bed, s.bed_margin).fits);
}

#[test]
fn split_prefers_the_narrow_neck() {
    // dumbbell: two 100 mm blocks joined by a thin neck; the cut should land in the neck
    let a = cuboid(DVec3::new(0.0, 0.0, 0.0), DVec3::new(120.0, 60.0, 20.0));
    let b = cuboid(DVec3::new(140.0, 0.0, 0.0), DVec3::new(260.0, 60.0, 20.0));
    let neck = cuboid(DVec3::new(110.0, 25.0, 5.0), DVec3::new(150.0, 35.0, 15.0));
    let m = boolean(&boolean(&a, &b, BoolOp::Union).unwrap(), &neck, BoolOp::Union).unwrap();
    let plan = plan_split(&m, DVec3::Z, [200.0, 200.0, 200.0], 2.0);
    assert_eq!(plan.planes.len(), 1);
    let x = plan.planes[0].offset;
    assert!((120.0..=140.0).contains(&x), "cut at {x}");
    assert!((plan.planes[0].section_area - 100.0).abs() < 1e-6);
}

#[test]
fn dowels_land_inside_with_clearance() {
    let m = cuboid(DVec3::ZERO, DVec3::new(40.0, 20.0, 30.0));
    let pl = Plane::from_normal(DVec3::new(0.0, 0.0, 15.0), DVec3::Z);
    let d = dowel_positions(&m, &pl, 2.15, 1.6, 2);
    assert_eq!(d.len(), 2);
    for p in &d {
        assert!(p.x >= 3.75 && p.x <= 36.25 && p.y >= 3.75 && p.y <= 16.25, "{p:?}");
        assert!((p.z - 15.0).abs() < 1e-9);
    }
    assert!(d[0].distance(d[1]) > 20.0);
    // a 6 mm wide wall only has room for one, a 4 mm wall none
    let thin = cuboid(DVec3::ZERO, DVec3::new(10.0, 8.0, 30.0));
    assert_eq!(dowel_positions(&thin, &pl, 2.15, 1.6, 2).len(), 1);
    let thinner = cuboid(DVec3::ZERO, DVec3::new(40.0, 4.0, 30.0));
    assert!(dowel_positions(&thinner, &pl, 2.15, 1.6, 2).is_empty());
}

#[test]
fn summary_reports_filament_and_health() {
    let m = cuboid(DVec3::ZERO, DVec3::new(10.0, 10.0, 10.0));
    let s = summary(&m, &PrintSettings::default());
    assert!((s.volume - 1000.0).abs() < 1e-9);
    assert!((s.filament_g - 1.24).abs() < 1e-9);
    let len = 1000.0 / (std::f64::consts::PI * 0.875 * 0.875) / 1000.0;
    assert!((s.filament_m - len).abs() < 1e-9);
    assert!(s.watertight && s.manifold && s.fits_bed);
    assert_eq!(s.shells, 1);
    let mut open = m.clone();
    open.triangles.pop();
    open.face_ids.pop();
    assert!(!summary(&open, &PrintSettings::default()).watertight);
}

#[test]
fn small_holes_found_on_brep() {
    let b = cad_kernel::primitives::box_solid(1, 20.0, 20.0, 5.0).unwrap();
    let mut s = b;
    for (k, (x, r)) in [(-5.0, 0.6), (5.0, 3.0)].into_iter().enumerate() {
        let c = cad_kernel::primitives::cylinder(10 + k as u64, r, 10.0).unwrap().transformed(&DMat4::from_translation(DVec3::new(x, 0.0, -2.0)));
        s = cad_kernel::boolean(&s, &c, BoolOp::Difference).unwrap();
    }
    let pin = cad_kernel::primitives::cylinder(20, 0.5, 4.0).unwrap().transformed(&DMat4::from_translation(DVec3::new(0.0, 6.0, 4.9)));
    let s = cad_kernel::boolean(&s, &pin, BoolOp::Union).unwrap();
    let f = small_features(&s, 2.0, 2.0);
    assert_eq!(f.iter().filter(|x| x.kind == SmallKind::Hole).count(), 1, "{f:?}");
    assert!(f.iter().any(|x| x.kind == SmallKind::Hole && (x.diameter - 1.2).abs() < 1e-9));
    assert!(f.iter().any(|x| x.kind == SmallKind::Pin && (x.diameter - 1.0).abs() < 1e-9), "{f:?}");
}
