//! Parameters of the `gear` and `thread` commands.

use super::args::*;
use serde::Deserialize;
use serde_json::Value;

/// `gear`: every gear type; omitted values use the default gear
/// (spur, 24 teeth, module 2 mm, 20°, 10 mm wide, 8 mm keyed bore).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gear {
    /// spur | helical | herringbone | internal | rack | bevel | worm | worm_wheel
    #[serde(default, rename = "type")]
    pub gear_type: Option<String>,
    #[serde(default)]
    pub teeth: Option<Qty>,
    #[serde(default)]
    pub module: Option<Qty>,
    #[serde(default)]
    pub diametral_pitch: Option<Qty>,
    #[serde(default)]
    pub pressure_angle: Option<Qty>,
    #[serde(default)]
    pub helix_angle: Option<Qty>,
    /// "right" | "left"
    #[serde(default)]
    pub hand: Option<String>,
    #[serde(default)]
    pub profile_shift: Option<Qty>,
    #[serde(default)]
    pub addendum: Option<Qty>,
    #[serde(default)]
    pub dedendum: Option<Qty>,
    #[serde(default)]
    pub root_fillet: Option<Qty>,
    #[serde(default)]
    pub backlash: Option<Qty>,
    #[serde(default, alias = "thickness", alias = "width")]
    pub face_width: Option<Qty>,
    /// Bore diameter (0 = no hole).
    #[serde(default)]
    pub bore: Option<Qty>,
    #[serde(default)]
    pub keyed: Option<bool>,
    #[serde(default)]
    pub key_width: Option<Qty>,
    #[serde(default)]
    pub key_depth: Option<Qty>,
    /// D-flat distance from the bore centre.
    #[serde(default)]
    pub flat: Option<Qty>,
    #[serde(default)]
    pub hub_diameter: Option<Qty>,
    #[serde(default)]
    pub hub_length: Option<Qty>,
    #[serde(default)]
    pub rim_diameter: Option<Qty>,
    #[serde(default)]
    pub rack_height: Option<Qty>,
    #[serde(default)]
    pub mate_teeth: Option<Qty>,
    #[serde(default)]
    pub starts: Option<Qty>,
    #[serde(default)]
    pub worm_diameter: Option<Qty>,
    /// Bevel spiral angle (0 = straight).
    #[serde(default)]
    pub spiral_angle: Option<Qty>,
    /// Tip relief amount at the tip.
    #[serde(default)]
    pub tip_relief: Option<Qty>,
    /// Diameter where the relief starts (default outside Ø − 1.2 m).
    #[serde(default)]
    pub tip_relief_start: Option<Qty>,
    /// "linear" (default) | "parabolic"
    #[serde(default)]
    pub tip_relief_type: Option<String>,
    /// Spline bore designation: ISO 14 "6x23x26" or DIN 5480 "W25x1.25x18".
    #[serde(default)]
    pub spline: Option<String>,
    /// Worm wheel: length of the mating worm for the returned `mate_worm` placement (default 30 mm).
    #[serde(default)]
    pub worm_length: Option<Qty>,
    #[serde(default)]
    pub plane: Option<Value>,
    /// [x, y] in the plane.
    #[serde(default)]
    pub position: Option<[Qty; 2]>,
    /// Offset along the plane normal.
    #[serde(default)]
    pub offset: Option<Qty>,
    /// Rotation about the gear axis.
    #[serde(default)]
    pub rotation: Option<Qty>,
    #[serde(default)]
    pub op: Option<String>,
    #[serde(default)]
    pub targets: Option<Vec<BodyRef>>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}

/// `thread`: a thread on a cylindrical face.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thread {
    /// Face selector of the cylinder (shaft → external, hole → internal).
    pub face: Value,
    /// metric | metric_fine | unc | unf | custom
    #[serde(default)]
    pub standard: Option<String>,
    /// "M8", "M10x1", "1/4-20"; default: closest to the face.
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub pitch: Option<Qty>,
    /// iso60 | trapezoidal | acme | square | custom
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub angle: Option<Qty>,
    #[serde(default)]
    pub depth: Option<Qty>,
    /// "full" (default) or a length.
    #[serde(default)]
    pub length: Option<Qty>,
    #[serde(default)]
    pub internal: Option<bool>,
    #[serde(default)]
    pub hand: Option<String>,
    #[serde(default)]
    pub starts: Option<Qty>,
    /// modeled (default) | cosmetic
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub flip: bool,
    #[serde(default)]
    pub chamfer: bool,
    #[serde(default)]
    pub runout: Option<Qty>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub keep_on_error: bool,
}
