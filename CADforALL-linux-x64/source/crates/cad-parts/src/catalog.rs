//! The part catalog: categories, part kinds, their sizes and standard lengths.

use crate::tables;
use serde::{Deserialize, Serialize};

/// Library tree level 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Category {
    Screws,
    Nuts,
    Washers,
    Inserts,
    Bearings,
    Pins,
    Imperial,
}

impl Category {
    pub const ALL: [Category; 7] =
        [Category::Screws, Category::Nuts, Category::Washers, Category::Inserts, Category::Bearings, Category::Pins, Category::Imperial];
    pub fn label(self) -> &'static str {
        match self {
            Category::Screws => "Screws & bolts",
            Category::Nuts => "Nuts",
            Category::Washers => "Washers",
            Category::Inserts => "Heat-set inserts",
            Category::Bearings => "Ball bearings",
            Category::Pins => "Dowel pins",
            Category::Imperial => "Imperial (inch)",
        }
    }
    /// Part kinds of this category, in display order.
    pub fn parts(self) -> Vec<PartKind> {
        PartKind::ALL.iter().copied().filter(|k| k.category() == self).collect()
    }
}

/// One table-driven part type (library tree level 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum PartKind {
    /// ISO 4762 hexagon socket head cap screw.
    #[default]
    SocketHeadCapScrew,
    /// ISO 4014 hexagon head bolt (partially threaded).
    HexBolt,
    /// ISO 4017 hexagon head screw (fully threaded).
    HexScrew,
    /// ISO 7380-1 button head socket screw.
    ButtonHeadScrew,
    /// ISO 10642 countersunk socket head screw.
    CountersunkScrew,
    /// ISO 4026 socket set screw, flat point.
    SetScrew,
    /// ISO 4032 hexagon nut.
    HexNut,
    /// ISO 7040 prevailing torque (nylon insert) hexagon nut.
    NylonLockNut,
    /// ISO 7089 plain washer, normal series.
    FlatWasher,
    /// DIN 127 B spring lock washer.
    SpringWasher,
    /// Threaded heat-set insert for plastics (3D printing).
    HeatSetInsert,
    /// Deep groove ball bearing (6xx, 60xx, 62xx, MR).
    BallBearing,
    /// ISO 8734 parallel (dowel) pin, hardened.
    DowelPin,
    /// ASME B18.3 UNC socket head cap screw.
    UncSocketHeadCapScrew,
    /// ASME B18.2.2 / B18.6.3 UNC hex nut.
    UncHexNut,
    /// ASME B18.22.1 (SAE) flat washer.
    SaeFlatWasher,
}

impl PartKind {
    pub const ALL: [PartKind; 16] = [
        PartKind::SocketHeadCapScrew,
        PartKind::HexBolt,
        PartKind::HexScrew,
        PartKind::ButtonHeadScrew,
        PartKind::CountersunkScrew,
        PartKind::SetScrew,
        PartKind::HexNut,
        PartKind::NylonLockNut,
        PartKind::FlatWasher,
        PartKind::SpringWasher,
        PartKind::HeatSetInsert,
        PartKind::BallBearing,
        PartKind::DowelPin,
        PartKind::UncSocketHeadCapScrew,
        PartKind::UncHexNut,
        PartKind::SaeFlatWasher,
    ];

    pub fn category(self) -> Category {
        use PartKind::*;
        match self {
            SocketHeadCapScrew | HexBolt | HexScrew | ButtonHeadScrew | CountersunkScrew | SetScrew => Category::Screws,
            HexNut | NylonLockNut => Category::Nuts,
            FlatWasher | SpringWasher => Category::Washers,
            HeatSetInsert => Category::Inserts,
            BallBearing => Category::Bearings,
            DowelPin => Category::Pins,
            UncSocketHeadCapScrew | UncHexNut | SaeFlatWasher => Category::Imperial,
        }
    }

