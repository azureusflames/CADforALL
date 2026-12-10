//! cad-parts: standard parts library and fit/tolerance presets.
//!
//! * [`catalog`] — categories → part kinds → sizes → standard lengths
//!   ([`PartKind`], [`PartSpec`]).
//! * [`tables`] — dimension tables (ISO 4762, 4014, 4017, 7380, 10642,
//!   4026, 4032, 7040, 7089, DIN 127 B, ISO 8734, heat-set inserts, ball
//!   bearings, ASME B18.3 / B18.2.2 / B18.22.1; ADR-035 additions: ISO 4162,
//!   4161, DIN 464, 557, 562, 315, 1587, 976, 471, 472, 6799, 705, T-slot
//!   nuts, standoffs, screws for plastics); each table cites its source.
//! * [`build`] — table-driven solid generators (pure geometry via
//!   cad-kernel; modeled threads via cad-mech, cosmetic by default). Parts
//!   are built in an *insertion frame*: Z = part axis, z = 0 where the part
//!   meets the face it is placed on (see [`build`]).
//! * [`fit`] — print presets + ISO 286 fits and the planar/cylindrical face
//!   offset that applies them.
//!
//! Units: mm. No GUI, no I/O.

pub mod build;
pub mod catalog;
pub mod error;
pub mod fit;
pub mod info;
mod info_extra;
pub mod tables;

pub use build::{build_part, BuiltPart, ThreadMark};
pub use catalog::{Category, LengthOption, PartKind, PartSpec, ThreadDisplay};
pub use error::{PResult, PartError};
pub use fit::{FitPreset, FitSide, IsoFit};
pub use info::{part_info, InfoLine};
