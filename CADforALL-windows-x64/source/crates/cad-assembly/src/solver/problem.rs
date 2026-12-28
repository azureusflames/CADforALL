//! The assembled least-squares problem: mate, limit, relation and goal residuals.

use super::bodies::BodyMap;
use super::measure::{angle, primary_value, wrap_angle};
use super::residuals::{mate_residual, row_count};
use super::Goal;
use crate::assembly::Assembly;
use crate::frame::Frame;
use crate::ids::{InstanceId, MateId, RelationId};
use crate::mate::{MateKind, MateLimits, ValueKind};
use cad_core::{DMat4, DVec3};

/// A connector bound to an instance.
pub struct Endpoint {
    pub instance: InstanceId,
    pub local: Frame,
}

pub struct MateTerm {
    pub id: MateId,
    pub kind: MateKind,
    pub a: Endpoint,
    pub b: Endpoint,
    pub limits: Option<MateLimits>,
}

pub struct RelationTerm {
    pub id: RelationId,
    pub coef: f64,
    pub b_is_angle: bool,
    pub ma: usize,
    pub mb: usize,
    /// Unwrapped starting angle of mate A (including integer full turns matching
    /// mate B's initial state) so multi-turn screws/racks and fractional gear
    /// ratios stay continuous across `±π`.
    pub theta_a_base: f64,
}

/// Which equation group a residual block belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Mate(usize),
    Limit(usize),
    Relation(usize),
    Goal(usize),
}

/// What to include when evaluating residuals.
#[derive(Clone, Copy, PartialEq)]
pub enum Phase {
    /// Mates + relations only (DOF analysis).
    Structural,
    /// Mates, relations, limits and hard goals (drives).
    Hard,
    /// Everything including soft drag goals.
    Soft,
}

pub struct Problem {
    pub bodies: BodyMap,
    pub mates: Vec<MateTerm>,
    pub relations: Vec<RelationTerm>,
    pub goals: Vec<Goal>,
}

impl Problem {
    pub fn build(asm: &Assembly, goals: &[Goal]) -> Problem {
        let bodies = BodyMap::build(asm);
        let endpoint = |c| -> Option<Endpoint> {
            let c = asm.connector(c)?;
            bodies.initial.contains_key(&c.instance).then_some(Endpoint { instance: c.instance, local: c.frame })
        };
        let mut mates = Vec::new();
        for m in asm.mates.iter().filter(|m| !m.suppressed) {
            let (Some(a), Some(mut b)) = (endpoint(m.a), endpoint(m.b)) else { continue };
            b.local = m.modified_b(&b.local);
            mates.push(MateTerm { id: m.id, kind: m.kind, a, b, limits: m.limits });
        }
        let pos = |id: MateId| mates.iter().position(|t| t.id == id);
        let deltas0 = bodies.deltas(&vec![0.0; bodies.param_count()]);
        let frames0: Vec<(Frame, Frame)> = mates
            .iter()
            .map(|t| {
                let fa = bodies.transform(&deltas0, t.a.instance).map(|m| t.a.local.transformed(&m)).unwrap_or(t.a.local);
                let fb = bodies.transform(&deltas0, t.b.instance).map(|m| t.b.local.transformed(&m)).unwrap_or(t.b.local);
                (fa, fb)
            })
            .collect();
        let relations = asm
            .relations
            .iter()
            .filter(|r| !r.suppressed)
            .filter_map(|r| {
                let ma = pos(r.mate_a)?;
                let mb = pos(r.mate_b)?;
                let coef = r.kind.coefficient() * if r.reverse { -1.0 } else { 1.0 };
                let b_is_angle = r.kind.b_is_angle();
                let theta_a0 = angle(&frames0[ma].0, &frames0[ma].1);
                let tau = std::f64::consts::TAU;
                let turns = if b_is_angle {
                    let theta_b0 = angle(&frames0[mb].0, &frames0[mb].1);
                    (-16i32..=16i32)
                        .min_by(|&k1, &k2| {
                            let e1 = wrap_angle(theta_b0 - coef * (theta_a0 + k1 as f64 * tau)).abs();
                            let e2 = wrap_angle(theta_b0 - coef * (theta_a0 + k2 as f64 * tau)).abs();
                            e1.total_cmp(&e2).then_with(|| k1.abs().cmp(&k2.abs()))
                        })
                        .unwrap_or(0) as f64
                } else if coef.abs() > 1e-12 {
                    let d0 = super::measure::distance(mates[mb].kind, &frames0[mb].0, &frames0[mb].1);
                    ((d0 / coef - theta_a0) / tau).round()
                } else {
                    0.0
                };
                Some(RelationTerm { id: r.id, coef, b_is_angle, ma, mb, theta_a_base: theta_a0 + turns * tau })
            })
            .collect();
        let goals = goals.iter().filter(|g| g.is_valid(&bodies, &mates)).cloned().collect();
        Problem { bodies, mates, relations, goals }
    }

