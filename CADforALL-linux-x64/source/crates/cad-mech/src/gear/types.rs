//! Gear specification (plain values in mm / radians).

use serde::{Deserialize, Serialize};

/// The gear types offered by the Gear feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum GearType {
    /// Straight-toothed cylindrical gear (the "regular" gear).
    #[default]
    Spur,
    Helical,
    /// Double helical: two opposite helical halves.
    Herringbone,
    /// Ring gear with internal teeth.
    Internal,
    Rack,
    /// Straight bevel gear (Tredgold approximation).
    Bevel,
    Worm,
    WormWheel,
}

impl GearType {
    pub const ALL: [GearType; 8] = [
        GearType::Spur,
        GearType::Helical,
        GearType::Herringbone,
        GearType::Internal,
        GearType::Rack,
        GearType::Bevel,
        GearType::Worm,
        GearType::WormWheel,
    ];
    pub fn label(self) -> &'static str {
        match self {
            GearType::Spur => "Spur",
            GearType::Helical => "Helical",
            GearType::Herringbone => "Herringbone",
            GearType::Internal => "Internal / ring",
            GearType::Rack => "Rack",
            GearType::Bevel => "Bevel",
            GearType::Worm => "Worm",
            GearType::WormWheel => "Worm wheel",
        }
    }
    /// Short lowercase keyword (automation protocol).
    pub fn keyword(self) -> &'static str {
        match self {
            GearType::Spur => "spur",
            GearType::Helical => "helical",
            GearType::Herringbone => "herringbone",
            GearType::Internal => "internal",
            GearType::Rack => "rack",
            GearType::Bevel => "bevel",
            GearType::Worm => "worm",
            GearType::WormWheel => "worm_wheel",
        }
    }
    pub fn from_keyword(s: &str) -> Option<GearType> {
        let s = s.to_ascii_lowercase().replace([' ', '-', '/'], "_");
        GearType::ALL.into_iter().find(|t| t.keyword() == s || (s == "ring" && *t == GearType::Internal) || (s == "wormwheel" && *t == GearType::WormWheel))
    }
    /// Uses a helix angle parameter.
    pub fn has_helix(self) -> bool {
        matches!(self, GearType::Helical | GearType::Herringbone)
    }
    /// Can have a bore / keyway / hub.
    pub fn has_bore(self) -> bool {
        !matches!(self, GearType::Rack | GearType::Internal)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Hand {
    #[default]
    Right,
    Left,
}

impl Hand {
    pub fn sign(self) -> f64 {
        match self {
            Hand::Right => 1.0,
            Hand::Left => -1.0,
        }
    }
}

/// Keyway in the bore (hub side of a parallel key).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Keyway {
    /// Key width b.
    pub width: f64,
    /// Depth into the hub from the bore surface (t2).
    pub depth: f64,
}

/// Shaft hole. `diameter` 0 = no hole.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Bore {
    pub diameter: f64,
    pub keyway: Option<Keyway>,
    /// D-flat: distance of the flat from the bore centre.
    pub flat: Option<f64>,
    /// Spline hub profile instead of a round bore (keyway / flat ignored).
    #[serde(default)]
    pub spline: Option<super::spline::SplineBore>,
}

/// Cylindrical hub on the back (−Z) side.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hub {
    pub diameter: f64,
    pub length: f64,
}

