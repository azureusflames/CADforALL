//! Length / plane-angle units of representation contexts.

use crate::step::parser::{Entity, StepFile, Value};

/// (mm per file length unit, radians per file angle unit).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Units {
    pub len: f64,
    pub ang: f64,
}

impl Default for Units {
    fn default() -> Self {
        Units { len: 1.0, ang: 1.0 }
    }
}

fn prefix(p: Option<&str>) -> f64 {
    match p {
        Some("EXA") => 1e18,
        Some("PETA") => 1e15,
        Some("TERA") => 1e12,
        Some("GIGA") => 1e9,
        Some("MEGA") => 1e6,
        Some("KILO") => 1e3,
        Some("HECTO") => 1e2,
        Some("DECA") => 1e1,
        Some("DECI") => 1e-1,
        Some("CENTI") => 1e-2,
        Some("MILLI") => 1e-3,
        Some("MICRO") => 1e-6,
        Some("NANO") => 1e-9,
        Some("PICO") => 1e-12,
        _ => 1.0,
    }
}

/// Factor of a unit entity into mm (length) or radians (angle).
fn unit_factor(f: &StepFile, e: &Entity, depth: usize) -> Option<f64> {
    if depth > 8 {
        return None;
    }
    if let Some(si) = e.part("SI_UNIT") {
        let base = match si.get(1).and_then(|v| v.as_enum()) {
            Some("METRE") => 1000.0,
            Some("RADIAN") | Some("STERADIAN") => 1.0,
            _ => return None,
        };
        return Some(base * prefix(si.first().and_then(|v| v.as_enum())));
    }
    if let Some(cb) = e.part("CONVERSION_BASED_UNIT") {
        let name = cb.first().and_then(|v| v.as_str()).unwrap_or("").to_ascii_uppercase();
        let measure = cb.get(1).and_then(|v| f.deref(v));
        let from_measure = measure.and_then(|m| {
            let a = m.args();
            let val = a.first()?.as_f64()?;
            let inner = f.deref(a.get(1)?)?;
            Some(val * unit_factor(f, inner, depth + 1)?)
        });
        return from_measure.filter(|v| v.is_finite() && *v > 0.0).or(match name.as_str() {
            "INCH" => Some(25.4),
            "FOOT" => Some(304.8),
            "DEGREE" | "DEGREES" => Some(std::f64::consts::PI / 180.0),
            _ => None,
        });
    }
    None
}

/// Units of a GLOBAL_UNIT_ASSIGNED_CONTEXT entity.
pub fn context_units(f: &StepFile, ctx: &Entity) -> Units {
    let mut u = Units::default();
    let Some(list) = ctx.part("GLOBAL_UNIT_ASSIGNED_CONTEXT").and_then(|a| a.first()).and_then(Value::as_list) else {
        return u;
    };
    for unit in list.iter().filter_map(|v| f.deref(v)) {
        if unit.has("LENGTH_UNIT") {
            if let Some(v) = unit_factor(f, unit, 0) {
                u.len = v;
            }
        } else if unit.has("PLANE_ANGLE_UNIT")
            && let Some(v) = unit_factor(f, unit, 0) {
                u.ang = v;
            }
    }
    u
}

/// Units of a `REPRESENTATION` / `SHAPE_REPRESENTATION` entity's context (`arg(2)`).
pub fn rep_units(f: &StepFile, rep_id: u64) -> Option<Units> {
    let rep = f.get(rep_id)?;
    let args = if rep.is_complex() {
        rep.part("REPRESENTATION").or_else(|| rep.part("SHAPE_REPRESENTATION"))?
    } else {
        rep.args()
    };
    let ctx = f.deref(args.get(2)?)?;
    ctx.has("GLOBAL_UNIT_ASSIGNED_CONTEXT").then(|| context_units(f, ctx))
}

/// Units of the first unit-bearing context in the file (fallback).
pub fn file_units(f: &StepFile) -> Units {
    f.of_kind("GLOBAL_UNIT_ASSIGNED_CONTEXT").first().map(|c| context_units(f, c)).unwrap_or_default()
}
