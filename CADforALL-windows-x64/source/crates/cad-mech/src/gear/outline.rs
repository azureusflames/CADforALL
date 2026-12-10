//! Assemble a full toothed loop from one generated half flank.

use super::generate::HalfFlank;
use super::part;
use crate::fit::fit_curve;
use cad_core::DVec2;
use cad_geom::{Curve2, Loop2, Segment2};
use std::f64::consts::TAU;

/// Curves of one tooth in its own frame (tooth centred on +X), in CCW
/// order around the gear: lower fillet, lower flank, tip, upper flank,
/// upper fillet. `root_half` = polar angle of the upper root end point.
#[derive(Clone, Debug)]
pub struct ToothCurves {
    pub upper_fillet: Option<Curve2>,
    /// Rounding between the upper flank and the tip land (flank → tip).
    pub upper_tip_round: Option<Curve2>,
    pub upper_flank: Curve2,
    pub tip_radius: f64,
    pub root_radius: f64,
    pub pointed: bool,
    pub root_angle: f64,
}

/// Fit the half flank (after an optional point map, e.g. Tredgold's
/// projection for bevel gears) into curves.
pub fn tooth_curves(h: &HalfFlank, tol: f64, map: impl Fn(DVec2) -> DVec2) -> ToothCurves {
    tooth_curves_rounded(h, tol, map, 0.0)
}

/// Like [`tooth_curves`], rounding the tip corners with radius `tip_round`.
pub fn tooth_curves_rounded(h: &HalfFlank, tol: f64, map: impl Fn(DVec2) -> DVec2, tip_round: f64) -> ToothCurves {
    let fillet: Vec<DVec2> = h.fillet.iter().map(|p| map(*p)).collect();
    let mut flank: Vec<DVec2> = h.involute.iter().map(|p| map(*p)).collect();
    let tip_radius = flank[flank.len() - 1].length();
    let mut upper_tip_round = None;
    if !h.pointed
        && let Some((trimmed, c, t, on_tip)) = super::relief::round_tip(&flank, tip_radius, tip_round)
        && trimmed.len() >= 2
    {
        flank = trimmed;
        let (a0, a1) = ((t - c).y.atan2((t - c).x), (on_tip - c).y.atan2((on_tip - c).x));
        let mut d = a1 - a0;
        while d > std::f64::consts::PI {
            d -= TAU;
        }
        while d < -std::f64::consts::PI {
            d += TAU;
        }
        let r = (on_tip - c).length();
        upper_tip_round = Some(Curve2::Arc { center: c, radius: r, start_angle: a0, end_angle: a0 + d, ccw: d > 0.0 });
    }
    let upper_fillet = (fillet.len() >= 2 && poly_len(&fillet) > tol).then(|| fit_curve(&fillet, tol));
    let upper_flank = fit_curve(&flank, tol);
    let root = fillet.first().copied().unwrap_or(flank[0]);
    ToothCurves {
        upper_fillet,
        upper_tip_round,
        upper_flank,
        tip_radius,
        root_radius: root.length(),
        pointed: h.pointed,
        root_angle: root.y.atan2(root.x),
    }
}

fn poly_len(p: &[DVec2]) -> f64 {
    p.windows(2).map(|w| (w[1] - w[0]).length()).sum()
}

fn mirror(c: &Curve2) -> Curve2 {
    match c {
        Curve2::Line { a, b } => Curve2::Line { a: DVec2::new(a.x, -a.y), b: DVec2::new(b.x, -b.y) },
        Curve2::BSpline { degree, control, weights, knots } => Curve2::BSpline {
            degree: *degree,
            control: control.iter().map(|p| DVec2::new(p.x, -p.y)).collect(),
            weights: weights.clone(),
            knots: knots.clone(),
        },
        Curve2::Arc { center, radius, start_angle, end_angle, ccw } => Curve2::Arc {
            center: DVec2::new(center.x, -center.y),
            radius: *radius,
            start_angle: -start_angle,
            end_angle: -end_angle,
            ccw: !ccw,
        },
        other => other.clone(),
    }
}

fn rotate(c: &Curve2, a: f64) -> Curve2 {
    let r = |p: &DVec2| {
        let (s, co) = a.sin_cos();
        DVec2::new(co * p.x - s * p.y, s * p.x + co * p.y)
    };
    match c {
        Curve2::Line { a: p, b } => Curve2::Line { a: r(p), b: r(b) },
        Curve2::Arc { center, radius, start_angle, end_angle, ccw } => Curve2::Arc {
            center: r(center),
            radius: *radius,
            start_angle: start_angle + a,
            end_angle: end_angle + a,
            ccw: *ccw,
        },
        Curve2::BSpline { degree, control, weights, knots } => Curve2::BSpline {
            degree: *degree,
            control: control.iter().map(r).collect(),
            weights: weights.clone(),
            knots: knots.clone(),
        },
        other => other.clone(),
    }
}

fn arc(radius: f64, a0: f64, a1: f64) -> Curve2 {
    Curve2::Arc { center: DVec2::ZERO, radius, start_angle: a0, end_angle: a1, ccw: true }
}

/// The closed CCW loop of `z` teeth (tooth k centred at angle 2πk/z).
pub fn toothed_loop(t: &ToothCurves, z: usize) -> Loop2 {
    let mut segs = Vec::new();
    let pitch = TAU / z as f64;
    let lower_flank = mirror(&t.upper_flank); // root → tip, mirrored
    let lower_fillet = t.upper_fillet.as_ref().map(mirror);
    let lower_round = t.upper_tip_round.as_ref().map(mirror);
    let upper_tip = t.upper_tip_round.as_ref().map(|c| c.end()).unwrap_or_else(|| t.upper_flank.end());
    let tip_half = upper_tip.y.atan2(upper_tip.x);
    for k in 0..z {
        let a = pitch * k as f64;
        let mut push = |c: Curve2, p: u64| segs.push(Segment2 { curve: rotate(&c, a), source: part::index(k, p) });
        if let Some(f) = &lower_fillet {
            push(f.clone(), part::LOWER_FILLET);
        }
        push(lower_flank.clone(), part::LOWER_FLANK);
        if let Some(r) = &lower_round {
            push(r.clone(), part::LOWER_TIP_ROUND);
        }
        if !t.pointed && tip_half > 1e-9 {
            push(arc(t.tip_radius, -tip_half, tip_half), part::TIP);
        }
        if let Some(r) = &t.upper_tip_round {
            push(r.reversed(), part::UPPER_TIP_ROUND);
        }
        push(t.upper_flank.reversed(), part::UPPER_FLANK);
        if let Some(f) = &t.upper_fillet {
            push(f.reversed(), part::UPPER_FILLET);
        }
        let (r0, r1) = (t.root_angle, pitch - t.root_angle);
        if r1 - r0 > 1e-9 {
            push(arc(t.root_radius, r0, r1), part::ROOT);
        }
    }
    snap_loop(&mut segs);
    Loop2 { segments: segs }
}

/// Make consecutive segment end points coincide exactly.
pub fn snap_loop(segs: &mut [Segment2]) {
    let n = segs.len();
    for i in 0..n {
        let end = segs[i].curve.end();
        let j = (i + 1) % n;
        if let Curve2::Line { a, .. } = &mut segs[j].curve {
            *a = end;
        } else if let Curve2::BSpline { control, .. } = &mut segs[j].curve {
            control[0] = end;
        }
    }
}

