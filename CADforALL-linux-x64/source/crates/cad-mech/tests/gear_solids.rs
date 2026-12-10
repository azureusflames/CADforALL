//! Every gear type builds a watertight solid with plausible volume.

use cad_mech::build::build_gear;
use cad_mech::gear::{part, GearDims};
use cad_mech::{GearSpec, GearType, Hub};
use std::time::Instant;

fn spec(kind: GearType) -> GearSpec {
    GearSpec { kind, ..GearSpec::default() }
}

fn check(s: &GearSpec) -> cad_kernel::Solid {
    let t = Instant::now();
    let solid = build_gear(7, s).unwrap_or_else(|e| panic!("{:?}: {e}", s.kind));
    let open = cad_kernel::open_edge_count(&solid.mesh);
    assert_eq!(open, 0, "{:?} has {open} open edges", s.kind);
    assert!(solid.volume() > 0.0, "{:?}", s.kind);
    eprintln!("{:?}: {} tris, {} faces, {:.0} ms", s.kind, solid.mesh.triangles.len(), solid.faces.len(), t.elapsed().as_secs_f64() * 1e3);
    solid
}

#[test]
fn spur_volume_close_to_pitch_cylinder() {
    let s = spec(GearType::Spur);
    let solid = check(&s);
    let d = GearDims::of(&s);
    // Gear area ≈ π r_pitch² (teeth above and spaces below balance roughly).
    let pitch_cyl = std::f64::consts::PI * (d.pitch_diameter / 2.0).powi(2) * s.face_width;
    let v = solid.volume();
    assert!(v > 0.9 * pitch_cyl && v < 1.05 * pitch_cyl, "{v} vs {pitch_cyl}");
    let bb = solid.bbox();
    assert!((bb.max.x - d.outside_diameter / 2.0).abs() < 0.01, "{:?}", bb);
    // Tooth faces are tagged per tooth.
    let flanks = solid.faces.iter().filter(|f| part::decode(f.tag.index).is_some_and(|(_, p)| p == part::UPPER_FLANK)).count();
    assert_eq!(flanks, 24);
}

#[test]
fn every_type_is_watertight() {
    for kind in GearType::ALL {
        let s = spec(kind);
        let solid = check(&s);
        assert!(solid.faces.len() > 3);
    }
}

#[test]
fn low_tooth_count_and_hub() {
    let s = GearSpec { teeth: 9, bore: cad_mech::Bore::default(), hub: Some(Hub { diameter: 10.0, length: 5.0 }), ..GearSpec::default() };
    let solid = check(&s);
    assert!(solid.bbox().min.z < -4.9);
    let s2 = GearSpec { hub: Some(Hub { diameter: 30.0, length: 8.0 }), ..GearSpec::default() };
    let solid2 = check(&s2);
    assert!(solid2.bbox().min.z < -7.9);
}

#[test]
fn z40_regenerates_quickly() {
    let s = GearSpec { kind: GearType::Helical, teeth: 40, ..GearSpec::default() };
    let t = Instant::now();
    check(&s);
    let dt = t.elapsed().as_secs_f64();
    // Generous bound for debug-ish test builds; release is several times faster.
    assert!(dt < 5.0, "{dt}");
}

#[test]
fn options_build_watertight() {
    use cad_mech::gear::{spline::find_spline, TipRelief};
    let bevel_spiral = GearSpec { kind: GearType::Bevel, spiral_angle: 30f64.to_radians(), ..GearSpec::default() };
    let s = check(&bevel_spiral);
    // Back cone face exists and the back face is not planar.
    assert!(s.faces.iter().any(|f| f.tag.index == cad_mech::gear::source::BACK_CONE));
    let bevel_hub = GearSpec { kind: GearType::Bevel, hub: Some(Hub { diameter: 20.0, length: 6.0 }), ..GearSpec::default() };
    check(&bevel_hub);
    let internal = check(&spec(GearType::Internal));
    let rounds = internal.faces.iter().filter(|f| part::decode(f.tag.index).is_some_and(|(_, p)| p == part::LOWER_TIP_ROUND)).count();
    assert_eq!(rounds, 24, "internal root fillets");
    for name in ["6x23x26", "W25x1.25x18"] {
        let g = GearSpec { teeth: 40, bore: cad_mech::Bore { spline: find_spline(name), ..Default::default() }, ..GearSpec::default() };
        check(&g);
    }
    let relief = GearSpec { tip_relief: Some(TipRelief { amount: 0.05, start_diameter: 50.0, parabolic: true }), ..GearSpec::default() };
    let a = check(&relief).volume();
    let b = check(&GearSpec::default()).volume();
    assert!(a < b && a > b - 50.0, "{a} {b}");
}
