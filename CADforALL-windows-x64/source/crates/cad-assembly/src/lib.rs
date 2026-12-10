//! Assemblies and mate solver for CADforALL.
//!
//! This crate is independent of the modelling kernel: parts are referenced by
//! opaque [`PartRef`]s and mate connectors carry explicit local frames that the
//! caller derives from picked geometry.
//!
//! * Data model: [`Assembly`], [`Instance`], [`MateConnector`], [`Mate`],
//!   [`Relation`], [`Group`].
//! * Solver: [`solver::solve`], [`solver::drag`], [`solver::animate`],
//!   [`solver::degrees_of_freedom`].
//! * Utilities: interference detection, exploded views, BOM, mass properties,
//!   instance patterns (see [`util`]).

pub mod assembly;
pub mod connector;
pub mod frame;
pub mod group;
pub mod ids;
pub mod instance;
pub mod mate;
pub mod relation;
pub mod solver;
pub mod util;

pub use assembly::Assembly;
pub use connector::MateConnector;
pub use frame::Frame;
pub use group::Group;
pub use ids::{ConnectorId, GroupId, InstanceId, MateId, PartRef, RelationId};
pub use instance::Instance;
pub use mate::{Mate, MateKind, MateLimits, MateOffset};
pub use relation::{Relation, RelationKind};
pub use solver::{DofReport, SolveReport, SolverOptions};

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum AssemblyError {
    #[error("unknown instance {0:?}")]
    UnknownInstance(InstanceId),
    #[error("unknown mate connector {0:?}")]
    UnknownConnector(ConnectorId),
    #[error("unknown mate {0:?}")]
    UnknownMate(MateId),
}
