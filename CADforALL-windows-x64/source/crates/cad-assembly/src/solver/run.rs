//! Public solver entry points: solve, drag, animate, DOF analysis.

use super::lm::{minimize_with_ref, numeric_jacobian_ref, rank, LmOptions};
use super::measure::primary_value;
use super::problem::{Phase, Problem, Source};
use super::{DofReport, Goal, SolveReport, SolverOptions};
use crate::assembly::Assembly;
use crate::ids::{InstanceId, MateId};
use crate::mate::MateKind;
use cad_core::{any_perpendicular, DMat4, DVec3};

/// Solve all mates, moving non-fixed instances as little as possible.
pub fn solve(asm: &mut Assembly) -> SolveReport {
    solve_with(asm, &[], &SolverOptions::default())
}

/// Break exact 180° orientation saddle points (`a.z == -b.z` or `a.x == -b.x`,
/// where chordal residuals `a - b` have zero gradient) by nudging the movable
/// body slightly off dead-center.
fn antipodal_nudge(p: &Problem, x: &[f64]) -> Option<Vec<f64>> {
    let deltas = p.bodies.deltas(x);
    let mut xn = x.to_vec();
    let mut nudged = vec![false; p.param_count() / 6];
    let mut any = false;
    for t in &p.mates {
        if matches!(t.kind, MateKind::Ball | MateKind::Tangent) {
            continue;
        }
        let (fa, fb) = p.mate_frames(&deltas, t);
        let axis = if fa.z.dot(fb.z) < -0.95 {
            if matches!(t.kind, MateKind::Fastened | MateKind::Slider) {
                let bis = fa.x + fb.x;
                Some(if bis.length_squared() > 1e-6 { bis.normalize() } else { fb.y() })
            } else {
                Some(any_perpendicular(fb.z))
            }
        } else if matches!(t.kind, MateKind::Fastened | MateKind::Slider)
            && fa.z.dot(fb.z) > 0.95
            && fa.x.dot(fb.x) < -0.95
        {
            Some(fb.z)
        } else {
            None
        };
        let Some(ax) = axis else { continue };
        let bi = p
            .bodies
            .body_of
            .get(&t.b.instance)
            .copied()
            .flatten()
            .or_else(|| p.bodies.body_of.get(&t.a.instance).copied().flatten());
        if let Some(bi) = bi
            && !nudged[bi]
        {
            let rot = ax.normalize_or(DVec3::X) * 0.5;
            xn[6 * bi + 3] += rot.x;
            xn[6 * bi + 4] += rot.y;
            xn[6 * bi + 5] += rot.z;
            nudged[bi] = true;
            any = true;
        }
    }
    any.then_some(xn)
}

/// Solve with extra goals. Soft goals are first approached with a weighted
/// least-squares pass, then the mates are re-projected exactly.
pub fn solve_with(asm: &mut Assembly, goals: &[Goal], opts: &SolverOptions) -> SolveReport {
    let p = Problem::build(asm, goals);
    let lm_opts = LmOptions { max_iterations: opts.max_iterations, tolerance: opts.tolerance * 1e-3 };
    let mut x = vec![0.0; p.param_count()];
    let mut iterations = 0;
    if p.goals.iter().any(Goal::is_soft) {
        let r = minimize_with_ref(|xe, xr| p.residuals_with_ref(xe, xr, Phase::Soft, None), x, &lm_opts);
        iterations += r.iterations;
        x = r.x;
    }
    let mut r = minimize_with_ref(|xe, xr| p.residuals_with_ref(xe, xr, Phase::Hard, None), x.clone(), &lm_opts);
    iterations += r.iterations;
    for _ in 0..3 {
        if r.cost <= opts.tolerance * opts.tolerance {
            break;
        }
        let Some(xn) = antipodal_nudge(&p, &r.x) else { break };
        let r2 = minimize_with_ref(|xe, xr| p.residuals_with_ref(xe, xr, Phase::Hard, None), xn, &lm_opts);
        iterations += r2.iterations;
        if r2.cost < r.cost {
            r = r2;
        } else {
            break;
        }
    }
    p.apply(&r.x, asm);
    report(&p, &r.x, iterations, opts)
}

