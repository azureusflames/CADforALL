//! Mate solver behaviour tests.

use cad_assembly::solver::{animate, degrees_of_freedom, drag, mate_value, solve, DragTarget};
use cad_assembly::*;
use cad_core::{DMat4, DQuat, DVec3};
use std::f64::consts::FRAC_PI_2;

fn part(n: &str) -> PartRef {
    PartRef::Part(n.into())
}

fn pos(a: &Assembly, i: InstanceId) -> DVec3 {
    a.instance(i).unwrap().transform.w_axis.truncate()
}

/// Fixed base + door hinged about world Z at the origin; door starts displaced.
fn hinge() -> (Assembly, InstanceId, MateId) {
    let mut a = Assembly::new();
    let base = a.add_fixed_instance("base", part("base"), DMat4::IDENTITY);
    let start = DMat4::from_translation(DVec3::new(0.3, -0.2, 0.5)) * DMat4::from_quat(DQuat::from_rotation_x(0.1));
    let door = a.add_instance("door", part("door"), start);
    let cb = a.add_connector(base, Frame::default());
    let cd = a.add_connector(door, Frame::default());
    let m = a.add_mate(MateKind::Revolute, cd, cb);
    (a, door, m)
}

#[test]
fn revolute_leaves_one_dof() {
    let (mut a, door, _) = hinge();
    let r = solve(&mut a);
    assert!(r.converged, "{r:?}");
    assert!(pos(&a, door).length() < 1e-6);
    let dof = degrees_of_freedom(&a);
    assert_eq!(dof.per_instance[&door], 1);
    assert_eq!(dof.total, 1);
}

#[test]
fn slider_moves_along_axis_only() {
    let mut a = Assembly::new();
    let rail = a.add_fixed_instance("rail", part("rail"), DMat4::IDENTITY);
    let cart = a.add_instance("cart", part("cart"), DMat4::from_translation(DVec3::new(1.0, 2.0, 7.0)));
    let cr = a.add_connector(rail, Frame::new(DVec3::ZERO, DVec3::X, DVec3::Y));
    let cc = a.add_connector(cart, Frame::new(DVec3::ZERO, DVec3::X, DVec3::Y));
    let m = a.add_mate(MateKind::Slider, cc, cr);
    let r = solve(&mut a);
    assert!(r.converged, "{r:?}");
    let p = pos(&a, cart);
    assert!(p.y.abs() < 1e-6 && p.z.abs() < 1e-6, "{p}");
    assert!((p.x - 1.0).abs() < 1e-3, "minimal movement keeps x: {p}");
    assert_eq!(degrees_of_freedom(&a).per_instance[&cart], 1);
    let r = animate(&mut a, m, 25.0);
    assert!(r.converged);
    assert!((mate_value(&a, m).unwrap() - 25.0).abs() < 1e-6);
    // limits clamp the value
    a.mate_mut(m).unwrap().limits = Some(MateLimits { min: -5.0, max: 5.0 });
    let r = solve(&mut a);
    assert!(r.converged, "{r:?}");
    assert!((mate_value(&a, m).unwrap() - 5.0).abs() < 1e-5);
}

#[test]
fn fastened_chain() {
    let mut a = Assembly::new();
    let mut prev = a.add_fixed_instance("p0", part("link"), DMat4::IDENTITY);
    let mut ids = vec![prev];
    for k in 1..5 {
        let inst = a.add_instance(format!("p{k}"), part("link"), DMat4::from_translation(DVec3::new(k as f64 * 3.0, 1.0, -2.0)));
        let c_prev = a.add_connector(prev, Frame::new(DVec3::new(10.0, 0.0, 0.0), DVec3::Z, DVec3::X));
        let c_this = a.add_connector(inst, Frame::default());
        a.add_mate(MateKind::Fastened, c_this, c_prev);
        ids.push(inst);
        prev = inst;
    }
    let r = solve(&mut a);
    assert!(r.converged, "{r:?}");
    for (k, id) in ids.iter().enumerate() {
        assert!((pos(&a, *id) - DVec3::new(10.0 * k as f64, 0.0, 0.0)).length() < 1e-6);
    }
    let dof = degrees_of_freedom(&a);
    assert_eq!(dof.total, 0);
    assert!(dof.per_instance.values().all(|d| *d == 0));
}

#[test]
fn conflicting_mates_detected() {
    let mut a = Assembly::new();
    let g = a.add_fixed_instance("ground", part("g"), DMat4::IDENTITY);
    let p = a.add_instance("p", part("p"), DMat4::IDENTITY);
    let g1 = a.add_connector(g, Frame::default());
    let g2 = a.add_connector(g, Frame::new(DVec3::new(5.0, 0.0, 0.0), DVec3::Z, DVec3::X));
    let c = a.add_connector(p, Frame::default());
    let m1 = a.add_mate(MateKind::Fastened, c, g1);
    let m2 = a.add_mate(MateKind::Ball, c, g2);
    let r = solve(&mut a);
    assert!(!r.converged);
    assert!(r.conflicts.contains(&m1) && r.conflicts.contains(&m2), "{r:?}");
}

