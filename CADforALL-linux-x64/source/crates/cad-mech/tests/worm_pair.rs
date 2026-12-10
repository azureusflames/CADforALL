//! The hobbed worm wheel meshes with its worm: no interference at several
//! rotation steps (worm with a little backlash), contact when pushed in.

use cad_core::{DMat4, DVec3};
use cad_mech::build::build_gear;
use cad_mech::build::worm_wheel::{wheel_follow, worm_phase};
use cad_mech::gear::worm::worm_center_distance;
use cad_mech::{GearSpec, GearType, Hand};
use std::f64::consts::FRAC_PI_2;

fn overlap(a: &cad_kernel::Solid, b: &cad_kernel::Solid) -> f64 {
    cad_kernel::boolean(a, b, cad_kernel::BoolOp::Intersection).map(|s| s.volume()).unwrap_or(0.0)
}

fn check_pair(hand: Hand, starts: usize) {
    let wheel_spec = GearSpec { kind: GearType::WormWheel, teeth: 30, hand, starts, bore: Default::default(), ..GearSpec::default() };
    let worm_len = 36.0;
    let worm_spec = GearSpec { kind: GearType::Worm, face_width: worm_len, backlash: 0.15, bore: Default::default(), ..wheel_spec.clone() };
    let t = std::time::Instant::now();
    let wheel = build_gear(1, &wheel_spec).unwrap();
    eprintln!("wheel {} tris {:.0} ms", wheel.mesh.triangles.len(), t.elapsed().as_secs_f64() * 1e3);
    assert_eq!(cad_kernel::open_edge_count(&wheel.mesh), 0);
    let worm = build_gear(2, &worm_spec).unwrap();
    let a = worm_center_distance(&wheel_spec);
    let w = wheel_spec.face_width;
    let psi0 = worm_phase(&wheel_spec, worm_len);
    let place = |dpsi: f64, push: f64| {
        DMat4::from_translation(DVec3::new(-worm_len / 2.0, a - push, w / 2.0)) * DMat4::from_rotation_y(FRAC_PI_2) * DMat4::from_rotation_z(psi0 + dpsi)
    };
    for step in 0..4 {
        let dpsi = step as f64 * 0.7;
        let wm = cad_mech::build::place(&worm, &place(dpsi, 0.0));
        let wh = cad_mech::build::place(&wheel, &DMat4::from_rotation_z(wheel_follow(&wheel_spec, dpsi)));
        let v = overlap(&wh, &wm);
        assert!(v < 0.05, "{hand:?} {starts} start(s), step {step}: overlap {v} mm³");
    }
    // Pushing the worm 0.3 mm into the wheel creates overlap: the flanks are close.
    let wm = cad_mech::build::place(&worm, &place(0.0, 0.3));
    assert!(overlap(&wheel, &wm) > 0.5, "worm and wheel do not touch");
    // A worm turned by half a pitch (wrong phase) collides.
    let half = std::f64::consts::PI / starts as f64;
    let wm = cad_mech::build::place(&worm, &place(half, 0.0));
    assert!(overlap(&wheel, &wm) > 0.5, "phase is not significant");
}

#[test]
fn right_hand_single_start() {
    check_pair(Hand::Right, 1);
}

#[test]
fn left_hand_two_starts() {
    check_pair(Hand::Left, 2);
}
