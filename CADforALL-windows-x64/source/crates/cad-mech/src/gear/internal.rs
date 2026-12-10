//! Internal (ring) gear profile.
//!
//! The tooth spaces of an internal gear are shaped like the teeth of an
//! external gear with the same tooth count, module and pressure angle (same
//! base circle). They are generated with the basic rack using the internal
//! gear's addendum as rack addendum, a sharp rack tip, negated profile shift
//! and negated backlash. Face-tag parts keep the external naming: the
//! internal gear's tooth tips are the `ROOT` arcs, its roots the `TIP` arcs.

use super::derived::GearDims;
use super::generate::{generate, RackCutter};
use super::outline::{tooth_curves_rounded, toothed_loop};
use super::source;
use super::types::GearSpec;
use crate::error::{invalid, MResult};
use cad_core::DVec2;
use cad_geom::{Curve2, Loop2, Region2, Segment2};

/// Ring outer diameter actually used.
pub fn rim_diameter(s: &GearSpec, d: &GearDims) -> f64 {
    if s.rim_diameter > 0.0 { s.rim_diameter } else { d.root_diameter + 6.0 * s.module }
}

/// The toothed (inner) loop of an internal gear, CCW.
pub fn internal_loop(s: &GearSpec, d: &GearDims, tol: f64) -> MResult<Loop2> {
    let m = s.module;
    let r = d.pitch_diameter / 2.0;
    let c = RackCutter {
        teeth: s.teeth as f64,
        module: d.transverse_module,
        alpha: d.transverse_pressure_angle,
        shift: -s.profile_shift * m,
        dedendum: s.addendum * m,
        fillet: 0.0,
        backlash: -s.backlash,
        tip_radius: r + (s.dedendum - s.profile_shift) * m,
    };
    let h = generate(&c)?;
    // The generating shape's tip corners are the internal gear's roots:
    // round them like the root fillet of an external gear.
    let rho = (s.root_fillet * m).max(0.0);
    Ok(toothed_loop(&tooth_curves_rounded(&h, tol, |p| p, rho), s.teeth))
}

/// Region of an internal gear: rim circle with the toothed hole.
pub fn internal_region(s: &GearSpec, d: &GearDims, tol: f64) -> MResult<Region2> {
    let rim = rim_diameter(s, d);
    if rim <= d.root_diameter + 0.5 * s.module {
        return invalid(format!("ring outer diameter must exceed the root diameter {:.3} mm", d.root_diameter));
    }
    let outer = Loop2 {
        segments: vec![Segment2 { curve: Curve2::Circle { center: DVec2::ZERO, radius: rim / 2.0 }, source: source::RIM }],
    };
    Ok(Region2 { outer, holes: vec![internal_loop(s, d, tol)?] })
}