    pub fn param_count(&self) -> usize {
        self.bodies.param_count()
    }

    pub fn mate_index(&self, id: MateId) -> Option<usize> {
        self.mates.iter().position(|t| t.id == id)
    }

    fn frames(&self, deltas: &[DMat4], t: &MateTerm) -> (Frame, Frame) {
        let fa = self.bodies.transform(deltas, t.a.instance).map(|m| t.a.local.transformed(&m)).unwrap_or(t.a.local);
        let fb = self.bodies.transform(deltas, t.b.instance).map(|m| t.b.local.transformed(&m)).unwrap_or(t.b.local);
        (fa, fb)
    }

    pub fn mate_frames(&self, deltas: &[DMat4], t: &MateTerm) -> (Frame, Frame) {
        self.frames(deltas, t)
    }

    /// Evaluate residuals; `layout` (if given) receives `(source, start, len)` blocks.
    pub fn residuals(&self, x: &[f64], phase: Phase, layout: Option<&mut Vec<(Source, usize, usize)>>) -> Vec<f64> {
        self.residuals_with_ref(x, x, phase, layout)
    }

    /// Evaluate residuals unwrapping cyclic angles around `x_ref` so finite
    /// differences never straddle a `±π` branch cut.
    pub fn residuals_with_ref(
        &self,
        x: &[f64],
        x_ref: &[f64],
        phase: Phase,
        mut layout: Option<&mut Vec<(Source, usize, usize)>>,
    ) -> Vec<f64> {
        let deltas = self.bodies.deltas(x);
        let frames: Vec<(Frame, Frame)> = self.mates.iter().map(|t| self.frames(&deltas, t)).collect();
        let same_ref = std::ptr::eq(x, x_ref) || x == x_ref;
        let frames_ref: Option<Vec<(Frame, Frame)>> = if same_ref {
            None
        } else {
            let dr = self.bodies.deltas(x_ref);
            Some(self.mates.iter().map(|t| self.frames(&dr, t)).collect())
        };
        let fref = frames_ref.as_deref().unwrap_or(&frames);
        let mut out = Vec::new();
        let mut mark = |out: &Vec<f64>, src: Source, start: usize| {
            if let Some(l) = layout.as_deref_mut() {
                l.push((src, start, out.len() - start));
            }
        };
        for (i, t) in self.mates.iter().enumerate() {
            let s = out.len();
            mate_residual(t.kind, &frames[i].0, &frames[i].1, &mut out);
            debug_assert_eq!(out.len() - s, row_count(t.kind));
            mark(&out, Source::Mate(i), s);
        }
        for (i, r) in self.relations.iter().enumerate() {
            let s = out.len();
            out.push(relation_residual(self, r, &frames, fref));
            mark(&out, Source::Relation(i), s);
        }
        if phase == Phase::Structural {
            return out;
        }
        for (i, t) in self.mates.iter().enumerate() {
            let Some(l) = t.limits else { continue };
            let Some(vk) = t.kind.primary_value() else { continue };
            let Some(raw_v) = primary_value(t.kind, &frames[i].0, &frames[i].1) else { continue };
            let s = out.len();
            let v = match vk {
                ValueKind::Angle => {
                    let tau = std::f64::consts::TAU;
                    let mid = 0.5 * (l.min + l.max);
                    let raw_ref = primary_value(t.kind, &fref[i].0, &fref[i].1).unwrap_or(raw_v);
                    let v_ref = raw_ref + tau * ((mid - raw_ref) / tau).round();
                    v_ref + wrap_angle(raw_v - raw_ref)
                }
                ValueKind::Distance => raw_v,
            };
            out.push(if v < l.min { v - l.min } else if v > l.max { v - l.max } else { 0.0 });
            mark(&out, Source::Limit(i), s);
        }
        for (i, g) in self.goals.iter().enumerate() {
            if g.is_soft() && phase != Phase::Soft {
                continue;
            }
            let s = out.len();
            goal_residual(self, g, &deltas, &frames, fref, &mut out);
            mark(&out, Source::Goal(i), s);
        }
        out
    }

