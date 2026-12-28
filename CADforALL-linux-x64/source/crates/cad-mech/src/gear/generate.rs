//! Tooth flank generation by simulating the basic rack (hob / rack cutter).
//!
//! The generating rack rolls on the reference circle; every rack profile
//! point Q with unit normal N touches the gear when the normal line passes
//! through the pitch point (meshing equation). Mapping those contact points
//! into the gear frame gives the root circle (rack tip land), the root
//! fillet trochoid (rack tip rounding) and the involute (rack flank) in one
//! pass. Low tooth counts make the trochoid cut into the involute
//! (undercut): the generated curve then self-intersects and the loop is
//! removed. All values are transverse.

use crate::error::{invalid, MResult};
use cad_core::DVec2;
use std::f64::consts::{FRAC_PI_2, PI};

/// Generating rack and blank parameters (transverse plane, mm / rad).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RackCutter {
    /// Tooth count (may be fractional for bevel virtual gears).
    pub teeth: f64,
    /// Transverse module.
    pub module: f64,
    /// Transverse pressure angle.
    pub alpha: f64,
    /// Profile shift in mm (x · m).
    pub shift: f64,
    /// Rack addendum = gear dedendum in mm.
    pub dedendum: f64,
    /// Rack tip rounding radius in mm (clamped to what fits).
    pub fillet: f64,
    /// Circular backlash in mm (the gear tooth is thinned by half).
    pub backlash: f64,
    /// Gear tip radius.
    pub tip_radius: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Fillet,
    Flank,
}

/// The upper (counter-clockwise) flank of tooth 0 (tooth centred on +X),
/// from the root circle outward. `fillet` and `involute` share their
/// junction point; `root` = `fillet[0]` (or `involute[0]`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HalfFlank {
    pub base_radius: f64,
    pub root_radius: f64,
    /// Polar angle of the root end point (> 0).
    pub root_angle: f64,
    pub fillet: Vec<DVec2>,
    pub involute: Vec<DVec2>,
    /// Tip radius actually reached (tip circle, or less for pointed teeth).
    pub tip_radius: f64,
    /// Teeth meet in a point before reaching the tip circle.
    pub pointed: bool,
    /// The fillet cut into the involute.
    pub undercut: bool,
}

impl HalfFlank {
    /// All points root → tip.
    pub fn points(&self) -> Vec<DVec2> {
        let mut p = self.fillet.clone();
        let skip = usize::from(!p.is_empty());
        p.extend(self.involute.iter().skip(skip));
        p
    }
    /// End point at the tip.
    pub fn tip(&self) -> DVec2 {
        *self.involute.last().or(self.fillet.last()).unwrap()
    }
    pub fn root(&self) -> DVec2 {
        *self.fillet.first().or(self.involute.first()).unwrap()
    }
}

