//! The command table (order = order shown to clients).

mod docs;
mod face_edit;
mod geometry;
mod inspect;
mod hole;
mod mech;
mod parts;
mod sketch;

use serde_json::Value;

pub struct CmdDoc {
    pub name: &'static str,
    pub summary: &'static str,
    pub schema: fn() -> Value,
    pub example: fn() -> Value,
}

pub fn commands() -> Vec<CmdDoc> {
    let mut v = docs::document_cmds();
    v.extend(sketch::sketch_cmds());
    v.extend(geometry::feature_cmds());
    v.extend(mech::mech_cmds());
    v.extend(parts::parts_cmds());
    v.extend(hole::hole_cmds());
    v.extend(face_edit::face_edit_cmds());
    v.extend(geometry::query_cmds());
    v.extend(inspect::inspect_cmds());
    v
}
