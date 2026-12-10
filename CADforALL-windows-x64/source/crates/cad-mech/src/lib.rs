//! cad-mech: mechanical elements — involute gears and screw threads.
//!
//! Pure geometry, no GUI. Two layers:
//!
//! * **Profiles and tables** ([`gear`], [`thread`]): involute tooth
//!   generation by simulating the basic rack (so root fillets and undercut
//!   come out naturally), derived gear values (pitch/base/tip/root diameters,
//!   contact ratio, centre distance), bore/keyway (DIN 6885) loops, rack,
//!   internal, bevel (Tredgold) and worm geometry; ISO metric / UNC / UNF
//!   thread tables and axial thread profiles.
//! * **Solids** ([`build`]): every gear type and modeled threads are built as
//!   a "stacked" extrusion of a 2D [`cad_geom::Region2`] whose toothed loops
//!   are rotated (helical, herringbone, worm, threads), sheared (helical
//!   rack), scaled toward an apex (bevel) or radially clamped (worm-wheel
//!   throat, thread chamfers) from station to station. The result is a
//!   watertight [`cad_kernel::Solid`] with persistent face tags: tooth faces
//!   carry `Role::Side` with `index = (tooth + 1) << 4 | part` (see
//!   [`gear::part`]).
//!
//! Local frames: gears have their axis on +Z with the front face at z = 0
//! and tooth 0 centred on +X; racks have teeth along X pointing +Y with the
//! pitch line on y = 0; worms have their axis on +Z. Units: mm, radians.

pub mod build;
pub mod error;
pub mod fit;
pub mod gear;
pub mod hole;
pub mod thread;

pub use error::{MResult, MechError};
pub use gear::{Bore, GearDims, GearSpec, GearType, Hand, Hub, Keyway, SplineBore, TipRelief};
pub use thread::{ThreadForm, ThreadSize, ThreadStandard};
