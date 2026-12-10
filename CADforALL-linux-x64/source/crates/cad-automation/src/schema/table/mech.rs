//! `gear` and `thread` command docs.

use super::CmdDoc;
use crate::schema::build::*;
use serde_json::json;

const TYPES: [&str; 8] = ["spur", "helical", "herringbone", "internal", "rack", "bevel", "worm", "worm_wheel"];

pub fn mech_cmds() -> Vec<CmdDoc> {
    vec![
        CmdDoc {
            name: "gear",
            summary: "Involute gear of any type (default: spur, 24 teeth, module 2 mm, 20°, 10 mm wide, 8 mm bore with DIN 6885 keyway) on a plane: axis = plane normal, front face on the plane, tooth 0 centred on the plane's +x. Rack: teeth along x pointing +y, pitch line on y = 0. Worm: axis = plane normal, length = face_width. The result's `gear` lists pitch/outside/root diameters. Two external gears mesh at centre distance m·(z1+z2)/2 with the second rotated by 180° − 180°/z2.",
            schema: || {
                let mut v = vec![
                    ("type", enum_s(&TYPES, "Gear type (default spur)"), false),
                    ("teeth", qty("Tooth count (worm: unused; rack: teeth along the rack)"), false),
                    ("module", qty("Module, e.g. \"2 mm\" (normal module for helical)"), false),
                    ("diametral_pitch", qty("Diametral pitch in teeth per inch (instead of module)"), false),
                    ("pressure_angle", qty("Default \"20 deg\""), false),
                    ("helix_angle", qty("Helical / herringbone, default \"20 deg\""), false),
                    ("hand", enum_s(&["right", "left"], "Helix / worm hand"), false),
                    ("profile_shift", qty("Profile shift coefficient x (unitless)"), false),
                    ("backlash", qty("Circular backlash, e.g. \"0.1 mm\""), false),
                    ("face_width", qty("Thickness (aliases width/thickness); worm: length"), false),
                    ("bore", qty("Shaft hole diameter, 0 = none"), false),
                    ("keyed", boolean("Keyway in the bore (default true; size from DIN 6885)"), false),
                    ("key_width", qty("Keyway width override"), false),
                    ("key_depth", qty("Keyway depth into the hub override"), false),
                    ("flat", qty("D-flat: distance of the flat from the bore centre"), false),
                    ("hub_diameter", qty("Hub on the back side"), false),
                    ("hub_length", qty("Hub length"), false),
                    ("rim_diameter", qty("Internal gear: ring outer diameter (default root + 6 m)"), false),
                    ("rack_height", qty("Rack: material below the roots (default 2 m)"), false),
                    ("mate_teeth", qty("Bevel: teeth of the mating gear (default same → 45°)"), false),
                    ("starts", qty("Worm / worm wheel: thread starts"), false),
                    ("worm_diameter", qty("Worm / worm wheel: worm pitch diameter (default 10 m)"), false),
                    ("worm_length", qty("Worm wheel: length of the mating worm for the returned mate_worm placement (default 30 mm)"), false),
                    ("spiral_angle", qty("Bevel: spiral angle (default 0 = straight bevel)"), false),
                    ("tip_relief", qty("Tip relief amount at the tip, e.g. \"0.02 mm\""), false),
                    ("tip_relief_start", qty("Diameter where the relief starts (default outside Ø − 1.2 m)"), false),
                    ("tip_relief_type", enum_s(&["linear", "parabolic"], "Default linear"), false),
                    ("spline", string("Spline bore instead of the round bore: ISO 14 \"6x23x26\" … or DIN 5480 \"W25x1.25x18\" …"), false),
                    ("addendum", qty("Addendum coefficient (1)"), false),
                    ("dedendum", qty("Dedendum coefficient (1.25)"), false),
                    ("root_fillet", qty("Root fillet coefficient (0.38)"), false),
                    ("plane", any(PLANE), false),
                    ("position", array(json!({"type": ["number", "string"]}), "[x, y] in the plane"), false),
                    ("offset", qty("Offset along the plane normal"), false),
                    ("rotation", qty("Rotation about the gear axis"), false),
                    ("op", enum_s(&["new", "add", "remove", "intersect"], "Default new (a separate part)"), false),
                    ("targets", bodies("Bodies to combine with"), false),
                ];
                v.extend([("name", string("Feature name"), false), ("keep_on_error", boolean("Keep the feature even if it fails"), false)]);
                obj(&v)
            },
            example: || json!({"cmd": "gear", "type": "helical", "teeth": 30, "module": "1.5 mm", "helix_angle": "15 deg", "bore": "10 mm"}),
        },
        CmdDoc {
            name: "thread",
            summary: "Thread a cylindrical face: a shaft gets an external thread, a hole an internal one (override with `internal`). Size defaults to the closest standard size (external: major Ø ≈ face Ø; internal: tap-drill Ø ≈ face Ø). Modeled cuts the helical groove; cosmetic only records it. Starts at a free end of the face (`flip` for the other end).",
            schema: || {
                obj(&[
                    ("face", any(FACE_SEL), true),
                    ("standard", enum_s(&["metric", "metric_fine", "unc", "unf", "custom"], "Default metric (coarse)"), false),
                    ("size", string("\"M8\", \"M10x1\", \"1/4-20\" (default: closest to the face)"), false),
                    ("pitch", qty("Pitch override (required for custom)"), false),
                    ("profile", enum_s(&["iso60", "trapezoidal", "acme", "square", "custom"], "Default iso60"), false),
                    ("angle", qty("Custom profile included angle"), false),
                    ("depth", qty("Custom profile depth"), false),
                    ("length", qty("\"full\" (default) or a length"), false),
                    ("internal", boolean("Force internal/external"), false),
                    ("hand", enum_s(&["right", "left"], "Default right"), false),
                    ("starts", qty("Number of starts (default 1)"), false),
                    ("mode", enum_s(&["modeled", "cosmetic"], "Default modeled"), false),
                    ("flip", boolean("Start at the other end"), false),
                    ("chamfer", boolean("45° chamfer at free ends"), false),
                    ("runout", qty("Run-out where the thread stops inside the face (default 1.5 pitches, smooth fade; 0 = abrupt)"), false),
                    ("name", string("Feature name"), false),
                    ("keep_on_error", boolean("Keep the feature even if it fails"), false),
                ])
            },
            example: || json!({"cmd": "thread", "face": {"type": "cylinder", "radius": "4 mm"}, "length": "12 mm"}),
        },
    ]
}
