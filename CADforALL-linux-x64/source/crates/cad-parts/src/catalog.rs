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
    /// Hex standoffs, threaded rod, shaft collars.
    Hardware,
    /// Circlips and E-clips.
    RetainingRings,
    Imperial,
}

impl Category {
    pub const ALL: [Category; 9] = [
        Category::Screws, Category::Nuts, Category::Washers, Category::Inserts, Category::Bearings,
        Category::Pins, Category::Hardware, Category::RetainingRings, Category::Imperial,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Category::Screws => "Screws & bolts",
            Category::Nuts => "Nuts",
            Category::Washers => "Washers",
            Category::Inserts => "Heat-set inserts",
            Category::Bearings => "Ball bearings",
            Category::Pins => "Dowel pins",
            Category::Hardware => "Standoffs, rods & collars",
            Category::RetainingRings => "Retaining rings",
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
    /// ISO 4162 hexagon flange bolt.
    HexFlangeBolt,
    /// DIN 464 knurled thumb screw (high type).
    ThumbScrew,
    /// Self-tapping screw for plastics, pan head (PT / Plastite style).
    PlasticScrewPan,
    /// Self-tapping screw for plastics, 90° countersunk head.
    PlasticScrewCountersunk,
    /// DIN 557 square nut.
    SquareNut,
    /// DIN 562 thin square nut.
    SquareNutThin,
    /// ISO 4161 hexagon flange nut.
    FlangeNut,
    /// T-slot nut for aluminium extrusion, hammer head (drop-in, rotates in).
    TSlotNutHammer,
    /// T-slot nut for aluminium extrusion, block (slide-in / roll-in).
    TSlotNutBlock,
    /// DIN 315 wing nut.
    WingNut,
    /// DIN 1587 domed cap (acorn) nut.
    CapNut,
    /// Hex standoff, male–female (brass PCB spacer).
    StandoffMaleFemale,
    /// Hex standoff, female–female.
    StandoffFemaleFemale,
    /// DIN 976 threaded rod.
    ThreadedRod,
    /// DIN 705 set-screw shaft collar.
    ShaftCollar,
    /// DIN 471 external circlip (for shafts).
    CirclipExternal,
    /// DIN 472 internal circlip (for bores).
    CirclipInternal,
    /// DIN 6799 E-clip (retaining washer).
    EClip,
    /// ASME B18.3 UNC button head socket cap screw.
    UncButtonHeadScrew,
    /// ASME B18.3 UNC flat (82°) countersunk socket head cap screw.
    UncFlatHeadScrew,
    /// UNC nylon insert lock nut.
    UncNylonLockNut,
}

struct PartMeta {
    kind: PartKind,
    category: Category,
    label: &'static str,
    short: &'static str,
    keyword: &'static str,
    default_size: &'static str,
    has_length: bool,
    has_thread: bool,
}

#[allow(clippy::too_many_arguments)]
const fn pm(kind: PartKind, category: Category, label: &'static str, short: &'static str, keyword: &'static str, default_size: &'static str, has_length: bool, has_thread: bool) -> PartMeta {
    PartMeta { kind, category, label, short, keyword, default_size, has_length, has_thread }
}

const META: [PartMeta; 37] = {
    use Category::*;
    use PartKind::*;
    [
        pm(SocketHeadCapScrew, Screws, "Socket head cap screw (ISO 4762)", "ISO 4762", "socket_head_cap_screw", "M6", true, true),
        pm(HexBolt, Screws, "Hex bolt (ISO 4014)", "ISO 4014", "hex_bolt", "M6", true, true),
        pm(HexScrew, Screws, "Hex screw, full thread (ISO 4017)", "ISO 4017", "hex_screw", "M6", true, true),
        pm(HexFlangeBolt, Screws, "Hex flange bolt (ISO 4162)", "ISO 4162", "hex_flange_bolt", "M6", true, true),
        pm(ButtonHeadScrew, Screws, "Button head screw (ISO 7380)", "ISO 7380", "button_head_screw", "M6", true, true),
        pm(CountersunkScrew, Screws, "Countersunk screw (ISO 10642)", "ISO 10642", "countersunk_screw", "M6", true, true),
        pm(SetScrew, Screws, "Set screw, flat point (ISO 4026)", "ISO 4026", "set_screw", "M3", true, true),
        pm(ThumbScrew, Screws, "Knurled thumb screw (DIN 464)", "DIN 464", "thumb_screw", "M4", true, true),
        pm(PlasticScrewPan, Screws, "Screw for plastics, pan head (PT-style)", "PT pan", "plastic_screw_pan", "3.0", true, true),
        pm(PlasticScrewCountersunk, Screws, "Screw for plastics, countersunk (PT-style)", "PT csk", "plastic_screw_countersunk", "3.0", true, true),
        pm(HexNut, Nuts, "Hex nut (ISO 4032)", "ISO 4032", "hex_nut", "M6", false, true),
        pm(NylonLockNut, Nuts, "Nylon lock nut (ISO 7040)", "ISO 7040", "nylon_lock_nut", "M6", false, true),
        pm(FlangeNut, Nuts, "Hex flange nut (ISO 4161)", "ISO 4161", "flange_nut", "M6", false, true),
        pm(SquareNut, Nuts, "Square nut (DIN 557)", "DIN 557", "square_nut", "M6", false, true),
        pm(SquareNutThin, Nuts, "Square nut, thin (DIN 562)", "DIN 562", "square_nut_thin", "M6", false, true),
        pm(CapNut, Nuts, "Domed cap nut (DIN 1587)", "DIN 1587", "cap_nut", "M6", false, true),
        pm(WingNut, Nuts, "Wing nut (DIN 315)", "DIN 315", "wing_nut", "M6", false, true),
        pm(TSlotNutHammer, Nuts, "T-slot nut, hammer head / drop-in", "T-nut hammer", "tslot_nut_hammer", "2020 M5", false, true),
        pm(TSlotNutBlock, Nuts, "T-slot nut, block / slide-in", "T-nut block", "tslot_nut_block", "2020 M5", false, true),
        pm(FlatWasher, Washers, "Flat washer (ISO 7089)", "ISO 7089", "flat_washer", "M6", false, false),
        pm(SpringWasher, Washers, "Spring washer (DIN 127 B)", "DIN 127 B", "spring_washer", "M6", false, false),
        pm(HeatSetInsert, Inserts, "Heat-set insert", "Insert", "heat_set_insert", "M3", true, true),
        pm(BallBearing, Bearings, "Deep groove ball bearing", "Bearing", "ball_bearing", "608", false, false),
        pm(DowelPin, Pins, "Dowel pin (ISO 8734)", "ISO 8734", "dowel_pin", "4", true, false),
        pm(StandoffMaleFemale, Hardware, "Hex standoff, male-female", "Standoff M-F", "standoff_male_female", "M3", true, true),
        pm(StandoffFemaleFemale, Hardware, "Hex standoff, female-female", "Standoff F-F", "standoff_female_female", "M3", true, true),
        pm(ThreadedRod, Hardware, "Threaded rod (DIN 976)", "DIN 976", "threaded_rod", "M6", true, true),
        pm(ShaftCollar, Hardware, "Shaft collar, set screw (DIN 705)", "Collar", "shaft_collar", "8", false, false),
        pm(CirclipExternal, RetainingRings, "External circlip (DIN 471)", "DIN 471", "circlip_external", "10", false, false),
        pm(CirclipInternal, RetainingRings, "Internal circlip (DIN 472)", "DIN 472", "circlip_internal", "10", false, false),
        pm(EClip, RetainingRings, "E-clip (DIN 6799)", "DIN 6799", "e_clip", "4", false, false),
        pm(UncSocketHeadCapScrew, Imperial, "UNC socket head cap screw (ASME B18.3)", "SHCS", "unc_socket_head_cap_screw", "1/4-20", true, true),
        pm(UncButtonHeadScrew, Imperial, "UNC button head screw (ASME B18.3)", "BHCS", "unc_button_head_screw", "1/4-20", true, true),
        pm(UncFlatHeadScrew, Imperial, "UNC flat head screw 82° (ASME B18.3)", "FHCS", "unc_flat_head_screw", "1/4-20", true, true),
        pm(UncHexNut, Imperial, "UNC hex nut (ASME B18.2.2)", "Hex nut", "unc_hex_nut", "1/4-20", false, true),
        pm(UncNylonLockNut, Imperial, "UNC nylon lock nut", "Nylon lock nut", "unc_nylon_lock_nut", "1/4-20", false, true),
        pm(SaeFlatWasher, Imperial, "SAE flat washer (ASME B18.22.1)", "SAE washer", "sae_flat_washer", "1/4-20", false, false),
    ]
};

impl PartKind {
    pub const ALL: [PartKind; 37] = [
        PartKind::SocketHeadCapScrew, PartKind::HexBolt, PartKind::HexScrew, PartKind::HexFlangeBolt,
        PartKind::ButtonHeadScrew, PartKind::CountersunkScrew, PartKind::SetScrew, PartKind::ThumbScrew,
        PartKind::PlasticScrewPan, PartKind::PlasticScrewCountersunk, PartKind::HexNut, PartKind::NylonLockNut,
        PartKind::FlangeNut, PartKind::SquareNut, PartKind::SquareNutThin, PartKind::CapNut, PartKind::WingNut,
        PartKind::TSlotNutHammer, PartKind::TSlotNutBlock, PartKind::FlatWasher, PartKind::SpringWasher,
        PartKind::HeatSetInsert, PartKind::BallBearing, PartKind::DowelPin, PartKind::StandoffMaleFemale,
        PartKind::StandoffFemaleFemale, PartKind::ThreadedRod, PartKind::ShaftCollar, PartKind::CirclipExternal,
        PartKind::CirclipInternal, PartKind::EClip, PartKind::UncSocketHeadCapScrew, PartKind::UncButtonHeadScrew,
        PartKind::UncFlatHeadScrew, PartKind::UncHexNut, PartKind::UncNylonLockNut, PartKind::SaeFlatWasher,
    ];

