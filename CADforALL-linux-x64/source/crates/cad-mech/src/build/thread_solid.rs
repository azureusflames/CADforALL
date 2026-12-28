//! Thread-cutting tool solids (modeled threads).
//!
//! External thread: an annulus whose inner boundary is the threaded shaft
//! surface; subtracting it from a cylinder of major diameter leaves the
//! thread. Internal thread: a "screw" whose surface is the threaded hole;
//! subtracting it from a body with a minor-diameter hole cuts the thread
//! into the hole wall. The crest flat of the tool sits 2% of the pitch off
//! the cylinder so tool and body never share a surface. Ends may get a
//! 45° chamfer (free ends) or a run-out where the groove fades out.

use super::helix::helix_section;
use super::stack::{stack_solid, Motion, Stack};
use crate::error::{invalid, MResult};
use crate::thread::{groove_profile, ThreadGeometry};
use cad_core::DVec2;
use cad_geom::{Curve2, Loop2, Region2, Segment2};
use super::sample::Tol;
use cad_kernel::Solid;
use std::f64::consts::TAU;

/// Parameters of a thread-cutting tool in its local frame: thread axis +Z,
/// thread from z = 0 to z = `length`.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadTool {
    pub internal: bool,
    /// Radius of the threaded cylinder (shaft major radius / hole radius).
    pub radius: f64,
    pub geometry: ThreadGeometry,
    pub starts: usize,
    /// +1 right hand, −1 left hand.
    pub hand: f64,
    pub length: f64,
    /// Extra tool length before z = 0 / after `length` (free ends).
    pub extend: [f64; 2],
    /// 45° chamfer at the start / end (to the thread depth).
    pub chamfer: [bool; 2],
    /// Run-out length at the start / end (groove depth fades to zero).
    pub runout: [f64; 2],
}

impl ThreadTool {
    pub fn lead(&self) -> f64 {
        self.geometry.pitch * self.starts.max(1) as f64
    }
}

/// Build the tool solid (local frame).
pub fn build_thread_tool(feature: u64, t: &ThreadTool) -> MResult<Solid> {
    let g = &t.geometry;
    if !t.radius.is_finite() || !t.length.is_finite() || t.radius <= 0.0 || t.length <= 0.0 {
        return invalid("thread radius and length must be positive");
    }
    if !t.internal && g.depth >= t.radius * 0.9 {
        return invalid("thread too deep for this diameter");
    }
    let eps = 0.02 * g.pitch;
    let dir = if t.internal { 1.0 } else { -1.0 };
    let mut prof = groove_profile(g, t.radius, dir);
    for p in &mut prof.points {
        if (p.1 - t.radius).abs() < 1e-12 {
            p.1 = t.radius - dir * eps;
        }
    }
    let tol = (g.pitch * 1e-3).max(1e-4);
    let section = helix_section(&prof, t.starts, t.hand, tol);
    let region = if t.internal {
        Region2 { outer: section, holes: vec![] }
    } else {
        let outer = Loop2 {
            segments: vec![Segment2 { curve: Curve2::Circle { center: DVec2::ZERO, radius: t.radius + g.depth.max(g.pitch) }, source: 1 }],
        };
        Region2 { outer, holes: vec![section] }
    };
    let moving = if t.internal { vec![true] } else { vec![false, true] };
    let (z0, z1) = (-t.extend[0], t.length + t.extend[1]);
    let k = t.hand * TAU / t.lead();
    let step = super::gear_solid::twist_step(t.radius + g.depth, 0.08);
    let n = (((z1 - z0) * k.abs() / step).ceil() as usize).clamp(2, 20000);
    let stations: Vec<f64> = (0..=n).map(|i| z0 + (z1 - z0) * i as f64 / n as f64).collect();
    let (surf, bottom) = (t.radius - dir * eps, t.radius + dir * g.depth);
    let tt = t.clone();
    let map = move |z: f64, p: DVec2| {
        let (s, c) = (k * z).sin_cos();
        let q = DVec2::new(c * p.x - s * p.y, s * p.x + c * p.y);
        let r = q.length();
        if r < 1e-12 {
            return q;
        }
        let r2 = adjust_radius(&tt, z, r, surf, bottom);
        q * (r2 / r)
    };
    let st = Stack { feature, stations, motion: Motion::Map(&map), moving };
    let (chord, angle) = cad_kernel::resolution::current().tol_for(2.0 * t.radius, ((g.pitch * 0.01).max(1e-3), 0.1));
    let tol = Tol { chord, angle };
    stack_solid(&st, &region, tol)
}

/// Run-out fade and chamfer clamp of the tool surface radius at height z.
fn adjust_radius(t: &ThreadTool, z: f64, r: f64, surf: f64, bottom: f64) -> f64 {
    let d = [z, t.length - z]; // distance from the start / end
    let ro_sum = t.runout[0].max(0.0) + t.runout[1].max(0.0);
    let ro_scale = if ro_sum > t.length && ro_sum > 0.0 { t.length / ro_sum } else { 1.0 };
    let mut r = r;
    for (&de, &ro) in d.iter().zip(&t.runout) {
        let eff_ro = ro * ro_scale;
        if eff_ro > 0.0 {
            r = surf + (r - surf) * runout_depth(de / eff_ro);
        }
    }
    for (&de, &ch) in d.iter().zip(&t.chamfer) {
        if ch {
            // 45° cone: full depth at the end face, back to the surface
            // `depth` further in.
            let lim = bottom - (bottom - surf).signum() * de.max(0.0);
            r = if t.internal { r.max(lim) } else { r.min(lim) };
        }
    }
    r
}

/// Groove depth fraction over a run-out (u = 0 at the thread end, 1 at
/// full depth): a quarter-sine ease, i.e. the cutting tool retracts along a
/// smooth curve — tangent to the full-depth thread and leaving the surface
/// at a finite angle, like a tool pulled out while still feeding.
pub fn runout_depth(u: f64) -> f64 {
    (u.clamp(0.0, 1.0) * std::f64::consts::FRAC_PI_2).sin()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::thread::ThreadForm;

    fn tool(internal: bool) -> ThreadTool {
        ThreadTool {
            internal,
            radius: 5.0,
            geometry: ThreadGeometry::new(ThreadForm::Iso60, 1.5, internal).unwrap(),
            starts: 1,
            hand: 1.0,
            length: 6.0,
            extend: [0.5, 0.0],
            chamfer: [false; 2],
            runout: [0.0; 2],
        }
    }

    #[test]
    fn runout_is_smooth_and_monotonic() {
        assert_eq!(runout_depth(0.0), 0.0);
        assert!((runout_depth(1.0) - 1.0).abs() < 1e-12);
        let mut last = 0.0;
        for i in 1..=20 {
            let v = runout_depth(i as f64 / 20.0);
            assert!(v > last);
            last = v;
        }
        let mut t = tool(false);
        t.runout = [0.0, 2.25];
        let s = build_thread_tool(1, &t).unwrap();
        assert_eq!(cad_kernel::open_edge_count(&s.mesh), 0);
    }

    #[test]
    fn tools_are_watertight() {
        for internal in [false, true] {
            let s = build_thread_tool(1, &tool(internal)).unwrap();
            assert!(cad_kernel::is_watertight(&s.mesh), "internal {internal}: {} open", cad_kernel::open_edge_count(&s.mesh));
            assert!(s.volume() > 0.0);
        }
    }
}
