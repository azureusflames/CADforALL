//! Public solver entry points: solve, drag, animate, DOF analysis.

use super::lm::{minimize, numeric_jacobian, rank, LmOptions};
use super::measure::primary_value;
use super::problem::{Phase, Problem, Source};
use super::{DofReport, Goal, SolveReport, SolverOptions};
use crate::assembly::Assembly;
use crate::ids::{InstanceId, MateId};
use cad_core::{DMat4, DVec3};

/// Solve all mates, moving non-fixed instances as little as possible.
pub fn solve(asm: &mut Assembly) -> SolveReport {
    solve_with(asm, &[], &SolverOptions::default())
}

/// Solve with extra goals. Soft goals are first approached with a weighted
/// least-squares pass, then the mates are re-projected exactly.
pub fn solve_with(asm: &mut Assembly, goals: &[Goal], opts: &SolverOptions) -> SolveReport {
    let p = Problem::build(asm, goals);
    let lm_opts = LmOptions { max_iterations: opts.max_iterations, tolerance: opts.tolerance * 1e-3 };
    let mut x = vec![0.0; p.param_count()];
    let mut iterations = 0;
    if p.goals.iter().any(Goal::is_soft) {
        let r = minimize(|x| p.residuals(x, Phase::Soft, None), x, &lm_opts);
        iterations += r.iterations;
        x = r.x;
    }
    let r = minimize(|x| p.residuals(x, Phase::Hard, None), x, &lm_opts);
    iterations += r.iterations;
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
    let f = |x: &[f64]| p.residuals(x, Phase::Structural, None);
    let m = f(&x).len();
    let j = numeric_jacobian(&f, &x, m);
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
