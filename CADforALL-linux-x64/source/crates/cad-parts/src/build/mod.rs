//! Part generators: one function per family, dispatched by [`build_part`].
//!
//! Local frame of every part (the *insertion frame*): Z is the part axis and
//! z = 0 is where the part meets the face it is placed on, +Z pointing out
//! of that face (away from the material):
//!
//! * screws with a head: head bearing face at z = 0, head toward +Z, shank
//!   toward −Z (countersunk: head top at z = 0);
//! * set screws, dowel pins, heat-set inserts: top end at z = 0, part toward −Z;
//! * nuts, washers, bearings, flange / square / cap / wing nuts, hex
//!   standoffs (stud toward −Z), shaft collars, circlips, E-clips: bottom
//!   face at z = 0, part toward +Z;
//! * threaded rod: top end at z = 0, rod toward −Z (like a dowel pin);
//! * T-slot nuts: neck top at z = 0 (flush with the slot opening), nut
//!   toward −Z inside the extrusion slot.

pub mod bearings;
pub mod collar;
pub mod flanged;
pub mod inserts;
pub mod nuts;
pub mod nuts_extra;
pub mod pins;
pub mod rings;
pub mod screws;
pub mod shapes;
pub mod standoffs;
pub mod thumb_plastic;
pub mod tnuts;
pub mod washers;

use crate::catalog::{PartKind, PartSpec};
use crate::error::{invalid, PResult};
use cad_core::DVec3;
use cad_kernel::Solid;

/// Thread annotation of a built part (cosmetic or modeled), in part
/// coordinates: the thread starts at `origin` and runs `length` along `dir`.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreadMark {
    pub origin: DVec3,
    pub dir: DVec3,
    /// Radius of the modelled cylinder (shaft major / hole tap-drill radius).
    pub radius: f64,
    /// Thread root radius (external: minor, internal: major).
    pub root_radius: f64,
    pub length: f64,
    pub pitch: f64,
    pub internal: bool,
    pub label: String,
}

/// A generated part.
#[derive(Clone, Debug)]
pub struct BuiltPart {
    pub solid: Solid,
    pub threads: Vec<ThreadMark>,
    pub designation: String,
}

/// Build a part in its insertion frame (see the module docs).
pub fn build_part(feature: u64, spec: &PartSpec) -> PResult<BuiltPart> {
    if spec.kind.has_length() && !(spec.length.is_finite() && spec.length > 0.0) {
        return invalid(format!("{}: length must be positive", spec.kind.label()));
    }
    if spec.kind.has_length() && spec.length > 1000.0 {
        return invalid("length above 1000 mm");
    }
    let modeled = spec.thread == crate::ThreadDisplay::Modeled && spec.kind.has_thread();
    use PartKind::*;
    let (solid, threads) = match spec.kind {
        HexFlangeBolt => flanged::build_bolt(feature, spec, modeled)?,
        FlangeNut => flanged::build_nut(feature, spec, modeled)?,
        ThumbScrew => thumb_plastic::build_thumb(feature, spec, modeled)?,
        PlasticScrewPan | PlasticScrewCountersunk => thumb_plastic::build_plastic(feature, spec, modeled)?,
        SquareNut | SquareNutThin => nuts_extra::build_square(feature, spec, modeled)?,
        CapNut => nuts_extra::build_cap(feature, spec, modeled)?,
        WingNut => nuts_extra::build_wing(feature, spec, modeled)?,
        TSlotNutHammer | TSlotNutBlock => tnuts::build(feature, spec, modeled)?,
        StandoffMaleFemale | StandoffFemaleFemale => standoffs::build_standoff(feature, spec, modeled)?,
        ThreadedRod => standoffs::build_rod(feature, spec, modeled)?,
        ShaftCollar => (collar::build(feature, spec)?, Vec::new()),
        CirclipExternal | CirclipInternal => (rings::build_circlip(feature, spec)?, Vec::new()),
        EClip => (rings::build_eclip(feature, spec)?, Vec::new()),
        PartKind::SocketHeadCapScrew
        | PartKind::HexBolt
        | PartKind::HexScrew
        | PartKind::ButtonHeadScrew
        | PartKind::CountersunkScrew
        | PartKind::SetScrew
        | PartKind::UncSocketHeadCapScrew
        | UncButtonHeadScrew
        | UncFlatHeadScrew => screws::build(feature, spec, modeled)?,
        PartKind::HexNut | PartKind::NylonLockNut | PartKind::UncHexNut | UncNylonLockNut => nuts::build(feature, spec, modeled)?,
        PartKind::FlatWasher | PartKind::SpringWasher | PartKind::SaeFlatWasher => (washers::build(feature, spec)?, Vec::new()),
        PartKind::HeatSetInsert => inserts::build(feature, spec, modeled)?,
        PartKind::BallBearing => (bearings::build(feature, spec)?, Vec::new()),
        PartKind::DowelPin => (pins::build(feature, spec)?, Vec::new()),
    };
    Ok(BuiltPart { solid, threads, designation: spec.designation() })
}

pub(crate) fn unknown_size<T>(spec: &PartSpec) -> PResult<T> {
    invalid(format!("unknown size '{}' for {} (sizes: {})", spec.size, spec.kind.label(), spec.kind.sizes().join(", ")))
}

/// Combine disjoint solids into one body without a boolean (bearing rings +
/// balls): face tables and meshes are concatenated.
pub(crate) fn concat(parts: &[Solid]) -> PResult<Solid> {
    let mut defs = Vec::new();
    let mut mesh = cad_mesh::Mesh::default();
    for s in parts {
        let off = defs.len() as u32;
        defs.extend(s.faces.iter().map(|f| cad_kernel::FaceDef::new(f.tag, f.surface.clone())));
        let base = mesh.positions.len() as u32;
        mesh.positions.extend_from_slice(&s.mesh.positions);
        mesh.triangles.extend(s.mesh.triangles.iter().map(|t| [t[0] + base, t[1] + base, t[2] + base]));
        mesh.face_ids.extend(s.mesh.face_ids.iter().map(|f| f + off));
    }
    Ok(Solid::from_parts(defs, mesh)?)
}