/// Generate the upper flank of tooth 0.
pub fn generate(c: &RackCutter) -> MResult<HalfFlank> {
    let z = c.teeth;
    let m = c.module;
    if z < 2.0 || m <= 0.0 {
        return invalid("tooth count and module must be positive");
    }
    let r = m * z / 2.0;
    let (ta, ca) = (c.alpha.tan(), c.alpha.cos());
    let y_ref = r + c.shift;
    let w0 = PI * m / 4.0 + c.backlash / 4.0;
    let c0 = w0 - y_ref * ta;
    let y_t = y_ref - c.dedendum;
    let w_t = c0 + y_t * ta;
    if w_t <= 1e-9 * m {
        return invalid("rack tooth tip too narrow: reduce the dedendum or the pressure angle");
    }
    if y_t <= 0.05 * r {
        return invalid("root circle too small: increase the tooth count or the profile shift");
    }
    let rho_max = w_t / (1.0 / ca - ta);
    let rho = c.fillet.clamp(1e-3 * m, rho_max);
    let cx = w_t + rho * ta - rho / ca;
    let contact = |q: DVec2, n: DVec2| -> DVec2 {
        let t = (r - q.y) / n.y;
        let phi = (q.x + t * n.x) / r;
        let qf = DVec2::new(q.x - r * phi, q.y);
        rot(qf, -phi)
    };
    let mut pts: Vec<(DVec2, Kind)> = Vec::new();
    // Rack tip land end (generates the root circle end point).
    pts.push((contact(DVec2::new(cx, y_t), DVec2::new(0.0, -1.0)), Kind::Fillet));
    let nf = 48;
    let beta_end = FRAC_PI_2 - c.alpha;
    for i in 1..=nf {
        let b = beta_end * i as f64 / nf as f64;
        let n = DVec2::new(b.sin(), -b.cos());
        let q = DVec2::new(cx, y_t + rho) + n * rho;
        pts.push((contact(q, n), Kind::Fillet));
    }
    let y0 = y_t + rho * (1.0 - c.alpha.sin());
    // Rack height whose contact generates the tip circle (line of action).
    let rb = r * ca;
    let s_tip = (c.tip_radius * c.tip_radius - rb * rb).max(0.0).sqrt() - r * c.alpha.sin();
    let y_top = (r + s_tip * c.alpha.sin() + 0.3 * m).max(y0 + 0.5 * m);
    let nfl = 160;
    let nflank = DVec2::new(ca, -c.alpha.sin());
    for i in 1..=nfl {
        // Denser near the base circle where the involute curves most.
        let s = (i as f64 / nfl as f64).powf(1.6);
        let y = y0 + (y_top - y0) * s;
        pts.push((contact(DVec2::new(c0 + y * ta, y), nflank), Kind::Flank));
    }
    // Tooth frame: rotate so the tooth centre is on +X.
    let shift_ang = -(FRAC_PI_2 - PI / z);
    for p in &mut pts {
        p.0 = rot(p.0, shift_ang);
    }
    let undercut = remove_loop(&mut pts);
    let (pointed, tip_r) = trim_tip(&mut pts, c.tip_radius)?;
    let root = pts[0].0;
    let mut fillet = Vec::new();
    let mut involute = Vec::new();
    for (i, (p, k)) in pts.iter().enumerate() {
        match k {
            Kind::Fillet => fillet.push(*p),
            Kind::Flank => {
                if involute.is_empty() && i > 0 {
                    involute.push(pts[i - 1].0);
                }
                involute.push(*p);
            }
        }
    }
    if involute.len() < 2 {
        return invalid("tooth flank vanished: tip circle below the root fillet");
    }
    Ok(HalfFlank {
        base_radius: rb,
        root_radius: y_t,
        root_angle: root.y.atan2(root.x),
        fillet,
        involute,
        tip_radius: tip_r,
        pointed,
        undercut,
    })
}

/// Gear point generated by rack point `q` with unit normal `n` when the
/// rack's rolling line touches the reference circle of radius `r` (gear
/// centre at the origin, pitch point at (0, r)).
pub(crate) fn contact_point(q: DVec2, n: DVec2, r: f64) -> DVec2 {
    let t = (r - q.y) / n.y;
    let phi = (q.x + t * n.x) / r;
    rot(DVec2::new(q.x - r * phi, q.y), -phi)
}

pub(crate) fn rot(p: DVec2, a: f64) -> DVec2 {
    let (s, c) = a.sin_cos();
    DVec2::new(c * p.x - s * p.y, s * p.x + c * p.y)
}

