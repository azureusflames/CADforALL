//! Flank modifications applied to a generated half flank: tip relief
//! (linear or parabolic material removal toward the tip) and tip-corner
//! rounding (used for the root fillets of internal gears, whose roots are
//! the tips of the generating tooth shape).

use super::generate::HalfFlank;
use cad_core::DVec2;
use serde::{Deserialize, Serialize};

/// Tip relief: `amount` of material removed (normal to the flank, at the
/// tip), starting at `start_diameter`; linear or parabolic growth.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TipRelief {
    pub amount: f64,
    pub start_diameter: f64,
    pub parabolic: bool,
}

/// Remove material from the involute above the start diameter. At radius `r`,
/// a normal material removal `δ(r)` requires a circumferential shift
/// `δ(r) / cos(α_r)` where `cos(α_r) = r_b / r`, turning the flank point
/// toward the tooth centre by `δ(r) / (r · cos(α_r))`.
pub fn apply_tip_relief(h: &mut HalfFlank, t: &TipRelief) {
    if !t.amount.is_finite() || !t.start_diameter.is_finite() {
        return;
    }
    let rs = t.start_diameter / 2.0;
    let ra = h.tip_radius;
    if t.amount <= 0.0 || rs >= ra {
        return;
    }
    // Make sure the start radius is a vertex so the modified flank is smooth there.
    insert_radius(&mut h.involute, rs);
    for p in &mut h.involute {
        let r = p.length();
        if r <= rs {
            continue;
        }
        let u = ((r - rs) / (ra - rs)).clamp(0.0, 1.0);
        let d = t.amount * if t.parabolic { u * u } else { u };
        let cos_alpha_r = if h.base_radius > 0.0 && h.base_radius <= r {
            (h.base_radius / r).max(0.1)
        } else {
            1.0
        };
        let ang = p.y.atan2(p.x) - d / (r * cos_alpha_r);
        *p = DVec2::new(r * ang.cos(), r * ang.sin());
    }
}

fn insert_radius(pts: &mut Vec<DVec2>, r: f64) {
    for i in 1..pts.len() {
        let (a, b) = (pts[i - 1].length(), pts[i].length());
        if a < r && b > r {
            let t = (r - a) / (b - a);
            let q = pts[i - 1] + (pts[i] - pts[i - 1]) * t;
            pts.insert(i, q);
            return;
        }
    }
}

/// Round the corner between the upper flank (polyline, root → tip) and the
/// tip circle with radius `rho`: returns the trimmed flank, the fillet arc
/// centre, the tangent point on the flank and the point on the tip circle.
pub fn round_tip(flank: &[DVec2], tip_radius: f64, rho: f64) -> Option<(Vec<DVec2>, DVec2, DVec2, DVec2)> {
    if rho <= 1e-9 || flank.len() < 2 {
        return None;
    }
    let tip = flank[flank.len() - 1];
    let phi_tip = tip.y.atan2(tip.x);
    let rho = fitting_radius(flank, tip_radius, rho);
    if rho <= 1e-6 {
        return None;
    }
    let rc = tip_radius - rho;
    let closest = |c: DVec2| -> (f64, usize, DVec2) {
        let mut best = (f64::INFINITY, 0, DVec2::ZERO);
        for i in 1..flank.len() {
            let (a, b) = (flank[i - 1], flank[i]);
            let (d, t) = cad_core::point_segment_2d(c, a, b);
            let q = a + (b - a) * t;
            if d < best.0 {
                best = (d, i, q);
            }
        }
        best
    };
    let center = |phi: f64| DVec2::new(rc * phi.cos(), rc * phi.sin());
    // d(φ) decreases from the tooth centre toward the flank; find d = ρ.
    let (mut lo, mut hi) = (0.0, phi_tip);
    if closest(center(lo)).0 < rho * (1.0 - 1e-9) {
        return None;
    }
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if closest(center(mid)).0 > rho { lo = mid } else { hi = mid }
    }
    let c = center(lo);
    let (_, i, t) = closest(c);
    let mut trimmed: Vec<DVec2> = flank[..i].to_vec();
    trimmed.push(t);
    let on_tip = DVec2::new(tip_radius * lo.cos(), tip_radius * lo.sin());
    Some((trimmed, c, t, on_tip))
}

/// Largest radius ≤ `rho` whose circle fits at the tooth centre (narrow
/// tips get a full round instead of failing).
fn fitting_radius(flank: &[DVec2], tip_radius: f64, rho: f64) -> f64 {
    let dist = |c: DVec2| {
        flank
            .windows(2)
            .map(|w| cad_core::point_segment_distance_2d(c, w[0], w[1]))
            .fold(f64::INFINITY, f64::min)
    };
    let fits = |r: f64| dist(DVec2::new(tip_radius - r, 0.0)) >= r;
    if fits(rho) {
        return rho;
    }
    let (mut lo, mut hi) = (0.0, rho);
    for _ in 0..50 {
        let mid = 0.5 * (lo + hi);
        if fits(mid) { lo = mid } else { hi = mid }
    }
    lo * 0.98
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::generate::{generate, RackCutter};

    fn half() -> HalfFlank {
        generate(&RackCutter { teeth: 24.0, module: 2.0, alpha: 20f64.to_radians(), shift: 0.0, dedendum: 2.5, fillet: 0.76, backlash: 0.0, tip_radius: 26.0 }).unwrap()
    }

    #[test]
    fn tip_relief_removes_the_given_amount_at_the_tip() {
        let mut h = half();
        let before = h.tip();
        apply_tip_relief(&mut h, &TipRelief { amount: 0.02, start_diameter: 50.0, parabolic: false });
        let after = h.tip();
        assert!((after.length() - 26.0).abs() < 1e-9);
        let arc = (before.y.atan2(before.x) - after.y.atan2(after.x)) * 26.0;
        let cos_alpha_tip = h.base_radius / 26.0;
        let normal_removed = arc * cos_alpha_tip;
        assert!((normal_removed - 0.02).abs() < 1e-9, "normal={normal_removed}, arc={arc}");
        // Below the start diameter nothing moves.
        let h0 = half();
        let p0 = h0.involute[2];
        assert!(p0.length() < 25.0 && h.involute.iter().any(|p| (*p - p0).length() < 1e-12));
    }

    #[test]
    fn rounding_is_tangent_to_tip_circle_and_flank() {
        let h = half();
        let (trim, c, t, on_tip) = round_tip(&h.involute, 26.0, 0.4).unwrap();
        assert!(((on_tip - c).length() - 0.4).abs() < 1e-9);
        assert!(((t - c).length() - 0.4).abs() < 1e-6);
        assert!((on_tip.length() - 26.0).abs() < 1e-9);
        assert!(trim.len() <= h.involute.len());
    }
}