    fn meta(self) -> &'static PartMeta { META.iter().find(|m| m.kind == self).expect("PartKind present in META") }
    pub fn category(self) -> Category { self.meta().category }
    /// Display name with the standard.
    pub fn label(self) -> &'static str { self.meta().label }
    /// Short name used for feature names / designations ("SHCS").
    pub fn short(self) -> &'static str { self.meta().short }
    /// Automation keyword (snake_case).
    pub fn keyword(self) -> &'static str { self.meta().keyword }

    /// Parse a keyword, the standard number ("ISO 4762", "4762", "din127")
    /// or a few common aliases ("shcs", "bearing", "nut", "washer").
    pub fn from_keyword(s: &str) -> Option<PartKind> {
        use PartKind::*;
        let k = s.to_ascii_lowercase().replace([' ', '-', '_'], "");
        if let Some(found) = META.iter().find(|m| m.keyword.replace('_', "") == k) {
            return Some(found.kind);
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
            "4162" | "6921" | "1665" | "flangebolt" => HexFlangeBolt,
            "464" | "653" | "thumbscrew" | "knurledscrew" => ThumbScrew,
            "plastite" | "pt" | "ptscrew" | "plasticscrew" | "selftapping" => PlasticScrewPan,
            "557" | "squarenut" => SquareNut,
            "562" => SquareNutThin,
            "4161" | "6923" | "1661" | "flangenut" => FlangeNut,
            "tnut" | "tslotnut" | "hammernut" | "dropin" => TSlotNutHammer,
            "slidein" | "rollin" | "blocknut" => TSlotNutBlock,
            "315" | "wingnut" | "butterflynut" => WingNut,
            "1587" | "capnut" | "acorn" | "acornnut" | "domenut" => CapNut,
            "standoff" | "spacer" | "pcbstandoff" => StandoffMaleFemale,
            "976" | "975" | "threadedrod" | "studding" | "rod" => ThreadedRod,
            "705" | "collar" | "shaftcollar" => ShaftCollar,
            "471" | "circlip" | "externalcirclip" | "snapring" => CirclipExternal,
            "472" | "internalcirclip" => CirclipInternal,
            "6799" | "eclip" => EClip,
            "bhcs" => UncButtonHeadScrew,
            "fhcs" => UncFlatHeadScrew,
            _ => return None,
        })
    }