#[test]
fn drag_a_hinge() {
    let (mut a, door, m) = hinge();
    solve(&mut a);
    let r = drag(&mut a, door, DragTarget::Point { local: DVec3::new(100.0, 0.0, 0.0), world: DVec3::new(0.0, 100.0, 20.0) });
    assert!(r.converged, "{r:?}");
    assert!(pos(&a, door).length() < 1e-6, "hinge must stay on its axis");
    let tip = a.instance(door).unwrap().transform.transform_point3(DVec3::new(100.0, 0.0, 0.0));
    assert!((tip - DVec3::new(0.0, 100.0, 0.0)).length() < 1e-3, "{tip}");
    assert!((mate_value(&a, m).unwrap() - FRAC_PI_2).abs() < 1e-5);
}

#[test]
fn gear_relation_couples_revolutes() {
    let mut a = Assembly::new();
    let g = a.add_fixed_instance("frame", part("f"), DMat4::IDENTITY);
    let w1 = a.add_instance("g1", part("g1"), DMat4::IDENTITY);
    let w2 = a.add_instance("g2", part("g2"), DMat4::from_translation(DVec3::X * 30.0));
    let f1 = a.add_connector(g, Frame::default());
    let f2 = a.add_connector(g, Frame::new(DVec3::X * 30.0, DVec3::Z, DVec3::X));
    let c1 = a.add_connector(w1, Frame::default());
    let c2 = a.add_connector(w2, Frame::default());
    let m1 = a.add_mate(MateKind::Revolute, c1, f1);
    let m2 = a.add_mate(MateKind::Revolute, c2, f2);
    a.add_relation(RelationKind::Gear { ratio: -0.5 }, m1, m2);
    assert!(solve(&mut a).converged);
    assert_eq!(degrees_of_freedom(&a).total, 1);
    let r = animate(&mut a, m1, 0.8);
    assert!(r.converged, "{r:?}");
    assert!((mate_value(&a, m2).unwrap() + 0.4).abs() < 1e-5);
}

#[test]
fn planar_cylindrical_ball_dof() {
    for (kind, dof) in [(MateKind::Planar, 3), (MateKind::Cylindrical, 2), (MateKind::Ball, 3), (MateKind::PinSlot, 2), (MateKind::Parallel, 4)] {
        let mut a = Assembly::new();
        let g = a.add_fixed_instance("g", part("g"), DMat4::IDENTITY);
        let p = a.add_instance("p", part("p"), DMat4::from_translation(DVec3::new(0.5, 0.5, 0.5)));
        let cg = a.add_connector(g, Frame::default());
        let cp = a.add_connector(p, Frame::default());
        a.add_mate(kind, cp, cg);
        assert!(solve(&mut a).converged, "{kind:?}");
        assert_eq!(degrees_of_freedom(&a).per_instance[&p], dof, "{kind:?}");
    }
}

#[test]
fn flip_180_and_animate_pi_and_wide_limits_converge() {
    use std::f64::consts::PI;

    let mut a = Assembly::new();
    let g = a.add_fixed_instance("g", part("g"), DMat4::IDENTITY);
    let p = a.add_instance("p", part("p"), DMat4::IDENTITY);
    let cg = a.add_connector(g, Frame::default());
    let cp = a.add_connector(p, Frame::default());
    let m = a.add_mate(MateKind::Fastened, cp, cg);
    assert!(solve(&mut a).converged);
    // Flip 180° (z -> -z saddle point) and reorient 180° (x -> -x saddle point).
    a.mate_mut(m).unwrap().flip = true;
    assert!(solve(&mut a).converged);
    a.mate_mut(m).unwrap().reorient = 2;
    assert!(solve(&mut a).converged);

    // Revolute driven directly to PI from 0, plus wide limits [0, 270°] at 200°.
    let mut b = Assembly::new();
    let bg = b.add_fixed_instance("g", part("g"), DMat4::IDENTITY);
    let bp = b.add_instance("p", part("p"), DMat4::IDENTITY);
    let bcg = b.add_connector(bg, Frame::default());
    let bcp = b.add_connector(bp, Frame::default());
    let rm = b.add_mate(MateKind::Revolute, bcp, bcg);
    let rep = animate(&mut b, rm, PI);
    assert!(rep.converged, "{rep:?}");
    assert!((mate_value(&b, rm).unwrap().abs() - PI).abs() < 1e-6);

    b.mate_mut(rm).unwrap().limits = Some(cad_assembly::MateLimits { min: 0.0, max: 1.5 * PI });
    let rep2 = animate(&mut b, rm, 200f64.to_radians());
    assert!(rep2.converged && rep2.conflicts.is_empty(), "{rep2:?}");
}