/// Everything needed to build one gear (lengths mm, angles rad).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GearSpec {
    pub kind: GearType,
    /// Tooth count (rack: number of teeth along its length; worm: unused).
    pub teeth: usize,
    /// Normal module (worm / worm wheel: axial module of the worm).
    pub module: f64,
    /// Normal pressure angle.
    pub pressure_angle: f64,
    /// Helix angle (helical, herringbone, rack).
    pub helix_angle: f64,
    pub hand: Hand,
    /// Profile shift coefficient x (multiples of the module).
    pub profile_shift: f64,
    /// Addendum coefficient (1.0 standard).
    pub addendum: f64,
    /// Dedendum coefficient (1.25 standard).
    pub dedendum: f64,
    /// Root fillet radius coefficient of the basic rack (0.38 standard).
    pub root_fillet: f64,
    /// Circular backlash allowance in mm (each gear's teeth are thinned by half).
    pub backlash: f64,
    /// Face width (gear thickness); worm: worm length.
    pub face_width: f64,
    pub bore: Bore,
    pub hub: Option<Hub>,
    /// Internal gear: outer ring diameter (0 = root diameter + 6 m).
    pub rim_diameter: f64,
    /// Rack: material below the tooth roots (0 = 2 m).
    pub rack_height: f64,
    /// Bevel: teeth of the mating gear (shaft angle 90°); 0 = same (miter).
    pub mate_teeth: usize,
    /// Worm / worm wheel: number of thread starts of the worm.
    pub starts: usize,
    /// Worm / worm wheel: pitch diameter of the worm (0 = 10 m).
    pub worm_diameter: f64,
    /// Optional tip relief of the involute flanks.
    #[serde(default)]
    pub tip_relief: Option<super::relief::TipRelief>,
    /// Bevel: spiral angle at the mean cone distance (0 = straight bevel).
    #[serde(default)]
    pub spiral_angle: f64,
}

impl Default for GearSpec {
    /// The default gear: spur, z = 24, m = 2, 20°, 10 mm wide, 8 mm keyed bore.
    fn default() -> Self {
        GearSpec {
            kind: GearType::Spur,
            teeth: 24,
            module: 2.0,
            pressure_angle: 20f64.to_radians(),
            helix_angle: 20f64.to_radians(),
            hand: Hand::Right,
            profile_shift: 0.0,
            addendum: 1.0,
            dedendum: 1.25,
            root_fillet: 0.38,
            backlash: 0.0,
            face_width: 10.0,
            bore: Bore { diameter: 8.0, keyway: Some(Keyway { width: 2.0, depth: 1.0 }), flat: None, spline: None },
            hub: None,
            rim_diameter: 0.0,
            rack_height: 0.0,
            mate_teeth: 0,
            starts: 1,
            worm_diameter: 0.0,
            tip_relief: None,
            spiral_angle: 0.0,
        }
    }
}

impl GearSpec {
    /// Effective helix angle of the transverse profile generation.
    pub fn effective_helix(&self) -> f64 {
        match self.kind {
            GearType::Helical | GearType::Herringbone => self.helix_angle,
            GearType::WormWheel => self.worm_lead_angle(),
            _ => 0.0,
        }
    }
    /// Worm pitch diameter (default 10 m).
    pub fn worm_pitch_diameter(&self) -> f64 {
        if self.worm_diameter > 0.0 { self.worm_diameter } else { 10.0 * self.module }
    }
    /// Worm lead angle γ = atan(starts · m / d1).
    pub fn worm_lead_angle(&self) -> f64 {
        (self.starts.max(1) as f64 * self.module / self.worm_pitch_diameter()).atan()
    }
    /// Check basic ranges (shared by all builders).
    pub fn validate(&self) -> crate::MResult<()> {
        use crate::error::invalid;
        if !(self.module.is_finite() && self.module > 0.0) {
            return invalid("module must be positive");
        }
        if self.kind != GearType::Worm && self.teeth < 3 {
            return invalid("a gear needs at least 3 teeth");
        }
        if self.teeth > 2000 {
            return invalid("too many teeth (max 2000)");
        }
        let pa = self.pressure_angle.to_degrees();
        if !(5.0..=45.0).contains(&pa) {
            return invalid("pressure angle must be between 5° and 45°");
        }
        if self.effective_helix().abs().to_degrees() > 60.0 {
            return invalid("helix angle must be at most 60°");
        }
        if self.spiral_angle.abs().to_degrees() > 45.0 {
            return invalid("spiral angle must be at most 45°");
        }
        if !(self.face_width.is_finite() && self.face_width > 0.0) {
            return invalid("face width must be positive");
        }
        if self.addendum < 0.0 || self.dedendum <= 0.0 || self.root_fillet < 0.0 {
            return invalid("addendum, dedendum and root fillet must not be negative");
        }
        if self.kind == GearType::Worm && !(1..=12).contains(&self.starts) {
            return invalid("worm starts must be between 1 and 12");
        }
        Ok(())
    }
}