    /// Write solved transforms back into the assembly.
    pub fn apply(&self, x: &[f64], asm: &mut Assembly) {
        let deltas = self.bodies.deltas(x);
        for inst in asm.instances.iter_mut() {
            if let Some(m) = self.bodies.transform(&deltas, inst.id) {
                inst.transform = m;
            }
        }
    }
}

fn relation_residual(p: &Problem, r: &RelationTerm, frames: &[(Frame, Frame)], fref: &[(Frame, Frame)]) -> f64 {
    let (aa, ab) = &frames[r.ma];
    let (raa, rab) = &fref[r.ma];
    let raw_a = angle(aa, ab);
    let raw_a_ref = angle(raa, rab);
    let theta_a_ref = r.theta_a_base + wrap_angle(raw_a_ref - r.theta_a_base);
    let theta_a = theta_a_ref + wrap_angle(raw_a - raw_a_ref);
    let tb = &p.mates[r.mb];
    let (ba, bb) = &frames[r.mb];
    if r.b_is_angle {
        let (rba, rbb) = &fref[r.mb];
        let ref_diff = wrap_angle(angle(rba, rbb) - r.coef * theta_a_ref);
        let raw_diff = angle(ba, bb) - r.coef * theta_a;
        ref_diff + wrap_angle(raw_diff - ref_diff)
    } else {
        super::measure::distance(tb.kind, ba, bb) - r.coef * theta_a
    }
}

fn goal_residual(
    p: &Problem,
    g: &Goal,
    deltas: &[DMat4],
    frames: &[(Frame, Frame)],
    fref: &[(Frame, Frame)],
    out: &mut Vec<f64>,
) {
    match g {
        Goal::Drive { mate, value } => {
            let i = p.mate_index(*mate).expect("validated");
            let t = &p.mates[i];
            let (a, b) = &frames[i];
            let v = primary_value(t.kind, a, b).unwrap_or(0.0);
            out.push(match t.kind.primary_value() {
                Some(ValueKind::Angle) => {
                    let (ra, rb) = &fref[i];
                    let v_ref = primary_value(t.kind, ra, rb).unwrap_or(v);
                    let ref_diff = wrap_angle(v_ref - value);
                    ref_diff + wrap_angle((v - value) - ref_diff)
                }
                _ => v - value,
            });
        }
        Goal::Pose { instance, target, weight } => {
            let m = p.bodies.transform(deltas, *instance).expect("validated");
            let cur = Frame::from_matrix(&m);
            let tgt = Frame::from_matrix(target);
            for v in [cur.origin - tgt.origin, cur.z - tgt.z, cur.x - tgt.x] {
                out.extend_from_slice(&[v.x * weight, v.y * weight, v.z * weight]);
            }
        }
        Goal::Point { instance, local, target, weight } => {
            let m = p.bodies.transform(deltas, *instance).expect("validated");
            let v: DVec3 = (m.transform_point3(*local) - *target) * *weight;
            out.extend_from_slice(&[v.x, v.y, v.z]);
        }
    }
}
