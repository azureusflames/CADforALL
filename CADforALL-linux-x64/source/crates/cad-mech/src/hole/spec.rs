//! Hole specification (type, purpose, standard size, fit, screw head and
//! overrides) and its resolution to concrete diameters / depths.

use super::clearance::{clearance_diameter, FitClass};
use super::heads::{counterbore, countersink, Counterbore, Countersink, ScrewHead};
use super::tap_drill::tap_drill;
use crate::error::{invalid, MResult};
use crate::thread::{find_size, ThreadSize, ThreadStandard};
use serde::{Deserialize, Serialize};

/// Shape at the hole entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum HoleType {
    #[default]
    Simple,
    Counterbore,
    Countersink,
    /// A larger drilled step with a conical (drill point) shoulder.
    Counterdrill,
}

impl HoleType {
    pub const ALL: [HoleType; 4] = [HoleType::Simple, HoleType::Counterbore, HoleType::Countersink, HoleType::Counterdrill];
    pub fn label(self) -> &'static str {
        match self {
            HoleType::Simple => "Simple",
            HoleType::Counterbore => "Counterbore",
            HoleType::Countersink => "Countersink",
            HoleType::Counterdrill => "Counterdrill",
        }
    }
    pub fn keyword(self) -> &'static str {
        match self {
            HoleType::Simple => "simple",
            HoleType::Counterbore => "counterbore",
            HoleType::Countersink => "countersink",
            HoleType::Counterdrill => "counterdrill",
        }
    }
    pub fn from_keyword(s: &str) -> Option<HoleType> {
        match s.trim().to_ascii_lowercase().replace([' ', '-', '_'], "").as_str() {
            "simple" | "plain" | "drill" => Some(HoleType::Simple),
            "counterbore" | "cbore" | "cb" => Some(HoleType::Counterbore),
            "countersink" | "csink" | "csk" | "cs" => Some(HoleType::Countersink),
            "counterdrill" | "cdrill" => Some(HoleType::Counterdrill),
            _ => None,
        }
    }
}

/// What the hole is for: a screw passes through, a screw is threaded in,
/// or a plain hole of a given diameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum HolePurpose {
    #[default]
    Clearance,
    Tapped,
    /// Diameter entered directly (no standard size).
    Custom,
}

impl HolePurpose {
    pub const ALL: [HolePurpose; 3] = [HolePurpose::Clearance, HolePurpose::Tapped, HolePurpose::Custom];
    pub fn label(self) -> &'static str {
        match self {
            HolePurpose::Clearance => "Clearance",
            HolePurpose::Tapped => "Tapped",
            HolePurpose::Custom => "Custom diameter",
        }
    }
    pub fn keyword(self) -> &'static str {
        match self {
            HolePurpose::Clearance => "clearance",
            HolePurpose::Tapped => "tapped",
            HolePurpose::Custom => "custom",
        }
    }
    pub fn from_keyword(s: &str) -> Option<HolePurpose> {
        match s.trim().to_ascii_lowercase().as_str() {
            "clearance" | "clear" => Some(HolePurpose::Clearance),
            "tapped" | "tap" | "threaded" => Some(HolePurpose::Tapped),
            "custom" | "plain" | "diameter" => Some(HolePurpose::Custom),
            _ => None,
        }
    }
}

/// Everything that determines the hole's dimensions. `None` overrides mean
/// "from the tables".
#[derive(Clone, Debug, PartialEq, Default)]
pub struct HoleSpec {
    pub hole_type: HoleType,
    pub purpose: HolePurpose,
    pub standard: ThreadStandard,
    /// Size designation ("M6", "M10x1", "1/4-20").
    pub size: String,
    pub fit: FitClass,
    pub head: ScrewHead,
    pub diameter: Option<f64>,
    pub cbore_diameter: Option<f64>,
    pub cbore_depth: Option<f64>,
    pub csink_diameter: Option<f64>,
    pub csink_angle: Option<f64>,
    pub cdrill_diameter: Option<f64>,
    pub cdrill_depth: Option<f64>,
    pub cdrill_angle: Option<f64>,
}

/// Counterdrill step: diameter, depth (to the start of the cone), angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Counterdrill {
    pub diameter: f64,
    pub depth: f64,
    pub angle: f64,
}

