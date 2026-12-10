//! Gear rack profile (basic rack with root fillets).
//!
//! Teeth along X pointing +Y, the pitch (reference) line on y = 0, the rack
//! centred on x = 0 with half a tooth space at each end. Tooth k (from the
//! left) is centred at x = −L/2 + p/2 + k p.

use super::part;
use super::source;
use super::types::GearSpec;
use crate::error::{invalid, MResult};
use cad_core::DVec2;
use cad_geom::{Curve2, Loop2, Region2, Segment2};
use std::f64::consts::PI;

/// Rack length (teeth × transverse pitch).
pub fn rack_length(s: &GearSpec) -> f64 {
    s.teeth as f64 * PI * s.module
}

/// Bottom of the rack body (negative y).
pub fn rack_bottom(s: &GearSpec) -> f64 {
    let base = if s.rack_height > 0.0 { s.rack_height } else { 2.0 * s.module };
    -(s.dedendum * s.module) - base
}

struct Pen {
    segs: Vec<Segment2>,
    at: DVec2,
}

impl Pen {
    fn line(&mut self, to: DVec2, src: u64) {
        if (to - self.at).length() > 1e-12 {
            self.segs.push(Segment2 { curve: Curve2::Line { a: self.at, b: to }, source: src });
        }
        self.at = to;
    }
    /// Concave fillet of radius `rho` at `corner` between headings d1, d2.
    fn fillet(&mut self, corner: DVec2, d1: DVec2, d2: DVec2, rho: f64, line_src: u64, src: u64) {
        let turn = cad_core::cross2(d1, d2).atan2(d1.dot(d2));
        let t = rho * (turn.abs() / 2.0).tan();
        if rho <= 1e-9 || t <= 1e-12 {
            self.line(corner, line_src);
            return;
        }
        let (t1, t2) = (corner - d1 * t, corner + d2 * t);
        self.line(t1, line_src);
        let left = turn > 0.0;
        let n1 = if left { DVec2::new(-d1.y, d1.x) } else { DVec2::new(d1.y, -d1.x) };
        let c = t1 + n1 * rho;
        let (a0, a1) = ((t1 - c).y.atan2((t1 - c).x), (t2 - c).y.atan2((t2 - c).x));
        self.segs.push(Segment2 { curve: Curve2::Arc { center: c, radius: rho, start_angle: a0, end_angle: a1, ccw: left }, source: src });
        self.at = t2;
    }
}

/// The rack region (one CCW loop).
pub fn rack_region(s: &GearSpec) -> MResult<Region2> {
    let m = s.module;
    let mt = m;
    let at = s.pressure_angle;
    let p = PI * mt;
    let (ha, hf) = (s.addendum * m, s.dedendum * m);
    let w0 = p / 4.0 - s.backlash / 4.0;
    let w = |y: f64| w0 - y * at.tan();
    if w(ha) <= 0.0 {
        return invalid("rack teeth are pointed: reduce the addendum or the pressure angle");
    }
    if p / 2.0 - w(-hf) <= 0.0 {
        return invalid("rack tooth spaces vanish: reduce the dedendum");
    }
    let n = s.teeth;
    let len = n as f64 * p;
    let x0 = -len / 2.0;
    let bottom = rack_bottom(s);
    // Fillet must fit in half the root land plus the flank.
    let land = p / 2.0 - w(-hf);
    let turn = std::f64::consts::FRAC_PI_2 - at;
    let rho = (s.root_fillet * m).min(0.99 * land / (turn / 2.0).tan().max(1e-9));
    let mut pen = Pen { segs: Vec::new(), at: DVec2::new(x0, bottom) };
    pen.line(DVec2::new(-x0, bottom), source::RACK_BASE);
    pen.line(DVec2::new(-x0, -hf), source::RACK_END);
    let (west, up_l, down_l) = (DVec2::new(-1.0, 0.0), DVec2::new(-at.sin(), at.cos()), DVec2::new(-at.sin(), -at.cos()));
    for k in (0..n).rev() {
        let xc = x0 + p / 2.0 + k as f64 * p;
        let root_r = DVec2::new(xc + w(-hf), -hf);
        pen.fillet(root_r, west, up_l, rho, part::index(k, part::ROOT), part::index(k, part::UPPER_FILLET));
        pen.line(DVec2::new(xc + w(ha), ha), part::index(k, part::UPPER_FLANK));
        pen.line(DVec2::new(xc - w(ha), ha), part::index(k, part::TIP));
        let root_l = DVec2::new(xc - w(-hf), -hf);
        pen.fillet(root_l, down_l, west, rho, part::index(k, part::LOWER_FLANK), part::index(k, part::LOWER_FILLET));
    }
    pen.line(DVec2::new(x0, -hf), part::index(n, part::ROOT));
    pen.line(DVec2::new(x0, bottom), source::RACK_END);
    let mut segs = pen.segs;
    super::outline::snap_loop(&mut segs);
    // Two end faces share one source; distinguish by sub-index in the kernel.
    Ok(Region2 { outer: Loop2 { segments: segs }, holes: vec![] })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rack_area_and_closure() {
        let s = GearSpec { kind: super::super::GearType::Rack, teeth: 10, root_fillet: 0.0, ..GearSpec::default() };
        let r = rack_region(&s).unwrap();
        let l = &r.outer;
        let n = l.segments.len();
        for i in 0..n {
            assert!((l.segments[i].curve.end() - l.segments[(i + 1) % n].curve.start()).length() < 1e-9, "gap at {i}");
        }
        // Body (4 mm below the roots) + trapezoidal teeth (mean width 2 w(mid)).
        let p = PI * 2.0;
        let body = 10.0 * p * 4.0;
        let a = l.signed_area(1e-4);
        assert!(a > 0.0);
        let mid = (2.0 - 2.5) / 2.0;
        let w_mid = p / 4.0 - mid * 20f64.to_radians().tan();
        let teeth_exact = 10.0 * 2.0 * w_mid * 4.5;
        assert!((a - body - teeth_exact).abs() < 1e-6, "{a} vs {}", body + teeth_exact);
    }
}