    /// Display name with the standard.
    pub fn label(self) -> &'static str {
        use PartKind::*;
        match self {
            SocketHeadCapScrew => "Socket head cap screw (ISO 4762)",
            HexBolt => "Hex bolt (ISO 4014)",
            HexScrew => "Hex screw, full thread (ISO 4017)",
            ButtonHeadScrew => "Button head screw (ISO 7380)",
            CountersunkScrew => "Countersunk screw (ISO 10642)",
            SetScrew => "Set screw, flat point (ISO 4026)",
            HexNut => "Hex nut (ISO 4032)",
            NylonLockNut => "Nylon lock nut (ISO 7040)",
            FlatWasher => "Flat washer (ISO 7089)",
            SpringWasher => "Spring washer (DIN 127 B)",
            HeatSetInsert => "Heat-set insert",
            BallBearing => "Deep groove ball bearing",
            DowelPin => "Dowel pin (ISO 8734)",
            UncSocketHeadCapScrew => "UNC socket head cap screw (ASME B18.3)",
            UncHexNut => "UNC hex nut (ASME B18.2.2)",
            SaeFlatWasher => "SAE flat washer (ASME B18.22.1)",
        }
    }

    /// Short name used for feature names / designations ("SHCS").
    pub fn short(self) -> &'static str {
        use PartKind::*;
        match self {
            SocketHeadCapScrew => "ISO 4762",
            HexBolt => "ISO 4014",
            HexScrew => "ISO 4017",
            ButtonHeadScrew => "ISO 7380",
            CountersunkScrew => "ISO 10642",
            SetScrew => "ISO 4026",
            HexNut => "ISO 4032",
            NylonLockNut => "ISO 7040",
            FlatWasher => "ISO 7089",
            SpringWasher => "DIN 127 B",
            HeatSetInsert => "Insert",
            BallBearing => "Bearing",
            DowelPin => "ISO 8734",
            UncSocketHeadCapScrew => "SHCS",
            UncHexNut => "Hex nut",
            SaeFlatWasher => "SAE washer",
        }
    }

    /// Automation keyword (snake_case).
    pub fn keyword(self) -> &'static str {
        use PartKind::*;
        match self {
            SocketHeadCapScrew => "socket_head_cap_screw",
            HexBolt => "hex_bolt",
            HexScrew => "hex_screw",
            ButtonHeadScrew => "button_head_screw",
            CountersunkScrew => "countersunk_screw",
            SetScrew => "set_screw",
            HexNut => "hex_nut",
            NylonLockNut => "nylon_lock_nut",
            FlatWasher => "flat_washer",
            SpringWasher => "spring_washer",
            HeatSetInsert => "heat_set_insert",
            BallBearing => "ball_bearing",
            DowelPin => "dowel_pin",
            UncSocketHeadCapScrew => "unc_socket_head_cap_screw",
            UncHexNut => "unc_hex_nut",
            SaeFlatWasher => "sae_flat_washer",
        }
    }

    /// Parse a keyword, the standard number ("ISO 4762", "4762", "din127")
    /// or a few common aliases ("shcs", "bearing", "nut", "washer").
    pub fn from_keyword(s: &str) -> Option<PartKind> {
        use PartKind::*;
        let k = s.to_ascii_lowercase().replace([' ', '-', '_'], "");
        let found = PartKind::ALL.iter().copied().find(|p| p.keyword().replace('_', "") == k);
        if found.is_some() {
            return found;
        }
        Some(match k.trim_start_matches("iso").trim_start_matches("din").trim_start_matches("en") {
            "4762" | "912" | "shcs" | "capscrew" | "sockethead" => SocketHeadCapScrew,
            "4014" | "931" | "bolt" => HexBolt,
            "4017" | "933" => HexScrew,
            "7380" | "buttonhead" | "button" => ButtonHeadScrew,
            "10642" | "7991" | "countersunk" => CountersunkScrew,
            "4026" | "913" | "setscrew" | "grubscrew" | "grub" => SetScrew,
            "4032" | "934" | "nut" => HexNut,
            "7040" | "985" | "locknut" | "nyloc" => NylonLockNut,
            "7089" | "125" | "washer" => FlatWasher,
            "127" | "127b" | "springwasher" | "lockwasher" => SpringWasher,
            "insert" | "heatset" => HeatSetInsert,
            "bearing" => BallBearing,
            "8734" | "6325" | "dowel" | "pin" => DowelPin,
            _ => return None,
        })
    }

    /// Size designations of this part, ascending.
    pub fn sizes(self) -> Vec<&'static str> {
        tables::sizes(self)
    }

    /// Default size shown first in the UI.
    pub fn default_size(self) -> &'static str {
        use PartKind::*;
        match self {
            BallBearing => "608",
            DowelPin => "4",
            UncSocketHeadCapScrew | UncHexNut | SaeFlatWasher => "1/4-20",
            SetScrew | HeatSetInsert => "M3",
            _ => {
                let s = self.sizes();
                if s.contains(&"M6") { "M6" } else { s.first().copied().unwrap_or("M6") }
            }
        }
    }

    /// True if the part has a length parameter.
    pub fn has_length(self) -> bool {
        use PartKind::*;
        matches!(self, SocketHeadCapScrew | HexBolt | HexScrew | ButtonHeadScrew | CountersunkScrew | SetScrew | HeatSetInsert | DowelPin | UncSocketHeadCapScrew)
    }

    /// True if the part has a screw thread (modeled / cosmetic option).
    pub fn has_thread(self) -> bool {
        !matches!(self, PartKind::FlatWasher | PartKind::SpringWasher | PartKind::BallBearing | PartKind::DowelPin | PartKind::SaeFlatWasher)
    }

    /// True for inch parts (lengths listed in inches).
    pub fn is_imperial(self) -> bool {
        self.category() == Category::Imperial
    }

    /// Standard lengths of `size` (empty if the part has no length).
    pub fn lengths(self, size: &str) -> Vec<LengthOption> {
        tables::lengths(self, size)
    }

    /// Default length of `size`: a middle standard length.
    pub fn default_length(self, size: &str) -> Option<f64> {
        let l = self.lengths(size);
        if l.is_empty() {
            return None;
        }
        // Prefer ~2.5 × the nominal diameter, a common choice.
        let d = tables::nominal_diameter(self, size).unwrap_or(5.0);
        l.iter().min_by(|a, b| (a.mm - 2.5 * d).abs().total_cmp(&(b.mm - 2.5 * d).abs())).map(|o| o.mm)
    }
}