/// Segment intersection (proper, interior).
fn seg_x(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> Option<(f64, DVec2)> {
    let r = b - a;
    let s = d - c;
    let den = cad_core::cross2(r, s);
    if den.abs() < 1e-300 {
        return None;
    }
    let t = cad_core::cross2(c - a, s) / den;
    let u = cad_core::cross2(c - a, r) / den;
    if (1e-12..=1.0 - 1e-12).contains(&t) && (1e-12..=1.0 - 1e-12).contains(&u) {
        Some((t, a + r * t))
    } else {
        None
    }
}

/// Remove the first self-intersection loop (undercut swallowtail).
pub(crate) fn remove_loop(pts: &mut Vec<(DVec2, Kind)>) -> bool {
    let n = pts.len();
    for i in 0..n.saturating_sub(1) {
        for j in (i + 2..n - 1).rev() {
            if let Some((_, x)) = seg_x(pts[i].0, pts[i + 1].0, pts[j].0, pts[j + 1].0) {
                let kind_after = pts[j + 1].1;
                let mut out: Vec<(DVec2, Kind)> = pts[..=i].to_vec();
                out.push((x, pts[i].1));
                if kind_after == Kind::Flank && pts[i].1 == Kind::Fillet {
                    // Junction belongs to both curves: the flank part starts here.
                    out.push((x, Kind::Flank));
                }
                out.extend_from_slice(&pts[j + 1..]);
                out.dedup_by(|a, b| (a.0 - b.0).length() < 1e-12 && a.1 == b.1);
                *pts = out;
                return true;
            }
        }
    }
    false
}

/// Cut the curve at the tip circle, or at the tooth centre line (+X axis)
/// when the tooth becomes pointed first.
fn trim_tip(pts: &mut Vec<(DVec2, Kind)>, ra: f64) -> MResult<(bool, f64)> {
    for i in 1..pts.len() {
        let (a, b) = (pts[i - 1].0, pts[i].0);
        if b.y <= 0.0 && a.y > 0.0 {
            let t = a.y / (a.y - b.y);
            let p = a + (b - a) * t;
            if p.length() <= ra {
                pts.truncate(i);
                pts.push((DVec2::new(p.length(), 0.0), pts[i - 1].1));
                return Ok((true, p.length()));
            }
        }
        if b.length() >= ra && a.length() < ra {
            let t = circle_t(a, b, ra);
            let p = a + (b - a) * t;
            pts.truncate(i);
            pts.push((p, pts[i - 1].1));
            return Ok((false, ra));
        }
    }
    invalid("tip circle not reached by the generated flank")
}

/// Parameter t in [0,1] where |a + (b-a) t| = r (a inside, b outside).
pub(crate) fn circle_t(a: DVec2, b: DVec2, r: f64) -> f64 {
    let d = b - a;
    let (qa, qb, qc) = (d.dot(d), 2.0 * a.dot(d), a.dot(a) - r * r);
    let disc = (qb * qb - 4.0 * qa * qc).max(0.0);
    ((-qb + disc.sqrt()) / (2.0 * qa)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::involute::thickness_at;

    fn cutter(z: f64, x: f64) -> RackCutter {
        let m = 2.0;
        RackCutter {
            teeth: z,
            module: m,
            alpha: 20f64.to_radians(),
            shift: x * m,
            dedendum: 1.25 * m,
            fillet: 0.38 * m,
            backlash: 0.0,
            tip_radius: m * z / 2.0 + m * (1.0 + x),
        }
    }

    /// Half tooth angle at radius r from the flank polyline.
    fn half_angle_at(h: &HalfFlank, r: f64) -> f64 {
        let p = h.points();
        for w in p.windows(2) {
            let (a, b) = (w[0].length(), w[1].length());
            if (a - r) * (b - r) <= 0.0 && (a - b).abs() > 1e-12 {
                let t = (r - a) / (b - a);
                let q = w[0] + (w[1] - w[0]) * t;
                return q.y.atan2(q.x);
            }
        }
        f64::NAN
    }

    #[test]
    fn involute_matches_theory() {
        for (z, x) in [(20.0, 0.0), (24.0, 0.0), (40.0, 0.3), (17.0, -0.2)] {
            let c = cutter(z, x);
            let h = generate(&c).unwrap();
            let r = c.module * z / 2.0;
            assert!((h.root_radius - (r - c.module * (1.25 - x))).abs() < 1e-9);
            let s = c.module * (PI / 2.0 + 2.0 * x * c.alpha.tan());
            for rr in [r, r + 0.5 * c.module] {
                let want = thickness_at(rr, s, r, c.alpha);
                let got = 2.0 * rr * half_angle_at(&h, rr);
                assert!((got - want).abs() < 1e-4, "z {z} r {rr}: {got} vs {want}");
            }
            assert!(!h.pointed);
            assert!((h.tip().length() - c.tip_radius).abs() < 1e-9);
        }
    }

    #[test]
    fn low_tooth_count_is_undercut() {
        let h = generate(&cutter(8.0, 0.0)).unwrap();
        assert!(h.undercut);
        assert!(!generate(&cutter(30.0, 0.0)).unwrap().undercut);
        // Positive shift removes the undercut.
        assert!(!generate(&cutter(8.0, 0.6)).unwrap().undercut);
    }

    #[test]
    fn flank_is_monotonic_outward() {
        let h = generate(&cutter(12.0, 0.0)).unwrap();
        let p = h.involute.clone();
        for w in p.windows(2) {
            assert!(w[1].length() >= w[0].length() - 1e-9);
        }
    }
}