/// Resolved dimensions (mm, radians).
#[derive(Clone, Debug, PartialEq)]
pub struct HoleDims {
    pub hole_type: HoleType,
    pub purpose: HolePurpose,
    /// Drilled diameter (clearance Ø, tap drill Ø or the custom Ø).
    pub diameter: f64,
    pub cbore: Option<Counterbore>,
    pub csink: Option<Countersink>,
    pub cdrill: Option<Counterdrill>,
    /// Thread of a tapped hole (or the screw of a clearance hole).
    pub thread: Option<ThreadSize>,
    pub standard: ThreadStandard,
}

impl HoleDims {
    /// Diameter at the hole entry.
    pub fn entry_diameter(&self) -> f64 {
        match self.hole_type {
            HoleType::Counterbore => self.cbore.map_or(self.diameter, |c| c.diameter),
            HoleType::Countersink => self.csink.map_or(self.diameter, |c| c.diameter),
            HoleType::Counterdrill => self.cdrill.map_or(self.diameter, |c| c.diameter),
            HoleType::Simple => self.diameter,
        }
    }
}

pub fn is_inch(std: ThreadStandard) -> bool {
    matches!(std, ThreadStandard::Unc | ThreadStandard::Unf)
}

fn positive(v: Option<f64>, what: &str) -> MResult<Option<f64>> {
    match v {
        Some(x) if !x.is_finite() || x <= 0.0 => invalid(format!("{what} must be positive")),
        o => Ok(o),
    }
}

