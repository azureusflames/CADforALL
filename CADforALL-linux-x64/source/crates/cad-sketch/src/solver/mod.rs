//! Numeric constraint solver.
//!
//! Every constraint becomes a block of residual rows in normalised units
//! (lengths divided by the sketch's characteristic size). The system is split
//! into independent clusters; each cluster is solved from the current positions
//! with minimum-norm Gauss–Newton steps (so under-constrained geometry moves as
//! little as possible) falling back to Levenberg–Marquardt damping. At the
//! solution the Jacobian rank gives the DOF, the null space tells which entities
//! are fully constrained, and the left null space flags redundant constraints.

mod analysis;
mod cluster;
mod drag;
mod lm;
mod report;
mod residual;
mod solve;
mod system;
mod view;

pub use drag::{drag_entity, drag_point};
pub use report::{DragTarget, SolveOptions, SolveReport, SolveResult, SolveStatus};
pub use solve::{analyze, solve, solve_with};
