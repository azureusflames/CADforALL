//! Animate a mate: drive its primary value with a slider or play back and forth.

use super::super::state::AnimateTool;
use cad_assembly::mate::ValueKind;
use cad_assembly::solver::{animate, mate_value};
use cad_assembly::{Assembly, MateId};

/// Start animating; the range comes from the mate limits or a default span.
pub fn start(asm: &Assembly, mate: MateId) -> Result<AnimateTool, String> {
    let m = asm.mate(mate).ok_or("Unknown mate")?;
    let kind = m.kind.primary_value().ok_or("Only revolute, slider, cylindrical and pin-slot mates can be animated")?;
    if m.suppressed {
        return Err("The mate is suppressed".into());
    }
    let value = mate_value(asm, mate).unwrap_or(0.0);
    let (min, max) = match (m.limits, kind) {
        (Some(l), _) => (l.min, l.max),
        (None, ValueKind::Angle) => (-std::f64::consts::PI, std::f64::consts::PI),
        (None, ValueKind::Distance) => (value - 50.0, value + 50.0),
    };
    Ok(AnimateTool { mate, value: value.clamp(min, max), min, max, playing: false, forward: true, speed: 0.25, snapshot: asm.clone() })
}

pub fn set_value(t: &mut AnimateTool, asm: &mut Assembly, v: f64) {
    t.value = v.clamp(t.min, t.max);
    animate(asm, t.mate, t.value);
}

/// Advance a playing animation by `dt` seconds (ping-pong between the limits).
pub fn step(t: &mut AnimateTool, asm: &mut Assembly, dt: f64) {
    if !t.playing || t.max <= t.min {
        return;
    }
    let span = t.max - t.min;
    let mut v = t.value + span * t.speed * dt * if t.forward { 1.0 } else { -1.0 };
    if v >= t.max {
        v = t.max;
        t.forward = false;
    } else if v <= t.min {
        v = t.min;
        t.forward = true;
    }
    set_value(t, asm, v);
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_assembly::{Frame, MateKind, PartRef};
    use cad_core::{DMat4, DVec3};

    #[test]
    fn revolute_animation_turns_instance() {
        let mut asm = Assembly::new();
        let p = PartRef::Part("1/a".into());
        let base = asm.add_fixed_instance("base", p.clone(), DMat4::IDENTITY);
        let arm = asm.add_instance("arm", p, DMat4::IDENTITY);
        let ca = asm.add_connector(base, Frame::default());
        let cb = asm.add_connector(arm, Frame::default());
        let m = asm.add_mate(MateKind::Revolute, cb, ca);
        let mut t = start(&asm, m).unwrap();
        assert!((t.min + std::f64::consts::PI).abs() < 1e-12);
        set_value(&mut t, &mut asm, std::f64::consts::FRAC_PI_2);
        let x = asm.instance(arm).unwrap().transform.transform_vector3(DVec3::X);
        assert!((x.dot(DVec3::X)).abs() < 1e-5, "{x:?}");
        t.playing = true;
        step(&mut t, &mut asm, 100.0);
        assert!((t.value - t.max).abs() < 1e-12 && !t.forward);
        let fast = asm.add_mate(MateKind::Fastened, cb, ca);
        assert!(start(&asm, fast).is_err());
    }
}
