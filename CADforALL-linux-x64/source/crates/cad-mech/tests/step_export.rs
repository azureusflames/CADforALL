//! Twisted gears export as advanced B-reps with B-spline flanks and read
//! back (cad-io STEP import) with the same volume.

use cad_mech::build::build_gear;
use cad_mech::{GearSpec, GearType};

fn round_trip(s: &GearSpec) {
    let solid = build_gear(3, s).unwrap();
    assert!(cad_kernel::step_is_exact(&solid), "{:?} not exact", s.kind);
    let text = cad_kernel::step_export_solid("gear", &solid);
    assert!(text.contains("ADVANCED_BREP_SHAPE_REPRESENTATION"));
    assert!(text.contains("B_SPLINE_SURFACE_WITH_KNOTS"));
    assert!(!text.contains("FACETED_BREP"));
    let bodies = cad_io::step::read(&text).expect("STEP reads back");
    assert_eq!(bodies.len(), 1);
    let v = bodies[0].world_mesh().volume();
    let v0 = solid.volume();
    assert!((v - v0).abs() < 0.01 * v0, "{:?}: volume {v} vs {v0}", s.kind);
}

#[test]
fn helical_spur_and_worm_wheel_export_exactly() {
    round_trip(&GearSpec { kind: GearType::Helical, ..GearSpec::default() });
    round_trip(&GearSpec { kind: GearType::Spur, ..GearSpec::default() });
    round_trip(&GearSpec { kind: GearType::Herringbone, bore: Default::default(), ..GearSpec::default() });
    round_trip(&GearSpec { kind: GearType::WormWheel, ..GearSpec::default() });
}
