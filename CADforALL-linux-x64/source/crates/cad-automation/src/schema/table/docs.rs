//! Document, history, variable and meta commands.

use super::CmdDoc;
use crate::schema::build::*;
use serde_json::json;

pub fn document_cmds() -> Vec<CmdDoc> {
    vec![
        CmdDoc {
            name: "info",
            summary: "Document summary: units, variables, part studios, every feature (id, name, type, error), every body (id, name, volume, bbox). Start here.",
            schema: empty,
            example: || json!({"cmd": "info"}),
        },
        CmdDoc {
            name: "new_document",
            summary: "Replace the session with a new empty document (one part studio). Not allowed over the live GUI link.",
            schema: || obj(&[("name", string("Document name"), false), ("units", enum_s(&["mm", "cm", "m", "in", "ft"], "Length unit (default mm)"), false)]),
            example: || json!({"cmd": "new_document", "name": "Bracket", "units": "mm"}),
        },
        CmdDoc {
            name: "open",
            summary: "Open a native .cadfa document (replaces the session; not allowed over the live link).",
            schema: || obj(&[("path", string("Path of a .cadfa file"), true)]),
            example: || json!({"cmd": "open", "path": "part.cadfa"}),
        },
        CmdDoc {
            name: "save",
            summary: "Save the document as .cadfa (to `path`, or the current file).",
            schema: || obj(&[("path", string("Target .cadfa path (optional if already saved)"), false)]),
            example: || json!({"cmd": "save", "path": "bracket.cadfa"}),
        },
        CmdDoc {
            name: "set_units",
            summary: "Change the document's default length/angle units (bare numbers and all reported values use them).",
            schema: || obj(&[("length", enum_s(&["mm", "cm", "m", "in", "ft"], "Length unit"), false), ("angle", enum_s(&["deg", "rad"], "Angle unit"), false)]),
            example: || json!({"cmd": "set_units", "length": "in"}),
        },
        CmdDoc {
            name: "set_resolution",
            summary: "Set the document's model resolution (how finely solids are tessellated for display, booleans and measuring; stored in the document, undoable). Presets: coarse, normal (classic size/2000), fine (default for new documents, ≤ 0.01 mm), ultra (≤ 0.002 mm), or custom chord_tol (mm) / angle_tol (degrees). Mesh exports use their own export quality.",
            schema: || obj(&[("preset", enum_s(&["coarse", "normal", "fine", "ultra", "custom"], "Resolution preset"), false), ("chord_tol", number("Custom chord tolerance in mm (implies custom)"), false), ("angle_tol", number("Custom angle tolerance in degrees (implies custom)"), false)]),
            example: || json!({"cmd": "set_resolution", "preset": "ultra"}),
        },
        CmdDoc {
            name: "set_active_studio",
            summary: "Choose which part studio later commands work on (default: the first).",
            schema: || obj(&[("studio", feature("Studio id or name"), true)]),
            example: || json!({"cmd": "set_active_studio", "studio": "Part Studio 1"}),
        },
        CmdDoc {
            name: "list_features",
            summary: "The feature history in order with ids, names, types, errors and the rollback position.",
            schema: empty,
            example: || json!({"cmd": "list_features"}),
        },
        CmdDoc {
            name: "get_feature",
            summary: "Full JSON definition of one feature (the exact format add_feature/update_feature accept).",
            schema: || obj(&[("feature", feature("Feature id, \"F12\" or name"), true)]),
            example: || json!({"cmd": "get_feature", "feature": "Extrude 1"}),
        },
        CmdDoc {
            name: "add_feature",
            summary: "Add any cad_model feature from its raw JSON definition {\"<Type>\": {...}} (Types: Sketch, Plane, Axis, Extrude, Revolve, Sweep, Loft, Fillet, Chamfer, Shell, Boolean, LinearPattern, CircularPattern, Mirror, Transform, Split, DeleteBodies, Primitive, Import, Gear, Thread). Face/edge references may be written as {\"$face\": selector}, {\"$edge\": selector}, or inside arrays {\"$faces\": selector}/{\"$edges\": selector}. Prefer the convenience commands; use get_feature to see the format.",
            schema: || obj(&[("definition", any("FeatureKind JSON"), true), ("name", string("Feature name"), false), ("keep_on_error", boolean("Keep the feature even if it fails to regenerate (default false = undo it)"), false)]),
            example: || json!({"cmd": "add_feature", "definition": {"Fillet": {"edges": [{"$edges": {"of_face": "top"}}], "radius": "2 mm"}}}),
        },
        CmdDoc {
            name: "update_feature",
            summary: "Change a feature: full `definition`, or a JSON merge `patch` of its current definition. Later features regenerate; new errors are reported in `changes`.",
            schema: || obj(&[("feature", feature("Feature id or name"), true), ("definition", any("New FeatureKind JSON"), false), ("patch", any("RFC 7386 merge patch, e.g. {\"Extrude\": {\"end\": {\"Blind\": \"25 mm\"}}}"), false), ("keep_on_error", boolean("Keep even if it fails"), false)]),
            example: || json!({"cmd": "update_feature", "feature": "Extrude 1", "patch": {"Extrude": {"end": {"Blind": "25 mm"}}}}),
        },
        CmdDoc {
            name: "delete_feature",
            summary: "Delete a feature (refuses when others depend on it unless with_dependents).",
            schema: || obj(&[("feature", feature("Feature id or name"), true), ("with_dependents", boolean("Also delete dependent features"), false)]),
            example: || json!({"cmd": "delete_feature", "feature": "Fillet 1"}),
        },
        CmdDoc {
            name: "rename_feature",
            summary: "Rename a feature.",
            schema: || obj(&[("feature", feature("Feature id or name"), true), ("name", string("New name"), true)]),
            example: || json!({"cmd": "rename_feature", "feature": "Extrude 1", "name": "Base plate"}),
        },
        CmdDoc {
            name: "suppress",
            summary: "Suppress (skip) or unsuppress a feature.",
            schema: || obj(&[("feature", feature("Feature id or name"), true), ("suppressed", boolean("true = suppress (default), false = unsuppress"), false)]),
            example: || json!({"cmd": "suppress", "feature": "Fillet 1", "suppressed": true}),
        },
        CmdDoc {
            name: "set_rollback",
            summary: "Move the rollback bar: only the first `index` features are active (null = all), or place it `after` a feature. New features are inserted at the bar.",
            schema: || obj(&[("index", integer("Active feature count; omit for all"), false), ("after", feature("Place the bar after this feature"), false)]),
            example: || json!({"cmd": "set_rollback", "after": "Extrude 1"}),
        },
        CmdDoc {
            name: "move_feature",
            summary: "Reorder a feature to a new index (must stay after what it references).",
            schema: || obj(&[("feature", feature("Feature id or name"), true), ("index", integer("New 0-based index"), true)]),
            example: || json!({"cmd": "move_feature", "feature": "Fillet 1", "index": 2}),
        },
        CmdDoc { name: "undo", summary: "Undo the last change (every mutating command is one undo step).", schema: empty, example: || json!({"cmd": "undo"}) },
        CmdDoc { name: "redo", summary: "Redo the last undone change.", schema: empty, example: || json!({"cmd": "redo"}) },
        CmdDoc {
            name: "set_variable",
            summary: "Create or change a variable; use it in any expression as #name. Everything depending on it regenerates. Give lengths with units (\"60 mm\"); a bare number makes a unitless variable (counts, ratios).",
            schema: || obj(&[("name", string("Variable name (letters, digits, _)"), true), ("value", qty(QTY), true)]),
            example: || json!({"cmd": "set_variable", "name": "width", "value": "60 mm"}),
        },
        CmdDoc { name: "list_variables", summary: "All variables with expressions and values.", schema: empty, example: || json!({"cmd": "list_variables"}) },
        CmdDoc {
            name: "delete_variable",
            summary: "Delete an unused variable.",
            schema: || obj(&[("name", string("Variable name"), true)]),
            example: || json!({"cmd": "delete_variable", "name": "width"}),
        },
        CmdDoc {
            name: "describe_schema",
            summary: "List commands, or give the full JSON schema + example of one (`command`), or of all (`all`).",
            schema: || obj(&[("command", string("Command name"), false), ("all", boolean("Full schemas of every command"), false)]),
            example: || json!({"cmd": "describe_schema", "command": "extrude"}),
        },
        CmdDoc {
            name: "batch",
            summary: "Run several commands in order; returns every response. stop_on_error (default true) stops at the first failure (earlier steps stay applied; undo them if needed).",
            schema: || obj(&[("commands", array(json!({"type": "object"}), "Requests, each {\"cmd\": ...}"), true), ("stop_on_error", boolean("Default true"), false)]),
            example: || json!({"cmd": "batch", "commands": [{"cmd": "set_variable", "name": "t", "value": "5 mm"}, {"cmd": "info"}]}),
        },
    ]
}
