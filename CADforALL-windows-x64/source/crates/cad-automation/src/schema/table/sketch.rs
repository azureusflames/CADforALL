//! Sketch commands.

use super::CmdDoc;
use crate::schema::build::*;
use serde_json::{json, Value};

const ENTITIES: &str = "Entities to draw (coordinates in document units, in the sketch plane's 2D frame). Each item has exactly one of: {\"point\": [x,y]}, {\"line\": [[x1,y1],[x2,y2]]}, {\"polyline\": {\"points\": [[..],..], \"closed\": true}}, {\"rect\": {\"corner\": [x,y] (lower-left) | \"center\": [x,y], \"size\": [w,h]}}, {\"circle\": {\"center\": [x,y], \"radius\": r | \"diameter\": d}}, {\"arc\": {\"center\", \"radius\", \"start_angle\", \"end_angle\" (degrees, CCW)} | {\"start\", \"mid\", \"end\"} | {\"center\", \"start\", \"end\"}}, {\"polygon\": {\"center\", \"sides\", \"radius\", \"inscribed\": true, \"angle\": 0}}, {\"slot\": {\"start\", \"end\", \"width\"}}, {\"text\": {\"text\": \"ABC\", \"position\": [x,y], \"height\": cap height (number or expression), \"font\": \"Liberation Sans\"|\"Liberation Serif\"|\"Liberation Mono\"|font file path, \"rotation\": deg, \"bold\", \"italic\", \"align\": left|center|right, \"valign\": baseline|middle|top, \"spacing\"}} (letters become regions; part \"anchor\"); optional \"construction\": true. Touching end points are joined automatically.";
const CONSTRAINTS: &str = "Constraints by entity reference. A reference is an index into `entities` (the main entity: line/circle/arc/rect bottom side/polygon circumcircle/slot centerline), or a string \"<index>.<part>\" — parts: line start|end; circle center; arc center|start|end; rect bottom|right|top|left|side0..3|corner0..3 (ll,lr,ur,ul)|center; polygon center|circle|side<i>|vertex<i>; slot arc0|arc1|side0|side1|center0|center1|centerline; text anchor (the text itself acts as a baseline direction for horizontal/vertical/angle); polyline seg<i>|pt<i> — or \"id:<sketch entity id>\" (+\".start\" etc.), or \"origin\", \"x_axis\", \"y_axis\". Kinds: {\"coincident\": [a,b]}, {\"horizontal\": a | [a,..]}, {\"vertical\": ..}, {\"parallel\": [a,b]}, {\"perpendicular\": [a,b]}, {\"tangent\": [a,b]}, {\"equal\": [a,b,..]}, {\"concentric\": [a,b]}, {\"collinear\": [a,b]}, {\"midpoint\": [point,line]}, {\"point_on\": [point,curve]}, {\"symmetric\": [a,b,axis_line]}, {\"fix\": a}; dimensions need \"value\" (expression): {\"distance\": [a,b]}, {\"hdistance\": [a,b] | line}, {\"vdistance\": ..}, {\"length\": line}, {\"radius\": c}, {\"diameter\": c}, {\"angle\": [l1,l2]}.";

fn ents() -> Value {
    array(json!({"type": "object"}), ENTITIES)
}
fn cons() -> Value {
    array(json!({"type": "object"}), CONSTRAINTS)
}

pub fn sketch_cmds() -> Vec<CmdDoc> {
    vec![
        CmdDoc {
            name: "create_sketch",
            summary: "Create a sketch on a plane or planar face from simple entities and optional constraints/dimensions. Returns entity ids, DOF status and the closed regions (ids, areas) that extrude/revolve use.",
            schema: || obj(&[("plane", any(PLANE), false), ("entities", ents(), true), ("constraints", cons(), false), ("name", string("Sketch name"), false)]),
            example: || {
                json!({"cmd": "create_sketch", "plane": "Top",
                       "entities": [{"rect": {"corner": [0, 0], "size": [80, 50]}}, {"circle": {"center": [15, 15], "diameter": 8}}],
                       "constraints": [{"length": "0.bottom", "value": "#width"}, {"coincident": ["0.corner0", "origin"]}]})
            },
        },
        CmdDoc {
            name: "add_sketch_entities",
            summary: "Draw more entities (and constraints referring to them by index) into an existing sketch.",
            schema: || obj(&[("sketch", feature("Sketch id or name"), true), ("entities", ents(), true), ("constraints", cons(), false)]),
            example: || json!({"cmd": "add_sketch_entities", "sketch": "Sketch 1", "entities": [{"circle": {"center": [65, 35], "radius": 4}}]}),
        },
        CmdDoc {
            name: "add_sketch_constraint",
            summary: "Add constraints/dimensions to an existing sketch; here plain integers are sketch entity ids (from get_sketch), e.g. {\"length\": 5, \"value\": \"30 mm\"} or {\"coincident\": [\"id:3.start\", \"origin\"]}. Rejected if the sketch becomes over-constrained.",
            schema: || obj(&[("sketch", feature("Sketch id or name"), true), ("constraints", cons(), true)]),
            example: || json!({"cmd": "add_sketch_constraint", "sketch": "Sketch 1", "constraints": [{"horizontal": 5}, {"length": 5, "value": "30 mm"}]}),
        },
        CmdDoc {
            name: "get_sketch",
            summary: "A sketch's plane, entities (ids, coordinates), constraints (with expressions), DOF status, regions (id, area, sample point, fills_hole) and open chains. Default: the last sketch.",
            schema: || obj(&[("sketch", feature("Sketch id or name (default last sketch)"), false)]),
            example: || json!({"cmd": "get_sketch", "sketch": "Sketch 1"}),
        },
        CmdDoc {
            name: "add_image_underlay",
            summary: "Put a PNG/JPEG reference picture on a sketch plane (stored inside the document, max 8 MiB, warning above 2 MiB; never geometry, never exported). Place by width/center/rotation, or scale with two-point calibration: two sketch points on the picture and their real distance.",
            schema: || {
                obj(&[
                    ("sketch", feature("Sketch id or name (default last sketch)"), false),
                    ("path", string("PNG/JPEG file (relative to the script)"), false),
                    ("base64", string("File bytes, base64 (instead of path)"), false),
                    ("name", string("Display name"), false),
                    ("width", number("Picture width in document units (default 100 mm)"), false),
                    ("center", any("[x, y] picture centre (default [0, 0])"), false),
                    ("rotation", number("Degrees CCW"), false),
                    ("opacity", number("0..1 (default 0.6)"), false),
                    ("locked", boolean("Lock against moving in the GUI"), false),
                    ("show_outside_edit", boolean("Also show when not editing the sketch"), false),
                    ("calibrate", any("{\"points\": [[x1,y1],[x2,y2]], \"distance\": d}: scale about the first point so the two points are d apart"), false),
                ])
            },
            example: || json!({"cmd": "add_image_underlay", "sketch": "Sketch 1", "path": "photo.jpg", "width": 120, "calibrate": {"points": [[-40, 0], [40, 0]], "distance": 75}}),
        },
    ]
}
