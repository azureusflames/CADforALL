//! Direct face-edit command docs.

use super::CmdDoc;
use crate::schema::build::*;
use serde_json::json;

fn tail(mut v: Vec<(&'static str, serde_json::Value, bool)>) -> serde_json::Value {
    v.push(("name", string("Feature name"), false));
    v.push(("keep_on_error", boolean("Keep the feature even if it fails"), false));
    obj(&v)
}

pub fn face_edit_cmds() -> Vec<CmdDoc> {
    vec![
        CmdDoc {
            name: "offset_face",
            summary: "Offset faces along their outward normals (positive adds material: a face moves out, a boss grows, a hole shrinks). Planes move, cylinders/cones/spheres/tori change radius, neighbouring faces extend or trim. Works on any body incl. imported STEP/mesh bodies. Fails with a message when the topology would change.",
            schema: || tail(vec![("faces", any(FACE_SEL), true), ("distance", qty("Offset distance"), true)]),
            example: || json!({"cmd": "offset_face", "faces": "top", "distance": "2 mm"}),
        },
        CmdDoc {
            name: "move_face",
            summary: "Move faces rigidly (translate, then optionally rotate about an axis); neighbours are re-intersected. Select every face of a hole or boss to move it.",
            schema: || tail(vec![("faces", any(FACE_SEL), true), ("translate", array(json!({"type": ["number", "string"]}), "[dx, dy, dz]"), false), ("axis", any(AXIS), false), ("angle", qty("Rotation angle"), false)]),
            example: || json!({"cmd": "move_face", "faces": {"type": "cylinder"}, "translate": ["5 mm", 0, 0]}),
        },
        CmdDoc {
            name: "delete_face",
            summary: "Delete faces and heal the body by extending the neighbours: removes holes, pockets, bosses (all their faces), fillets and chamfers. Reports when the gap cannot be healed.",
            schema: || tail(vec![("faces", any(FACE_SEL), true)]),
            example: || json!({"cmd": "delete_face", "faces": {"role": "fillet"}}),
        },
        CmdDoc {
            name: "replace_face",
            summary: "Move faces onto another face's surface (make them flush / coplanar), optionally offset along the target's outward normal.",
            schema: || tail(vec![("faces", any(FACE_SEL), true), ("target", any(FACE_SEL), true), ("offset", qty("Offset from the target (default 0)"), false)]),
            example: || json!({"cmd": "replace_face", "faces": {"near": [0, 0, 5], "normal": "+Z"}, "target": "top"}),
        },
        CmdDoc {
            name: "draft",
            summary: "Draft faces: tilt them by `angle` about their intersection with the neutral plane so the part narrows along the pull direction (= neutral plane normal, `flip` reverses). Planar faces rotate, cylinders parallel to the pull become cones.",
            schema: || tail(vec![("faces", any(FACE_SEL), true), ("neutral", any(PLANE), false), ("angle", qty("Draft angle, e.g. \"3 deg\""), true), ("flip", boolean("Reverse the pull direction"), false)]),
            example: || json!({"cmd": "draft", "faces": {"type": "plane", "normal": "+X"}, "neutral": "top", "angle": "3 deg"}),
        },
    ]
}
