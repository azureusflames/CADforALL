//! Tiny JSON Schema builders.

use serde_json::{json, Map, Value};

pub fn string(d: &str) -> Value {
    json!({"type": "string", "description": d})
}
pub fn enum_s(vals: &[&str], d: &str) -> Value {
    json!({"type": "string", "enum": vals, "description": d})
}
pub fn boolean(d: &str) -> Value {
    json!({"type": "boolean", "description": d})
}
pub fn integer(d: &str) -> Value {
    json!({"type": "integer", "description": d})
}
pub fn number(d: &str) -> Value {
    json!({"type": "number", "description": d})
}
/// Expression or number.
pub fn qty(d: &str) -> Value {
    json!({"type": ["string", "number"], "description": d})
}
/// Feature id or name.
pub fn feature(d: &str) -> Value {
    json!({"type": ["integer", "string"], "description": d})
}
pub fn bodies(d: &str) -> Value {
    json!({"type": "array", "items": {"type": ["integer", "string"]}, "description": d})
}
pub fn body(d: &str) -> Value {
    json!({"type": ["integer", "string"], "description": d})
}
/// Free-form (selectors, planes, axes, definitions).
pub fn any(d: &str) -> Value {
    json!({"description": d})
}
pub fn point3(d: &str) -> Value {
    json!({"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": d})
}
pub fn array(items: Value, d: &str) -> Value {
    json!({"type": "array", "items": items, "description": d})
}

/// Object schema from (name, schema, required) triples.
pub fn obj(props: &[(&str, Value, bool)]) -> Value {
    let mut p = Map::new();
    let mut req = Vec::new();
    for (n, s, r) in props {
        p.insert(n.to_string(), s.clone());
        if *r {
            req.push(n.to_string());
        }
    }
    let mut o = json!({"type": "object", "properties": p, "additionalProperties": false});
    if !req.is_empty() {
        o["required"] = json!(req);
    }
    o
}

pub fn empty() -> Value {
    json!({"type": "object", "properties": {}, "additionalProperties": false})
}

pub const FACE_SEL: &str = "Face selector: a face id \"face:<body>:<hex>\" (from list_faces); \"top\"|\"bottom\"|\"front\"|\"back\"|\"left\"|\"right\" (outermost planar face facing +Z/-Z/-Y/+Y/+X/-X); \"all\"; a list (union); or an object with ANDed fields {body, type: plane|cylinder|cone|sphere|torus|other, normal: \"+Z\"|[x,y,z], tolerance_deg, radius, created_by: feature, role: start_cap|end_cap|side|fillet|chamfer|shell_inner|primitive|copy, near: [x,y,z], extreme: max|min (furthest along `along`, default the normal), along, largest: true, smallest: true, or: [selectors]}.";
pub const EDGE_SEL: &str = "Edge selector: an edge id \"edge:<body>:<hex>\" (from list_edges); \"all\"; a list (union); or an object with ANDed fields {body, type: line|circle|arc|full_circle|other, radius, length, parallel_to: \"Z\", perpendicular_to, axis (circle axis direction), of_face: <face selector>, between: [<face sel>, <face sel>], created_by, near: [x,y,z], extreme: max|min, along, tolerance_deg, or}.";
pub const PLANE: &str = "Plane: \"Top\" (XY, normal +Z) | \"Front\" (XZ, normal -Y) | \"Right\" (YZ, normal +X) | a face id | {\"face\": <face selector>} | {\"feature\": \"Plane 1\"} | {\"offset\": {\"base\": <plane>, \"distance\": \"20 mm\"}} | {\"three_points\": [[x,y,z],[x,y,z],[x,y,z]]}. Default Top.";
pub const AXIS: &str = "Axis: \"X\"|\"Y\"|\"Z\" (through the origin) | an edge id | {\"edge\": <edge selector>} | {\"face\": <face selector>} (cylinder axis / plane normal) | {\"sketch_line\": <sketch entity id>, \"sketch\"?: <sketch>} | {\"feature\": \"Axis 1\"}.";
pub const QTY: &str = "Expression such as \"10 mm\", \"#width/2\", \"1.5 in\"; a bare number uses the document unit.";
pub const OP: &str = "new | add | remove | intersect. Default: new when there are no bodies yet, otherwise add.";
