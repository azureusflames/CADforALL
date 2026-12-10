//! `print_check`, `suggest_orientation`, `split_for_bed` docs.

use super::CmdDoc;
use crate::schema::build::*;
use serde_json::{json, Value};

fn common(extra: &[(&'static str, Value, bool)]) -> Value {
    let mut v = vec![
        ("bodies", bodies("Parts to check (default all)"), false),
        ("build_direction", any("Printer up direction: \"+Z\" (default), \"-X\", … or [x,y,z]"), false),
        ("overhang_angle", number("Degrees from vertical above which downward faces need support (default 45)"), false),
        ("min_wall", qty("Minimum wall thickness (default 0.8 mm)"), false),
        ("min_hole", qty("Smallest printable hole diameter (default 2 mm)"), false),
        ("min_pin", qty("Smallest printable pin diameter (default 2 mm)"), false),
        ("bed", array(json!({"type": "number"}), "Build volume [x, y, z] in document units (default 220×220×250 mm)"), false),
        ("density", number("Filament density g/cm³ (default 1.24, PLA)"), false),
        ("filament_diameter", number("mm (default 1.75)"), false),
    ];
    v.extend_from_slice(extra);
    obj(&v)
}

pub fn inspect_cmds() -> Vec<CmdDoc> {
    vec![
        CmdDoc {
            name: "print_check",
            summary: "3D-print checks per part (read-only): volume, solid filament length/mass, size vs bed, watertight/manifold, overhang area + face ids needing support for the build direction, wall thickness (inward ray casting; faces thinner than min_wall), holes/pins below the minimum diameter, and plain-language warnings. Draw with render_view {\"overlay\": \"overhang\"|\"thickness\"}.",
            schema: || common(&[]),
            example: || json!({"cmd": "print_check", "build_direction": "+Z", "min_wall": "0.8 mm"}),
        },
        CmdDoc {
            name: "suggest_orientation",
            summary: "Rank build orientations (each large planar face down + the 6 axis directions) by support footprint, height and bed contact; returns the top 3 with the rotation (about X then Y) that brings each to +Z. `apply: 1` adds Transform features rotating the parts onto the bed (rotate: false only reports the direction).",
            schema: || common(&[("apply", integer("Apply candidate n (1 = best)"), false), ("rotate", boolean("Rotate the parts when applying (default true)"), false)]),
            example: || json!({"cmd": "suggest_orientation", "apply": 1}),
        },
        CmdDoc {
            name: "split_for_bed",
            summary: "If the parts do not fit the bed, plan cuts (each moved within its slack to the smallest cross-section) and add a Split-for-print feature; optional alignment dowels: holes on both sides of every cut (hole Ø = pin Ø + 2 × clearance) plus pins as separate parts. Returns the cuts and the resulting parts with fits_bed.",
            schema: || {
                common(&[
                    ("apply", boolean("Create the feature (default true; false = plan only)"), false),
                    ("dowels", any("true, or {\"diameter\": \"4 mm\", \"length\": \"12 mm\", \"clearance\": \"0.15 mm\", \"per_island\": 2, \"pins\": true}"), false),
                ])
            },
            example: || json!({"cmd": "split_for_bed", "bed": [220, 220, 250], "dowels": true}),
        },
    ]
}
