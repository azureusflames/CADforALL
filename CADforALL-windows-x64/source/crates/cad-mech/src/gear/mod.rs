//! Involute gear geometry: specification, derived values and 2D profiles.

pub mod bevel;
pub mod bore;
pub mod derived;
pub mod generate;
pub mod internal;
pub mod involute;
pub mod keys;
pub mod outline;
pub mod rack;
pub mod relief;
pub mod spline;
mod types;
pub mod worm;

pub use derived::{center_distance, contact_ratio, GearDims};
pub use keys::{din6885, KeySize};
pub use relief::TipRelief;
pub use spline::SplineBore;
pub use types::{Bore, GearSpec, GearType, Hand, Hub, Keyway};

/// Face-tag `index` layout of tooth faces: `(tooth + 1) << 4 | part`.
pub mod part {
    /// Root fillet on the lower (clockwise) side of the tooth.
    pub const LOWER_FILLET: u64 = 1;
    /// Involute flank on the lower side.
    pub const LOWER_FLANK: u64 = 2;
    /// Tip land.
    pub const TIP: u64 = 3;
    /// Involute flank on the upper (counter-clockwise) side.
    pub const UPPER_FLANK: u64 = 4;
    /// Root fillet on the upper side.
    pub const UPPER_FILLET: u64 = 5;
    /// Root land between this tooth and the next.
    pub const ROOT: u64 = 6;
    /// Rounding between the lower flank and the tip land (internal gears:
    /// the root fillet).
    pub const LOWER_TIP_ROUND: u64 = 7;
    /// Rounding between the tip land and the upper flank.
    pub const UPPER_TIP_ROUND: u64 = 8;

    /// Tag index of `part` of tooth `tooth` (0-based).
    pub fn index(tooth: usize, part: u64) -> u64 {
        ((tooth as u64 + 1) << 4) | part
    }
    /// Inverse of [`index`]: (tooth, part), None for non-tooth faces.
    pub fn decode(index: u64) -> Option<(usize, u64)> {
        let t = index >> 4;
        if t == 0 || t > 1 << 20 { None } else { Some((t as usize - 1, index & 15)) }
    }
}

/// Face-tag indices of non-tooth faces (all below 16).
pub mod source {
    pub const BORE: u64 = 1;
    pub const KEYWAY: u64 = 2;
    pub const FLAT: u64 = 3;
    pub const RIM: u64 = 4;
    pub const RACK_BASE: u64 = 5;
    pub const RACK_END: u64 = 6;
    pub const HUB: u64 = 7;
    pub const CORE: u64 = 8;
    pub const SPLINE: u64 = 9;
    pub const BACK_CONE: u64 = 10;
    pub const FRONT_CONE: u64 = 11;
}
