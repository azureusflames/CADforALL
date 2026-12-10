//! Numeric rigid-body mate solver.
//!
//! Every movable body has 6 parameters (translation + exponential-map
//! rotation) relative to its current pose; mates become residual equations
//! solved by Levenberg–Marquardt from zero, which keeps movement minimal.

mod bodies;
pub mod lm;
pub mod measure;
mod problem;
pub mod residuals;
mod run;

pub use run::{animate, animate_sweep, degrees_of_freedom, drag, mate_value, solve, solve_with, DragTarget};

use crate::ids::{InstanceId, MateId, RelationId};
use cad_core::{DMat4, DVec3};
use std::collections::HashMap;

/// Extra objectives on top of the mates.
#[derive(Clone, Debug, PartialEq)]
pub enum Goal {
    /// Hard: drive a mate's primary value (radians / mm).
    Drive { mate: MateId, value: f64 },
    /// Soft: pull an instance toward a target pose.
    Pose { instance: InstanceId, target: DMat4, weight: f64 },
    /// Soft: pull a point (instance-local) toward a world position.
    Point { instance: InstanceId, local: DVec3, target: DVec3, weight: f64 },
}

impl Goal {
    pub fn is_soft(&self) -> bool {
        !matches!(self, Goal::Drive { .. })
    }
    fn is_valid(&self, bodies: &bodies::BodyMap, mates: &[problem::MateTerm]) -> bool {
        match self {
            Goal::Drive { mate, .. } => mates.iter().any(|t| t.id == *mate && t.kind.primary_value().is_some()),
            Goal::Pose { instance, .. } | Goal::Point { instance, .. } => {
                bodies.body_of.get(instance).copied().flatten().is_some()
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SolverOptions {
    pub max_iterations: usize,
    /// Residual magnitude (mm / rad) below which the assembly counts as solved.
    pub tolerance: f64,
    /// Residual magnitude above which a mate is reported as conflicting.
    pub conflict_tolerance: f64,
}

impl Default for SolverOptions {
    fn default() -> Self {
        SolverOptions { max_iterations: 200, tolerance: 1e-7, conflict_tolerance: 1e-4 }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SolveReport {
    pub converged: bool,
    pub iterations: usize,
    pub max_residual: f64,
    /// Mates (including violated limits) that could not be satisfied.
    pub conflicts: Vec<MateId>,
    pub conflicting_relations: Vec<RelationId>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DofReport {
    /// Remaining degrees of freedom of the whole assembly.
    pub total: usize,
    /// DOF of each active instance with all other instances held still
    /// (0 for fixed instances; grouped instances share their group's value).
    pub per_instance: HashMap<InstanceId, usize>,
}