/// Resolve a spec to dimensions using the tables (ISO 273 / ASME B18.2.8,
/// DIN 974-1, ISO 15065, ASME B18.3, tap-drill tables).
pub fn resolve(s: &HoleSpec) -> MResult<HoleDims> {
    let inch = is_inch(s.standard);
    let thread = if s.purpose == HolePurpose::Custom || s.standard == ThreadStandard::Custom {
        None
    } else {
        Some(find_size(s.standard, &s.size).ok_or_else(|| crate::MechError::Invalid(format!("unknown {} size '{}'", s.standard.label(), s.size)))?)
    };
    let nominal = thread.as_ref().map(|t| t.major);
    let diameter = match (positive(s.diameter, "hole diameter")?, s.purpose, &thread) {
        (Some(d), _, _) => d,
        (None, HolePurpose::Clearance, Some(t)) => clearance_diameter(t.major, s.fit, inch).unwrap_or_else(|| (t.major * 1.1 * 10.0).round() / 10.0),
        (None, HolePurpose::Tapped, Some(t)) => tap_drill(s.standard, t),
        _ => return invalid("enter the hole diameter"),
    };
    let base = nominal.unwrap_or(diameter);
    let tapped = s.purpose == HolePurpose::Tapped;
    let cbore = (s.hole_type == HoleType::Counterbore)
        .then(|| {
            let table = if tapped { None } else { nominal.and_then(|n| counterbore(s.head, n, inch)) };
            let est = table.unwrap_or(Counterbore { diameter: (base * 1.7 + 1.0).round(), depth: base + 0.5 });
            Ok::<_, crate::MechError>(Counterbore {
                diameter: positive(s.cbore_diameter, "counterbore diameter")?.unwrap_or(est.diameter),
                depth: positive(s.cbore_depth, "counterbore depth")?.unwrap_or(est.depth),
            })
        })
        .transpose()?;
    let csink = (s.hole_type == HoleType::Countersink)
        .then(|| {
            let table = if tapped { None } else { nominal.and_then(|n| countersink(n, inch)) };
            let est = table.unwrap_or(Countersink {
                diameter: if tapped { (base * 1.1 * 10.0).round() / 10.0 } else { 2.0 * base + 0.4 },
                angle: 90f64.to_radians(),
            });
            Ok::<_, crate::MechError>(Countersink {
                diameter: positive(s.csink_diameter, "countersink diameter")?.unwrap_or(est.diameter),
                angle: positive(s.csink_angle, "countersink angle")?.unwrap_or(est.angle),
            })
        })
        .transpose()?;
    let cdrill = (s.hole_type == HoleType::Counterdrill)
        .then(|| {
            let d_est = nominal.and_then(|n| clearance_diameter(n, FitClass::Normal, inch)).unwrap_or(base * 1.1).max(diameter + 0.5);
            Ok::<_, crate::MechError>(Counterdrill {
                diameter: positive(s.cdrill_diameter, "counterdrill diameter")?.unwrap_or(d_est),
                depth: positive(s.cdrill_depth, "counterdrill depth")?.unwrap_or((base * 0.6 * 10.0).round() / 10.0),
                angle: positive(s.cdrill_angle, "counterdrill angle")?.unwrap_or(118f64.to_radians()),
            })
        })
        .transpose()?;
    if let Some(c) = cbore
        && c.diameter <= diameter
    {
        return invalid(format!("counterbore Ø{:.2} must be larger than the hole Ø{diameter:.2}", c.diameter));
    }
    if let Some(c) = csink {
        if c.diameter <= diameter {
            return invalid(format!("countersink Ø{:.2} must be larger than the hole Ø{diameter:.2}", c.diameter));
        }
        if c.angle >= std::f64::consts::PI {
            return invalid("countersink angle must be below 180°");
        }
    }
    if let Some(c) = cdrill {
        if c.diameter <= diameter {
            return invalid(format!("counterdrill Ø{:.2} must be larger than the hole Ø{diameter:.2}", c.diameter));
        }
        if c.angle >= std::f64::consts::PI {
            return invalid("counterdrill angle must be below 180°");
        }
    }
    Ok(HoleDims { hole_type: s.hole_type, purpose: s.purpose, diameter, cbore, csink, cdrill, thread, standard: s.standard })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(t: HoleType, p: HolePurpose, size: &str) -> HoleSpec {
        HoleSpec { hole_type: t, purpose: p, size: size.into(), ..HoleSpec::default() }
    }

    #[test]
    fn clearance_m3_m6_m10() {
        for (s, d) in [("M3", 3.4), ("M6", 6.6), ("M10", 11.0)] {
            assert_eq!(resolve(&spec(HoleType::Simple, HolePurpose::Clearance, s)).unwrap().diameter, d);
        }
    }

    #[test]
    fn counterbore_and_countersink_m6() {
        let c = resolve(&spec(HoleType::Counterbore, HolePurpose::Clearance, "M6")).unwrap();
        assert_eq!(c.cbore.unwrap(), Counterbore { diameter: 11.0, depth: 6.5 });
        assert_eq!(c.entry_diameter(), 11.0);
        let k = resolve(&HoleSpec { head: ScrewHead::Countersunk, ..spec(HoleType::Countersink, HolePurpose::Clearance, "M6") }).unwrap();
        assert_eq!(k.csink.unwrap().diameter, 12.4);
    }

    #[test]
    fn overrides_and_errors() {
        let c = resolve(&HoleSpec { cbore_depth: Some(8.0), ..spec(HoleType::Counterbore, HolePurpose::Clearance, "M6") }).unwrap();
        assert_eq!(c.cbore.unwrap().depth, 8.0);
        assert!(resolve(&HoleSpec { cbore_diameter: Some(5.0), ..spec(HoleType::Counterbore, HolePurpose::Clearance, "M6") }).is_err());
        assert!(resolve(&spec(HoleType::Simple, HolePurpose::Clearance, "M7")).is_err());
        assert!(resolve(&spec(HoleType::Simple, HolePurpose::Custom, "")).is_err());
        let c = resolve(&HoleSpec { diameter: Some(4.0), ..spec(HoleType::Simple, HolePurpose::Custom, "") }).unwrap();
        assert_eq!(c.diameter, 4.0);
    }

    #[test]
    fn tapped_uses_tap_drill() {
        let t = resolve(&spec(HoleType::Simple, HolePurpose::Tapped, "M6")).unwrap();
        assert_eq!(t.diameter, 5.0);
        assert_eq!(t.thread.unwrap().pitch, 1.0);
        let u = resolve(&HoleSpec { standard: ThreadStandard::Unc, ..spec(HoleType::Simple, HolePurpose::Clearance, "1/4-20") }).unwrap();
        assert!((u.diameter - 0.281 * 25.4).abs() < 1e-9);
    }
}
