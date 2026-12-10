//! Solver options and results.

use cad_core::DVec2;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Overall constraint status of a sketch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolveStatus {
    FullyConstrained,
    UnderConstrained { dof: usize },
    /// Inconsistent constraints; `conflicting` lists the constraint ids involved.
    OverConstrained { conflicting: Vec<u64> },
    Failed,
}

/// Result of [`crate::solve`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SolveReport {
    pub status: SolveStatus,
    /// Remaining degrees of freedom (sum over clusters).
    pub dof: usize,
    pub converged: bool,
    /// Largest remaining residual (normalised units).
    pub max_residual: f64,
    pub iterations: usize,
    pub clusters: usize,
    /// Entities whose every defining parameter is determined (black in the UI).
    pub fully_constrained_entities: Vec<u64>,
    /// Constraints that are part of a consistent linear dependency (redundant).
    pub redundant: Vec<u64>,
    /// Constraints that could not be evaluated (unsupported entity types / bad refs).
    pub invalid: Vec<u64>,
}

/// Alias kept for API symmetry.
pub type SolveResult = SolveReport;

impl SolveReport {
    pub fn is_fully_constrained(&self) -> bool {
        self.status == SolveStatus::FullyConstrained
    }
    /// Over-constrained or failed.
    pub fn is_failure(&self) -> bool {
        matches!(self.status, SolveStatus::OverConstrained { .. } | SolveStatus::Failed)
    }
    pub fn is_entity_fully_constrained(&self, id: u64) -> bool {
        self.fully_constrained_entities.binary_search(&id).is_ok()
    }
}

impl fmt::Display for SolveReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.status {
            SolveStatus::FullyConstrained => write!(f, "Fully constrained")?,
            SolveStatus::UnderConstrained { dof } => write!(f, "{dof} DOF remaining")?,
            SolveStatus::OverConstrained { conflicting } => write!(f, "Over-constrained ({} conflicting)", conflicting.len())?,
            SolveStatus::Failed => write!(f, "Solve failed")?,
        }
        if !self.invalid.is_empty() {
            write!(f, ", {} invalid constraint(s)", self.invalid.len())?;
        }
        Ok(())
    }
}

/// Solver tuning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolveOptions {
    pub max_iterations: usize,
    /// Convergence threshold (normalised residual max-norm).
    pub tolerance: f64,
    /// Step weight of dragged parameters (smaller = they stay closer to the target).
    pub drag_weight: f64,
}

impl Default for SolveOptions {
    fn default() -> Self {
        SolveOptions { max_iterations: 100, tolerance: 1e-10, drag_weight: 0.02 }
    }
}

/// Drag request: move `entity` (point, or every point of a curve) by `to - from`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DragTarget {
    pub entity: u64,
    pub from: DVec2,
    pub to: DVec2,
}