fn report(p: &Problem, x: &[f64], iterations: usize, opts: &SolverOptions) -> SolveReport {
    let mut layout = Vec::new();
    let res = p.residuals(x, Phase::Hard, Some(&mut layout));
    let mut rep = SolveReport { iterations, ..Default::default() };
    for (src, start, len) in layout {
        let norm = res[start..start + len].iter().map(|v| v * v).sum::<f64>().sqrt();
        rep.max_residual = rep.max_residual.max(norm);
        if norm <= opts.conflict_tolerance {
            continue;
        }
        match src {
            Source::Mate(i) | Source::Limit(i) => {
                let id = p.mates[i].id;
                if !rep.conflicts.contains(&id) {
                    rep.conflicts.push(id);
                }
            }
            Source::Relation(i) => rep.conflicting_relations.push(p.relations[i].id),
            Source::Goal(_) => {}
        }
    }
    rep.converged = rep.max_residual <= opts.tolerance;
    rep
}

/// Where to drag an instance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragTarget {
    /// Pull the whole instance toward this transform.
    Transform(DMat4),
    /// Pull a point given in instance-local coordinates toward a world point.
    Point { local: DVec3, world: DVec3 },
}

/// Drag an instance toward a target while respecting all mates.
pub fn drag(asm: &mut Assembly, instance: InstanceId, target: DragTarget) -> SolveReport {
    // Small weights keep the penalty bias on the mates negligible (it scales
    // with weight² · lever); the second, hard pass removes what remains.
    let goal = match target {
        DragTarget::Transform(t) => Goal::Pose { instance, target: t, weight: 1e-3 },
        DragTarget::Point { local, world } => {
            let lever = local.length();
            Goal::Point { instance, local, target: world, weight: 1e-3 / (1.0 + lever) }
        }
    };
    solve_with(asm, &[goal], &SolverOptions::default())
}

/// Drive a mate's primary value (revolute angle in radians, slider distance in mm).
pub fn animate(asm: &mut Assembly, mate: MateId, value: f64) -> SolveReport {
    solve_with(asm, &[Goal::Drive { mate, value }], &SolverOptions::default())
}

/// Frames of an animation from `from` to `to` (inclusive, `steps + 1` frames).
/// The assembly itself is left untouched.
pub fn animate_sweep(asm: &Assembly, mate: MateId, from: f64, to: f64, steps: usize) -> Vec<Vec<(InstanceId, DMat4)>> {
    let mut work = asm.clone();
    let steps = steps.max(1);
    (0..=steps)
        .map(|k| {
            let v = from + (to - from) * k as f64 / steps as f64;
            animate(&mut work, mate, v);
            work.instances.iter().map(|i| (i.id, i.transform)).collect()
        })
        .collect()
}

/// Current primary value of a mate (radians / mm), if it has one.
pub fn mate_value(asm: &Assembly, mate: MateId) -> Option<f64> {
    let m = asm.mate(mate)?;
    let a = asm.connector_world_frame(m.a).ok()?;
    let cb = asm.connector(m.b)?;
    let tb = asm.instance(cb.instance)?.transform;
    let b = m.modified_b(&cb.frame).transformed(&tb);
    primary_value(m.kind, &a, &b)
}

/// Degrees of freedom at the current configuration (call after solving).
pub fn degrees_of_freedom(asm: &Assembly) -> DofReport {
    let p = Problem::build(asm, &[]);
    let n = p.param_count();
    let x = vec![0.0; n];
    let f = |xe: &[f64], xr: &[f64]| p.residuals_with_ref(xe, xr, Phase::Structural, None);
    let m = f(&x, &x).len();
    let j = numeric_jacobian_ref(&f, &x, m);
    let mut rep = DofReport { total: n - rank(&j).min(n), ..Default::default() };
    for (id, body) in &p.bodies.body_of {
        let dof = match body {
            None => 0,
            Some(b) => 6 - rank(&j.columns(6 * b, 6).into_owned()),
        };
        rep.per_instance.insert(*id, dof);
    }
    rep
}
