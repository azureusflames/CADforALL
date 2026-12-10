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
        let relations = asm
            .relations
            .iter()
            .filter(|r| !r.suppressed)
            .filter_map(|r| {
                Some(RelationTerm {
                    id: r.id,
                    coef: r.kind.coefficient() * if r.reverse { -1.0 } else { 1.0 },
                    b_is_angle: r.kind.b_is_angle(),
                    ma: pos(r.mate_a)?,
                    mb: pos(r.mate_b)?,
                })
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

    /// Evaluate residuals; `layout` (if given) receives `(source, start, len)` blocks.
    pub fn residuals(&self, x: &[f64], phase: Phase, mut layout: Option<&mut Vec<(Source, usize, usize)>>) -> Vec<f64> {
        let deltas = self.bodies.deltas(x);
        let frames: Vec<(Frame, Frame)> = self.mates.iter().map(|t| self.frames(&deltas, t)).collect();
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
            out.push(relation_residual(self, r, &frames));
            mark(&out, Source::Relation(i), s);
        }
        if phase == Phase::Structural {
            return out;
        }
        for (i, t) in self.mates.iter().enumerate() {
            let Some(l) = t.limits else { continue };
            let s = out.len();
            let v = primary_value(t.kind, &frames[i].0, &frames[i].1).unwrap_or(0.0);
            out.push(if v < l.min { v - l.min } else if v > l.max { v - l.max } else { 0.0 });
            mark(&out, Source::Limit(i), s);
        }
        for (i, g) in self.goals.iter().enumerate() {
            if g.is_soft() && phase != Phase::Soft {
                continue;
            }
            let s = out.len();
            goal_residual(self, g, &deltas, &frames, &mut out);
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

fn relation_residual(p: &Problem, r: &RelationTerm, frames: &[(Frame, Frame)]) -> f64 {
    let (aa, ab) = &frames[r.ma];
    let theta_a = angle(aa, ab);
    let tb = &p.mates[r.mb];
    let (ba, bb) = &frames[r.mb];
    if r.b_is_angle {
        wrap_angle(angle(ba, bb) - r.coef * theta_a)
    } else {
        super::measure::distance(tb.kind, ba, bb) - r.coef * theta_a
    }
}

fn goal_residual(p: &Problem, g: &Goal, deltas: &[DMat4], frames: &[(Frame, Frame)], out: &mut Vec<f64>) {
    match g {
        Goal::Drive { mate, value } => {
            let i = p.mate_index(*mate).expect("validated");
            let t = &p.mates[i];
            let (a, b) = &frames[i];
            let v = primary_value(t.kind, a, b).unwrap_or(0.0);
            out.push(match t.kind.primary_value() {
                Some(ValueKind::Angle) => wrap_angle(v - value),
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