/// One entry of a standard-length list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LengthOption {
    pub mm: f64,
    /// "20 mm" or "3/4 in".
    pub label: String,
}

/// How threads are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ThreadDisplay {
    /// Plain cylinder at the nominal diameter + a thread annotation (fast).
    #[default]
    Cosmetic,
    /// Real helical thread (slower; for printing/rendering).
    Modeled,
}

/// A fully specified part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartSpec {
    pub kind: PartKind,
    pub size: String,
    /// Length in mm (ignored for parts without length). Any positive value
    /// is accepted; the standard list is a suggestion.
    pub length: f64,
    pub thread: ThreadDisplay,
    /// Bearings: rings + balls instead of the simplified shielded ring.
    pub detailed: bool,
}

impl PartSpec {
    /// Default size/length of `kind`.
    pub fn new(kind: PartKind) -> PartSpec {
        let size = kind.default_size().to_string();
        let length = kind.default_length(&size).unwrap_or(0.0);
        PartSpec { kind, size, length, thread: ThreadDisplay::Cosmetic, detailed: false }
    }

    /// Designation like "ISO 4762 M6x20" / "608" / "1/4-20 x 3/4".
    pub fn designation(&self) -> String {
        if self.kind.has_length() {
            let l = if self.kind.is_imperial() { crate::tables::inch_label(self.length) } else { format!("{}", round3(self.length)) };
            let sep = if self.kind.is_imperial() { " x " } else { "x" };
            format!("{} {}{sep}{l}", self.kind.short(), self.size)
        } else if self.kind == PartKind::BallBearing {
            format!("Bearing {}", self.size)
        } else {
            format!("{} {}", self.kind.short(), self.size)
        }
    }
}

pub(crate) fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_sizes_and_a_valid_default() {
        for k in PartKind::ALL {
            let sizes = k.sizes();
            assert!(!sizes.is_empty(), "{k:?}");
            assert!(sizes.contains(&k.default_size()), "{k:?} default {}", k.default_size());
            if k.has_length() {
                for s in &sizes {
                    assert!(!k.lengths(s).is_empty(), "{k:?} {s}");
                }
            }
            assert_eq!(PartKind::from_keyword(k.keyword()), Some(k));
        }
    }

    #[test]
    fn aliases_parse() {
        assert_eq!(PartKind::from_keyword("ISO 4762"), Some(PartKind::SocketHeadCapScrew));
        assert_eq!(PartKind::from_keyword("DIN 127"), Some(PartKind::SpringWasher));
        assert_eq!(PartKind::from_keyword("bearing"), Some(PartKind::BallBearing));
        assert_eq!(PartKind::from_keyword("nonsense"), None);
    }

    #[test]
    fn designation_format() {
        let mut s = PartSpec::new(PartKind::SocketHeadCapScrew);
        s.length = 20.0;
        assert_eq!(s.designation(), "ISO 4762 M6x20");
        let mut u = PartSpec::new(PartKind::UncSocketHeadCapScrew);
        u.length = 19.05;
        assert_eq!(u.designation(), "SHCS 1/4-20 x 3/4");
    }
}
