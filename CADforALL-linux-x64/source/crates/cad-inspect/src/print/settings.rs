//! Print-check settings (GUI settings page, automation arguments).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrintSettings {
    /// Build direction ("up" of the printer) in model coordinates.
    pub build_dir: [f64; 3],
    /// Faces leaning more than this from vertical (downward) need support, degrees.
    pub overhang_angle_deg: f64,
    /// Minimum wall thickness, mm (default 0.8 = two 0.4 mm lines).
    pub min_wall: f64,
    /// Smallest hole diameter that prints cleanly, mm.
    pub min_hole: f64,
    /// Smallest pin / boss diameter that prints reliably, mm.
    pub min_pin: f64,
    /// Build volume X × Y × Z, mm.
    pub bed: [f64; 3],
    /// Keep-out margin around the bed edge, mm.
    pub bed_margin: f64,
    /// Filament density, g/cm³ (PLA 1.24, PETG 1.27, ABS 1.04).
    pub density: f64,
    /// Filament diameter, mm.
    pub filament_diameter: f64,
}

impl Default for PrintSettings {
    fn default() -> Self {
        PrintSettings {
            build_dir: [0.0, 0.0, 1.0],
            overhang_angle_deg: 45.0,
            min_wall: 0.8,
            min_hole: 2.0,
            min_pin: 2.0,
            bed: [220.0, 220.0, 250.0],
            bed_margin: 2.0,
            density: 1.24,
            filament_diameter: 1.75,
        }
    }
}

impl PrintSettings {
    pub fn up(&self) -> cad_core::DVec3 {
        let v = cad_core::DVec3::from_array(self.build_dir).normalize_or_zero();
        if v == cad_core::DVec3::ZERO { cad_core::DVec3::Z } else { v }
    }
}
