//! Top-level solve: clusters, iteration, analysis and write-back.

use super::analysis::analyze as analyze_jacobian;
use super::cluster::{clusters, Cluster};
use super::drag::apply_drags;
use super::lm::{self, LmConfig};
use super::report::{DragTarget, SolveOptions, SolveReport, SolveStatus};
use super::residual;
use super::system::System;
use crate::model::{ParamKey, Sketch};
use std::collections::{BTreeSet, HashSet};

/// Solve the sketch in place with default options.
pub fn solve(sk: &mut Sketch) -> SolveReport {
    solve_with(sk, &SolveOptions::default(), &[])
}

/// Analyse a sketch without modifying it (solves a copy).
pub fn analyze(sk: &Sketch) -> SolveReport {
    let mut copy = sk.clone();
    solve(&mut copy)
}

#[derive(Default)]
struct Accum {
    dof: usize,
    iterations: usize,
    max_residual: f64,
    converged: bool,
    failed: bool,
    conflicting: BTreeSet<u64>,
    redundant: BTreeSet<u64>,
    determined: HashSet<usize>,
}

/// Solve with options and optional drag targets.
pub fn solve_with(sk: &mut Sketch, opts: &SolveOptions, drags: &[DragTarget]) -> SolveReport {
    let before = sk.clone();
    let stiff: HashSet<ParamKey> = apply_drags(sk, drags);
    let sys = System::build(sk);
    let (cls, constant) = clusters(&sys);
    let cfg = LmConfig { max_iterations: opts.max_iterations, tolerance: opts.tolerance };
    let mut x = sys.x.clone();
    let mut acc = Accum { converged: true, ..Default::default() };
    for (p, f) in sys.fixed.iter().enumerate() {
        if *f {
            acc.determined.insert(p);
        }
    }
    for cl in &cls {
        let weights: Vec<f64> =
            cl.cols.iter().map(|p| if stiff.contains(&sys.keys[*p]) { opts.drag_weight } else { 1.0 }).collect();
        solve_cluster(&sys, sk, cl, &weights, &mut x, cfg, &mut acc);
    }
    check_constant(&sys, sk, &constant, &x, opts.tolerance, &mut acc);
    // write back (failed clusters were restored to `before` values inside x)
    for (p, k) in sys.keys.iter().enumerate() {
        if !sys.fixed[p] {
            let v = if acc_restored(&x, p) { before.param_value(*k) } else { x[p] * sys.scale };
            sk.set_param_value(*k, v);
        }
    }
    update_driven(&sys, sk);
    finish(sk, &sys, cls.len(), acc)
}

/// NaN marks parameters of clusters that were rolled back.
fn acc_restored(x: &[f64], p: usize) -> bool {
    x[p].is_nan()
}

fn solve_cluster(sys: &System, sk: &Sketch, cl: &Cluster, w: &[f64], x: &mut [f64], cfg: LmConfig, acc: &mut Accum) {
    let out = lm::run(sys, sk, cl, w, x, cfg);
    acc.iterations += out.iterations;
    acc.max_residual = acc.max_residual.max(out.max_residual);
    let jac = sys.jacobian(sk, &cl.blocks, &cl.cols, x);
    let an = analyze_jacobian(&jac);
    acc.dof += cl.cols.len() - an.rank;
    let owners = sys.row_owners(&cl.blocks);
    if out.converged {
        for (c, p) in cl.cols.iter().enumerate() {
            if an.determined[c] {
                acc.determined.insert(*p);
            }
        }
        acc.redundant.extend(an.redundant_rows.iter().filter_map(|r| owners[*r]));
        return;
    }
    acc.converged = false;
    let r = sys.residuals(sk, &cl.blocks, x);
    let rmax = r.amax();
    let thresh = (cfg.tolerance * 100.0).max(rmax * 1e-3);
    let conflicting: Vec<u64> = if an.redundant_rows.is_empty() {
        vec![]
    } else {
        an.redundant_rows.iter().filter(|i| r[**i].abs() > thresh).filter_map(|i| owners[*i]).collect()
    };
    if conflicting.is_empty() {
        acc.failed = true;
    }
    acc.conflicting.extend(conflicting);
    for p in &cl.cols {
        x[*p] = f64::NAN;
    }
}

fn check_constant(sys: &System, sk: &Sketch, constant: &[usize], x: &[f64], tol: f64, acc: &mut Accum) {
    let owners = sys.row_owners(constant);
    let r = sys.residuals(sk, constant, x);
    for (i, v) in r.iter().enumerate() {
        if let Some(id) = owners[i] {
            if v.abs() > tol * 100.0 {
                acc.conflicting.insert(id);
            } else {
                acc.redundant.insert(id);
            }
        }
    }
}

/// Measure driven (reference) dimensions.
fn update_driven(sys: &System, sk: &mut Sketch) {
    let x: Vec<f64> = sys.keys.iter().map(|k| sk.param_value(*k) / sys.scale).collect();
    let mut measured = Vec::new();
    {
        let v = sys.view(sk, &x);
        for c in sk.constraints.values().filter(|c| c.is_driven()) {
            let mut out = Vec::new();
            if residual::eval(&c.kind, 0.0, &v, &mut out).is_ok() && !out.is_empty() {
                let m = if c.kind.is_angular() { out[0] } else { out[0] * sys.scale };
                measured.push((c.id, m));
            }
        }
    }
    for (id, m) in measured {
        if let Some(d) = sk.constraints.get_mut(&id).and_then(|c| c.dimension.as_mut()) {
            d.value = m;
        }
    }
}

fn finish(sk: &Sketch, sys: &System, nclusters: usize, acc: Accum) -> SolveReport {
    let fully: Vec<u64> = sk
        .entities
        .keys()
        .copied()
        .filter(|id| {
            sk.deep_params(*id).iter().all(|k| sys.index.get(k).is_some_and(|p| acc.determined.contains(p)))
        })
        .collect();
    let status = if !acc.conflicting.is_empty() {
        SolveStatus::OverConstrained { conflicting: acc.conflicting.iter().copied().collect() }
    } else if acc.failed {
        SolveStatus::Failed
    } else if acc.dof == 0 {
        SolveStatus::FullyConstrained
    } else {
        SolveStatus::UnderConstrained { dof: acc.dof }
    };
    SolveReport {
        status,
        dof: acc.dof,
        converged: acc.converged && acc.conflicting.is_empty(),
        max_residual: acc.max_residual,
        iterations: acc.iterations,
        clusters: nclusters,
        fully_constrained_entities: fully,
        redundant: acc.redundant.into_iter().collect(),
        invalid: sys.invalid.clone(),
    }
}
