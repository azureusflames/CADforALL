//! Gear feature: one feature for every gear type (Type dropdown in the UI).

use super::common::BodyOp;
use crate::expr::Expr;
use crate::refs::PlaneRef;
use serde::{Deserialize, Serialize};

pub use cad_mech::{GearType, Hand};

/// Tooth size: metric module or diametral pitch (teeth per inch of pitch diameter).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum GearSize {
    Module(Expr),
    DiametralPitch(Expr),
}

/// Optional hub on the back (−normal) side.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GearHub {
    pub diameter: Expr,
    pub length: Expr,
}

/// Key size override (None in [`GearFeature::key`] = DIN 6885 from the bore).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeyOverride {
    pub width: Expr,
    pub depth: Expr,
}

/// Tip relief of the involute flanks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TipReliefDef {
    /// Material removed at the tip (normal to the flank).
    pub amount: Expr,
    /// Diameter where the relief starts; empty = outside Ø − 1.2 × module.
    #[serde(default)]
    pub start_diameter: Expr,
    #[serde(default)]
    pub parabolic: bool,
}

/// Spline standard of a spline bore.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum SplineKind {
    /// ISO 14 straight-sided.
    #[default]
    Straight,
    /// DIN 5480 involute (30°).
    Involute,
}

/// Spline bore: a table designation ("6x23x26", "W25x1.25x18") or custom sizes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SplineDef {
    pub kind: SplineKind,
    /// Table designation; empty = use the custom values below.
    pub size: String,
    /// Straight: number of slots, minor / major diameter, slot width.
    pub count: Expr,
    pub minor: Expr,
    pub major: Expr,
    pub width: Expr,
    /// Involute: module, teeth, reference diameter d_B.
    pub module: Expr,
    pub teeth: Expr,
    pub ref_diameter: Expr,
}

impl Default for SplineDef {
    fn default() -> Self {
        let e = Expr::new;
        SplineDef {
            kind: SplineKind::Straight,
            size: "6x23x26".into(),
            count: e("6"),
            minor: e("23 mm"),
            major: e("26 mm"),
            width: e("6 mm"),
            module: e("1.25 mm"),
            teeth: e("18"),
            ref_diameter: e("25 mm"),
        }
    }
}

/// All numeric parameters are expressions. Missing fields deserialize to
/// the default gear (spur, z 24, m 2, 20°, 10 mm wide, 8 mm keyed bore).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GearFeature {
    pub gear_type: GearType,
    /// Tooth count (rack: teeth along the rack).
    pub teeth: Expr,
    pub size: GearSize,
    /// Normal pressure angle.
    pub pressure_angle: Expr,
    /// Helix angle (helical / herringbone).
    pub helix_angle: Expr,
    pub hand: Hand,
    /// Profile shift coefficient (unitless).
    pub profile_shift: Expr,
    /// Addendum / dedendum / root fillet coefficients (× module).
    pub addendum: Expr,
    pub dedendum: Expr,
    pub root_fillet: Expr,
    /// Circular backlash (length).
    pub backlash: Expr,
    /// Face width (gear thickness); worm: worm length.
    pub face_width: Expr,
    /// Bore diameter, 0 = no hole.
    pub bore: Expr,
    pub keyed: bool,
    pub key: Option<KeyOverride>,
    /// D-flat: distance of the flat from the bore centre.
    pub flat: Option<Expr>,
    pub hub: Option<GearHub>,
    /// Spline hub profile instead of the round bore (keyway / flat ignored).
    pub spline: Option<SplineDef>,
    /// Optional tip relief.
    pub tip_relief: Option<TipReliefDef>,
    /// Bevel: spiral angle (0 = straight bevel).
    pub spiral_angle: Expr,
    /// Internal gear: ring outer diameter (0 = automatic).
    pub rim_diameter: Expr,
    /// Rack: material below the roots (0 = 2 × module).
    pub rack_height: Expr,
    /// Bevel: teeth of the mating gear (0 = same → 45° miter).
    pub mate_teeth: Expr,
    /// Worm / worm wheel: thread starts.
    pub starts: Expr,
    /// Worm / worm wheel: worm pitch diameter (0 = 10 × module).
    pub worm_diameter: Expr,
    /// Placement: sketch plane, offset along its normal, position in the
    /// plane and rotation about the normal.
    pub plane: PlaneRef,
    pub offset: Expr,
    pub position: [Expr; 2],
    pub rotation: Expr,
    pub op: BodyOp,
}

impl Default for GearFeature {
    fn default() -> Self {
        let e = Expr::new;
        GearFeature {
            gear_type: GearType::Spur,
            teeth: e("24"),
            size: GearSize::Module(e("2 mm")),
            pressure_angle: e("20 deg"),
            helix_angle: e("20 deg"),
            hand: Hand::Right,
            profile_shift: e("0"),
            addendum: e("1"),
            dedendum: e("1.25"),
            root_fillet: e("0.38"),
            backlash: e("0 mm"),
            face_width: e("10 mm"),
            bore: e("8 mm"),
            keyed: true,
            key: None,
            flat: None,
            hub: None,
            spline: None,
            tip_relief: None,
            spiral_angle: e("0 deg"),
            rim_diameter: e("0 mm"),
            rack_height: e("0 mm"),
            mate_teeth: e("0"),
            starts: e("1"),
            worm_diameter: e("0 mm"),
            plane: PlaneRef::Top,
            offset: e("0 mm"),
            position: [e("0 mm"), e("0 mm")],
            rotation: e("0 deg"),
            op: BodyOp::default(),
        }
    }
}
