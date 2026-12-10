//! Convenience feature commands and geometry/file queries.

use super::CmdDoc;
use crate::schema::build::*;
use serde_json::json;

fn name_keep() -> [(&'static str, serde_json::Value, bool); 2] {
    [("name", string("Feature name"), false), ("keep_on_error", boolean("Keep the feature even if it fails (default: undo it and return an error)"), false)]
}

fn with_tail(mut v: Vec<(&'static str, serde_json::Value, bool)>) -> serde_json::Value {
    v.extend(name_keep());
    obj(&v)
}

pub fn feature_cmds() -> Vec<CmdDoc> {
    vec![
        CmdDoc {
            name: "extrude",
            summary: "Extrude sketch regions (default: last sketch, regions \"auto\" = every region except discs filling holes, so a plate with circles gets holes). Direction \"auto\": add goes along the plane normal; remove/intersect go into the material; through_all cuts from a datum plane go both ways.",
            schema: || {
                with_tail(vec![
                    ("sketch", feature("Sketch id or name (default last sketch)"), false),
                    ("regions", any("\"auto\" (default) | \"all\" | \"text\" (every letter, for emboss/engrave) | [region ids from get_sketch]"), false),
                    ("faces", any(FACE_SEL), false),
                    ("depth", qty(QTY), false),
                    ("op", enum_s(&["new", "add", "remove", "intersect"], OP), false),
                    ("direction", enum_s(&["auto", "normal", "reverse"], "Default auto"), false),
                    ("symmetric", boolean("Depth is split evenly on both sides"), false),
                    ("through_all", boolean("Through every body"), false),
                    ("up_to", any("Extrude up to this planar face (face selector)"), false),
                    ("offset", qty("Offset for up_to"), false),
                    ("second_depth", qty("Depth in the opposite direction"), false),
                    ("draft", qty("Draft angle, e.g. \"3 deg\""), false),
                    ("targets", bodies("Bodies to combine with (default: all touched)"), false),
                ])
            },
            example: || json!({"cmd": "extrude", "sketch": "Sketch 1", "depth": "10 mm"}),
        },
        CmdDoc {
            name: "revolve",
            summary: "Revolve sketch regions around an axis (default full 360°).",
            schema: || {
                with_tail(vec![
                    ("sketch", feature("Sketch (default last)"), false),
                    ("regions", any("\"auto\" | \"all\" | [region ids]"), false),
                    ("axis", any(AXIS), true),
                    ("angle", qty("Angle, default full turn"), false),
                    ("symmetric", boolean("Angle split on both sides"), false),
                    ("reverse", boolean("Revolve the other way"), false),
                    ("op", enum_s(&["new", "add", "remove", "intersect"], OP), false),
                    ("targets", bodies("Bodies to combine with"), false),
                ])
            },
            example: || json!({"cmd": "revolve", "sketch": "Profile", "axis": "Z"}),
        },
        CmdDoc {
            name: "fillet",
            summary: "Round edges chosen by an edge selector (tangent chains included by default). Corners where three filleted edges meet get a vertex blend (sphere for equal radii). Variable radius: `radius_points` [{at: 0..1 along each edge chain, radius}] (linear, or `smooth`); `setback` >= 1 widens corner blends.",
            schema: || with_tail(vec![
                ("edges", any(EDGE_SEL), true),
                ("radius", qty(QTY), true),
                ("tangent_propagation", boolean("Default true"), false),
                ("radius_points", array(json!({"type": "object", "properties": {"at": {"type": "number"}, "radius": {"type": ["number", "string"]}}}), "Variable radius control points"), false),
                ("smooth", boolean("Smooth (cubic) radius transitions"), false),
                ("setback", number("Corner setback factor (default 1)"), false),
            ]),
            example: || json!({"cmd": "fillet", "edges": {"parallel_to": "Z"}, "radius": "3 mm"}),
        },
        CmdDoc {
            name: "chamfer",
            summary: "Bevel edges: equal distance, two distances (distance2) or distance + angle.",
            schema: || {
                with_tail(vec![
                    ("edges", any(EDGE_SEL), true),
                    ("distance", qty(QTY), true),
                    ("distance2", qty("Second distance"), false),
                    ("angle", qty("Angle, e.g. \"30 deg\""), false),
                    ("tangent_propagation", boolean("Default true"), false),
                ])
            },
            example: || json!({"cmd": "chamfer", "edges": {"of_face": "top"}, "distance": "1 mm"}),
        },
        CmdDoc {
            name: "shell",
            summary: "Hollow a body to a wall thickness, removing the selected faces (or closed hollow when no faces).",
            schema: || with_tail(vec![("faces", any(FACE_SEL), false), ("body", body("Body when no faces are given"), false), ("thickness", qty(QTY), true), ("outward", boolean("Grow walls outward"), false)]),
            example: || json!({"cmd": "shell", "faces": "top", "thickness": "2 mm"}),
        },
        CmdDoc {
            name: "pattern",
            summary: "Linear or circular pattern of bodies (count includes the original; merged by default).",
            schema: || {
                with_tail(vec![
                    ("type", enum_s(&["linear", "circular"], "Pattern type"), true),
                    ("bodies", bodies("Bodies (default all)"), false),
                    ("direction", any(&format!("Linear direction. {AXIS}")), false),
                    ("spacing", qty("Linear spacing"), false),
                    ("axis", any(&format!("Circular axis. {AXIS}")), false),
                    ("angle", qty("Total circular angle (default 360 deg)"), false),
                    ("count", qty("Instance count (>= 2)"), true),
                    ("reverse", boolean("Reverse direction"), false),
                    ("second_direction", any("Second linear direction"), false),
                    ("second_count", qty("Second count"), false),
                    ("second_spacing", qty("Second spacing"), false),
                    ("merge", boolean("Union with the original (default true)"), false),
                ])
            },
            example: || json!({"cmd": "pattern", "type": "circular", "axis": "Z", "count": 6}),
        },
        CmdDoc {
            name: "mirror",
            summary: "Mirror bodies across a plane (merged by default).",
            schema: || with_tail(vec![("bodies", bodies("Bodies (default all)"), false), ("plane", any(PLANE), true), ("merge", boolean("Default true"), false)]),
            example: || json!({"cmd": "mirror", "plane": "Right"}),
        },
        CmdDoc {
            name: "primitive",
            summary: "Box (centred in X/Y on the plane, from the plane up), cylinder, sphere, cone or torus; `position` [x,y,z] moves its base point (Top/Front/Right planes).",
            schema: || {
                with_tail(vec![
                    ("shape", enum_s(&["box", "cylinder", "sphere", "cone", "torus"], "Shape"), true),
                    ("size", array(json!({"type": ["number", "string"]}), "Box [x, y, z]"), false),
                    ("radius", qty("Cylinder/sphere radius"), false),
                    ("height", qty("Cylinder/cone height"), false),
                    ("r1", qty("Cone base radius"), false),
                    ("r2", qty("Cone top radius (default 0)"), false),
                    ("major", qty("Torus major radius"), false),
                    ("minor", qty("Torus minor radius"), false),
                    ("plane", any(PLANE), false),
                    ("position", point3("Base point [x, y, z]"), false),
                    ("op", enum_s(&["new", "add", "remove", "intersect"], OP), false),
                    ("targets", bodies("Bodies to combine with"), false),
                ])
            },
            example: || json!({"cmd": "primitive", "shape": "cylinder", "radius": 5, "height": 20, "position": [10, 0, 0], "op": "remove"}),
        },
        CmdDoc {
            name: "boolean",
            summary: "Combine bodies: add (union), remove (targets minus tools) or intersect.",
            schema: || with_tail(vec![("op", enum_s(&["add", "remove", "intersect"], "Operation"), true), ("targets", bodies("Target bodies"), true), ("tools", bodies("Tool bodies"), true), ("keep_tools", boolean("Keep tool bodies"), false)]),
            example: || json!({"cmd": "boolean", "op": "remove", "targets": ["Part 1"], "tools": ["Part 2"]}),
        },
    ]
}

pub fn query_cmds() -> Vec<CmdDoc> {
    vec![
        CmdDoc {
            name: "list_faces",
            summary: "Faces with stable ids, type, area, centroid, normal (planes), axis/radius (cylinders…), creating feature. Filter by body and/or a face selector.",
            schema: || obj(&[("body", body("Only this body"), false), ("select", any(FACE_SEL), false), ("limit", integer("Max faces (default 200)"), false)]),
            example: || json!({"cmd": "list_faces", "select": {"type": "plane", "normal": "+Z"}}),
        },
        CmdDoc {
            name: "list_edges",
            summary: "Edges with stable ids, type (line/circle/arc), length, end points, direction or centre/radius/axis, and the two adjacent face ids.",
            schema: || obj(&[("body", body("Only this body"), false), ("select", any(EDGE_SEL), false), ("limit", integer("Max edges (default 200)"), false)]),
            example: || json!({"cmd": "list_edges", "select": {"of_face": "top"}}),
        },
        CmdDoc {
            name: "select",
            summary: "Dry-run selectors: returns the matching face and/or edge ids.",
            schema: || obj(&[("faces", any(FACE_SEL), false), ("edges", any(EDGE_SEL), false)]),
            example: || json!({"cmd": "select", "edges": {"type": "circle", "radius": "4 mm"}}),
        },
        CmdDoc {
            name: "measure",
            summary: "Measure one target (length/area/radius/volume) or the distance/angle between two (a, b).",
            schema: || obj(&[("a", any("Face/edge id, body name/id, point [x,y,z], {\"face\": sel}, {\"edge\": sel}, {\"body\": ..}, {\"plane\": ..}, {\"axis\": ..}"), true), ("b", any("Second target (optional)"), false)]),
            example: || json!({"cmd": "measure", "a": {"face": "top"}, "b": {"face": "bottom"}}),
        },
        CmdDoc {
            name: "mass_properties",
            summary: "Volume, area, mass (g), centroid and inertia per body; density in g/cm³ (default 1; steel 7.85, aluminium 2.70, PLA 1.24).",
            schema: || obj(&[("bodies", bodies("Bodies (default all)"), false), ("density", number("g/cm³"), false)]),
            example: || json!({"cmd": "mass_properties", "density": 2.7}),
        },
        CmdDoc {
            name: "bounding_box",
            summary: "Axis-aligned bounding box of bodies (default all).",
            schema: || obj(&[("bodies", bodies("Bodies (default all)"), false)]),
            example: || json!({"cmd": "bounding_box"}),
        },
        CmdDoc {
            name: "export",
            summary: "Export bodies to .stl .obj .3mf .step/.stp .gltf .glb; a sketch (`sketch`) or a drawing to .dxf/.svg; a drawing to .pdf (automatic front/top/right/iso sheet unless `drawing` names a drawing tab). Mesh formats are rebuilt at the export quality (default fine = 0.003 mm max deviation; the document is not changed); STEP is written with exact surfaces (faces that cannot be are listed in faceted_fallback).",
            schema: || {
                obj(&[
                    ("path", string("Output path; the extension picks the format"), true),
                    ("bodies", bodies("Bodies (default all)"), false),
                    ("sketch", feature("Sketch for .dxf/.svg"), false),
                    ("drawing", string("Drawing tab name"), false),
                    ("quality", enum_s(&["model", "draft", "standard", "fine", "ultra", "custom"], "Mesh export quality: model = as built, draft 0.02 mm, standard 0.01 mm, fine 0.003 mm (default), ultra 0.001 mm"), false),
                    ("chord_tol", number("Custom max deviation in mm (≥ 0.0005; implies custom)"), false),
                    ("angle_tol", number("Custom max angle between facets in degrees (implies custom; default 15)"), false),
                ])
            },
            example: || json!({"cmd": "export", "path": "bracket.stl", "quality": "fine"}),
        },
        CmdDoc {
            name: "import",
            summary: "Import .step/.stp .stl .obj .3mf .gltf .glb as bodies, or .dxf as a sketch on `plane`.",
            schema: || obj(&[("path", string("Input file"), true), ("plane", any(PLANE), false), ("name", string("Feature name"), false)]),
            example: || json!({"cmd": "import", "path": "part.step"}),
        },
        CmdDoc {
            name: "render_view",
            summary: "Render a shaded PNG of the model (edges drawn, orange highlights) from a standard view so you can look at it. Without `path` the PNG comes back as base64 (as an image over MCP). Axis triad: X red, Y green, Z blue.",
            schema: || {
                obj(&[
                    ("view", any("iso (default) | iso_back | iso_bottom | dimetric | front | back | top | bottom | left | right | [dx,dy,dz] toward the eye"), false),
                    ("width", integer("Pixels (default 800)"), false),
                    ("height", integer("Pixels (default 600)"), false),
                    ("path", string("Write the PNG here"), false),
                    ("edges", boolean("Draw edges (default true)"), false),
                    ("sketches", boolean("Draw sketches (default false)"), false),
                    ("highlight", any("{\"faces\": <face selector>, \"edges\": <edge selector>} drawn in orange"), false),
                    ("return_base64", boolean("Also return base64 when `path` is given"), false),
                    ("section", any("Section view (model unchanged): \"Front\"|\"Top\"|\"Right\" or {\"plane\": name | {\"face\": selector}, \"normal\": [x,y,z], \"origin\": [x,y,z], \"offset\": Q, \"flip\": bool} or {\"planes\": [up to 3], \"mode\": \"keep_inside\"|\"cut_corner\"}. Removes the side the normal points to; cut faces get solid hatched caps; returns section_area"), false),
                    ("overlay", any("Print-check colours: \"overhang\" | \"thickness\" or {\"type\", \"build_direction\", \"overhang_angle\", \"min_wall\"}; returns the legend"), false),
                ])
            },
            example: || json!({"cmd": "render_view", "view": "iso", "highlight": {"faces": "top"}}),
        },
    ]
}
