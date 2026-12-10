//! cad-sketch: the constrained 2D sketcher of CADforALL.
//!
//! * [`model`] — serde-serializable sketch data (entities, constraints, stable `u64` ids).
//! * [`solver`] — Levenberg–Marquardt / minimum-norm Gauss–Newton constraint solver with
//!   DOF analysis, conflict detection, cluster decomposition and drag solving.
//! * [`geom`] — curve conversion to [`cad_geom::Curve2`], intersections, closest points.
//! * [`infer`] — snap / auto-constraint inference for the UI.
//! * [`ops`] — editing operations (trim, extend, split, fillet, mirror, patterns, shapes...).
//! * [`underlay`] — image underlays (reference pictures) stored in the sketch.
//! * [`region`] — planar arrangement and region (profile) detection producing
//!   [`cad_geom::Region2`].
//!
//! All lengths are millimetres, all angles radians.

pub mod error;
pub mod geom;
pub mod infer;
pub mod model;
pub mod ops;
pub mod region;
pub mod solver;
pub mod underlay;

pub use error::{SketchError, SketchResult};
pub use model::{Constraint, ConstraintKind, Dimension, Entity, Geometry, HAlign, ParamKey, Sketch, SketchText, SplineKind, VAlign};

pub use region::{analyze_regions, regions, regions_from_curves, text_regions, ChainInfo, RegionAnalysis, SketchRegion};
pub use solver::{analyze, drag_entity, drag_point, solve, solve_with, DragTarget, SolveOptions, SolveReport, SolveResult, SolveStatus};