    /// Size designations of this part, ascending.
    pub fn sizes(self) -> Vec<&'static str> { tables::sizes(self) }
    /// Default size shown first in the UI.
    pub fn default_size(self) -> &'static str { self.meta().default_size }
    /// True if the part has a length parameter.
    pub fn has_length(self) -> bool { self.meta().has_length }
    /// True if the part has a screw thread (modeled / cosmetic option).
    pub fn has_thread(self) -> bool { self.meta().has_thread }
    /// True for inch parts (lengths listed in inches).
    pub fn is_imperial(self) -> bool { self.category() == Category::Imperial }
    /// Standard lengths of `size` (empty if the part has no length).
    pub fn lengths(self, size: &str) -> Vec<LengthOption> { tables::lengths(self, size) }

    /// Default length of `size`: a middle standard length.
    pub fn default_length(self, size: &str) -> Option<f64> {
        let l = self.lengths(size);
        if l.is_empty() {
            return None;
        }
        // Prefer ~2.5 × the nominal diameter, a common choice.
        let d = tables::nominal_diameter(self, size).unwrap_or(5.0);
        let target = match self {
            PartKind::ThreadedRod => 50.0,
            PartKind::StandoffMaleFemale | PartKind::StandoffFemaleFemale => 10.0,
            _ => 2.5 * d,
        };
        l.iter().min_by(|a, b| (a.mm - target).abs().total_cmp(&(b.mm - target).abs())).map(|o| o.mm)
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
        assert_eq!(META.len(), PartKind::ALL.len());
        for (i, k) in PartKind::ALL.into_iter().enumerate() {
            assert_eq!(META[i].kind, k);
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
