//! Arguments → `PrintSettings`.

use crate::engine::Ctx;
use crate::protocol::args::{BodyRef, Qty};
use crate::protocol::{CmdError, CmdResult};
use crate::select::dir::parse_dir;
use cad_inspect::print::PrintSettings;
use serde_json::Value;

/// The common fields of the three print commands.
pub struct Common<'a> {
    pub bodies: Option<&'a Vec<BodyRef>>,
    pub build_direction: Option<&'a Value>,
    pub overhang_angle: Option<f64>,
    pub min_wall: Option<&'a Qty>,
    pub min_hole: Option<&'a Qty>,
    pub min_pin: Option<&'a Qty>,
    pub bed: Option<[f64; 3]>,
    pub density: Option<f64>,
    pub filament_diameter: Option<f64>,
}

macro_rules! common {
    ($a:expr) => {
        $crate::inspect::settings::Common {
            bodies: $a.bodies.as_ref(),
            build_direction: $a.build_direction.as_ref(),
            overhang_angle: $a.overhang_angle,
            min_wall: $a.min_wall.as_ref(),
            min_hole: $a.min_hole.as_ref(),
            min_pin: $a.min_pin.as_ref(),
            bed: $a.bed,
            density: $a.density,
            filament_diameter: $a.filament_diameter,
        }
    };
}
pub(crate) use common;

impl Ctx<'_> {
    pub(crate) fn print_settings(&self, c: &Common) -> CmdResult<PrintSettings> {
        let mut s = PrintSettings::default();
        if let Some(d) = c.build_direction {
            s.build_dir = parse_dir(d)?.to_array();
        }
        if let Some(a) = c.overhang_angle {
            if !(0.0..90.0).contains(&a) {
                return Err(CmdError::invalid("overhang_angle must be between 0 and 90 degrees"));
            }
            s.overhang_angle_deg = a;
        }
        let pos = |q: Option<&Qty>, what: &str, d: f64| -> CmdResult<f64> {
            match q {
                Some(q) => {
                    let v = self.eval_length(q)?;
                    if v > 0.0 { Ok(v) } else { Err(CmdError::invalid(format!("{what} must be positive"))) }
                }
                None => Ok(d),
            }
        };
        s.min_wall = pos(c.min_wall, "min_wall", s.min_wall)?;
        s.min_hole = pos(c.min_hole, "min_hole", s.min_hole)?;
        s.min_pin = pos(c.min_pin, "min_pin", s.min_pin)?;
        if let Some(b) = c.bed {
            if b.iter().any(|v| *v <= 0.0) {
                return Err(CmdError::invalid("bed sizes must be positive"));
            }
            s.bed = b.map(|v| self.mm(v));
        }
        if let Some(d) = c.density {
            s.density = d;
        }
        if let Some(d) = c.filament_diameter {
            s.filament_diameter = d;
        }
        Ok(s)
    }
}
