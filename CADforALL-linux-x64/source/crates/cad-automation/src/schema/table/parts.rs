//! `list_standard_parts`, `insert_standard_part`, `fit` command docs.

use super::CmdDoc;
use crate::schema::build::*;
use serde_json::json;

pub fn parts_cmds() -> Vec<CmdDoc> {
    vec![
        CmdDoc {
            name: "list_standard_parts",
            summary: "Standard parts catalog. No args: categories with every part keyword, label and sizes. {part}: its sizes. {part, size}: standard lengths and key dimensions (head Ø, across flats, clearance hole, tap drill, insert hole Ø, bearing d/D/B …).",
            schema: || obj(&[("part", string("Part keyword, e.g. \"socket_head_cap_screw\", \"hex_nut\", \"ball_bearing\", or a standard like \"ISO 4762\""), false), ("size", string("Size, e.g. \"M6\", \"608\", \"1/4-20\""), false)]),
            example: || json!({"cmd": "list_standard_parts", "part": "socket_head_cap_screw", "size": "M6"}),
        },
        CmdDoc {
            name: "insert_standard_part",
            summary: "Insert a table-driven standard part (ISO 4762/4014/4017/7380/10642/4026 screws, ISO 4032/7040 nuts, ISO 7089 / DIN 127 washers, heat-set inserts, 6xx/60xx/62xx/MR bearings, ISO 8734 dowels, UNC screw/nut/SAE washer) as a parametric StandardPart feature (op new by default). Insertion frame: z = 0 where the part meets the face (screw head underside; countersunk/set screw/pin/insert top; nut/washer/bearing bottom), +Z out of the face. Use `hole` (cylindrical face selector) to centre a screw in a hole with its head on the hole's open end. With `assembly`, adds an instance + mate connector instead.",
            schema: || {
                obj(&[
                    ("part", string("Part keyword (see list_standard_parts)"), true),
                    ("size", string("Size (default per part, e.g. M6 / 608)"), false),
                    ("length", qty("Length (screws, pins, inserts); default a standard length ≈ 2.5 d"), false),
                    ("thread", enum_s(&["cosmetic", "modeled"], "Default cosmetic (fast)"), false),
                    ("detailed", boolean("Bearings: rings + balls instead of a shielded ring"), false),
                    ("plane", any(PLANE), false),
                    ("hole", any(FACE_SEL), false),
                    ("position", array(json!({"type": ["number", "string"]}), "[x, y] in the plane / offset from the hole axis"), false),
                    ("offset", qty("Offset along the part axis"), false),
                    ("rotation", qty("Rotation about the part axis"), false),
                    ("flip", boolean("Point the part the other way (through holes: use the other end)"), false),
                    ("op", enum_s(&["new", "add", "remove", "intersect"], "Default new (a separate part); remove cuts the part's shape (e.g. a pocket for a nut)"), false),
                    ("targets", bodies("Bodies to combine with"), false),
                    ("assembly", any("Assembly name or id: insert as an instance there"), false),
                    ("at", point3("Assembly instance position"), false),
                    ("name", string("Feature name (default the designation)"), false),
                    ("keep_on_error", boolean("Keep the feature even if it fails"), false),
                ])
            },
            example: || json!({"cmd": "insert_standard_part", "part": "socket_head_cap_screw", "size": "M6", "length": "20 mm", "hole": {"type": "cylinder", "radius": 3.3}}),
        },
        CmdDoc {
            name: "fit",
            summary: "Fit feature: offsets mating faces drawn at the same nominal size. hole = bore/slot faces, shaft = pin/tab faces (cylinders or planes bounded by perpendicular faces). Print presets give the gap PER SIDE: press 0, tight 0.1, snug 0.15 (default), sliding 0.25, loose 0.4 mm, custom = `gap`. ISO 286 H7/g6, H7/h6, H7/p6, H11/c11 use the tolerance-zone middles from the nominal diameter. side: hole grows (default) | shaft shrinks | split.",
            schema: || {
                obj(&[
                    ("hole", any(FACE_SEL), false),
                    ("shaft", any(FACE_SEL), false),
                    ("preset", enum_s(&["press", "tight", "snug", "sliding", "loose", "custom", "H7/g6", "H7/h6", "H7/p6", "H11/c11"], "Default snug"), false),
                    ("gap", qty("Gap per side (overrides the preset value)"), false),
                    ("side", enum_s(&["hole", "shaft", "split"], "Who gets the clearance (default hole)"), false),
                    ("name", string("Feature name"), false),
                    ("keep_on_error", boolean("Keep the feature even if it fails"), false),
                ])
            },
            example: || json!({"cmd": "fit", "hole": {"type": "cylinder", "body": "Part 1"}, "shaft": {"type": "cylinder", "body": "Part 2"}, "preset": "snug"}),
        },
    ]
}
