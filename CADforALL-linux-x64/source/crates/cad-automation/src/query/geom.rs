//! list_faces / list_edges / select: describe B-rep geometry as JSON so an
//! AI can "see" the model.

use crate::engine::Ctx;
use crate::protocol::command::{ListGeom, SelectArgs};
use crate::protocol::{CmdError, CmdResult};
use crate::select::edge::{edge_kind_name, EdgeCand};
use crate::select::face::{kind_name, role_name, FaceCand};
use crate::select::{edge_id, face_id};
use cad_kernel::{EdgeKind, FaceKind};
use serde_json::{json, Value};

const DEFAULT_LIMIT: usize = 200;

impl Ctx<'_> {
    fn feature_name(&self, id: u64) -> String {
        self.studio().ok().and_then(|s| s.feature(cad_model::FeatureId(id))).map(|f| f.name.clone()).unwrap_or_default()
    }

    pub fn face_json(&self, c: &FaceCand) -> Value {
        let mut v = json!({
            "id": face_id(c.body, c.tag),
            "body": c.body.0,
            "type": kind_name(&c.info.kind),
            "area": self.area(c.info.area),
            "centroid": self.pt(c.info.centroid),
            "created_by": {"feature": c.tag.feature, "name": self.feature_name(c.tag.feature), "role": role_name(c.tag.role)},
        });
        match &c.info.kind {
            FaceKind::Plane { plane } => {
                v["normal"] = self.dir(plane.normal);
                v["plane_offset"] = json!(self.len(plane.origin.dot(plane.normal)));
            }
            FaceKind::Cylinder { axis, radius } => {
                v["radius"] = json!(self.len(*radius));
                v["axis"] = json!({"origin": self.pt(axis.origin), "dir": self.dir(axis.dir)});
            }
            FaceKind::Cone { axis, half_angle } => {
                v["half_angle_deg"] = json!(crate::engine::r6(half_angle.to_degrees()));
                v["axis"] = json!({"origin": self.pt(axis.origin), "dir": self.dir(axis.dir)});
            }
            FaceKind::Sphere { center, radius } => {
                v["center"] = self.pt(*center);
                v["radius"] = json!(self.len(*radius));
            }
            FaceKind::Torus { axis, major, minor } => {
                v["major_radius"] = json!(self.len(*major));
                v["radius"] = json!(self.len(*minor));
                v["axis"] = json!({"origin": self.pt(axis.origin), "dir": self.dir(axis.dir)});
            }
            FaceKind::Other => v["avg_normal"] = self.dir(c.info.normal),
        }
        v
    }

    pub fn edge_json(&self, c: &EdgeCand) -> Value {
        let mut v = json!({
            "id": edge_id(c.body, c.tag),
            "body": c.body.0,
            "type": edge_kind_name(c),
            "length": self.len(c.info.length),
            "start": self.pt(c.info.start),
            "end": self.pt(c.info.end),
            "faces": [face_id(c.body, c.tag.a), face_id(c.body, c.tag.b)],
        });
        match &c.info.kind {
            EdgeKind::Line { a, b } => v["direction"] = self.dir((*b - *a).normalize_or_zero()),
            EdgeKind::Circle { center, axis, radius } => {
                v["center"] = self.pt(*center);
                v["radius"] = json!(self.len(*radius));
                v["axis"] = self.dir(axis.normalize_or_zero());
            }
            EdgeKind::Other => v["midpoint"] = self.pt(c.mid),
        }
        v
    }

    fn scoped_body(&self, a: &ListGeom) -> CmdResult<Option<cad_model::BodyId>> {
        a.body.as_ref().map(|b| self.body_id(b)).transpose()
    }

    pub fn list_faces(&mut self, a: ListGeom) -> CmdResult<Value> {
        let body = self.scoped_body(&a)?;
        let mut c = match &a.select {
            Some(sel) => self.query_faces(sel)?,
            None => self.face_candidates(body),
        };
        if let Some(b) = body {
            c.retain(|f| f.body == b);
        }
        let total = c.len();
        let limit = a.limit.unwrap_or(DEFAULT_LIMIT);
        let faces: Vec<Value> = c.iter().take(limit).map(|f| self.face_json(f)).collect();
        let mut v = json!({"count": total, "faces": faces});
        if total > limit {
            v["truncated"] = json!(format!("showing {limit} of {total}; pass \"limit\" or a \"select\" filter"));
        }
        Ok(v)
    }

    pub fn list_edges(&mut self, a: ListGeom) -> CmdResult<Value> {
        let body = self.scoped_body(&a)?;
        let mut c = match &a.select {
            Some(sel) => self.query_edges(sel)?,
            None => self.edge_candidates(body),
        };
        if let Some(b) = body {
            c.retain(|e| e.body == b);
        }
        let total = c.len();
        let limit = a.limit.unwrap_or(DEFAULT_LIMIT);
        let edges: Vec<Value> = c.iter().take(limit).map(|e| self.edge_json(e)).collect();
        let mut v = json!({"count": total, "edges": edges});
        if total > limit {
            v["truncated"] = json!(format!("showing {limit} of {total}; pass \"limit\" or a \"select\" filter"));
        }
        Ok(v)
    }

    /// Resolve selectors to ids (dry run for a feature's face/edge argument).
    pub fn select_cmd(&mut self, a: SelectArgs) -> CmdResult<Value> {
        if a.faces.is_none() && a.edges.is_none() {
            return Err(CmdError::bad("pass \"faces\" and/or \"edges\" selectors"));
        }
        let mut v = json!({});
        if let Some(s) = &a.faces {
            let ids: Vec<String> = self.query_faces(s)?.iter().map(|f| face_id(f.body, f.tag)).collect();
            v["faces"] = json!(ids);
        }
        if let Some(s) = &a.edges {
            let ids: Vec<String> = self.query_edges(s)?.iter().map(|e| edge_id(e.body, e.tag)).collect();
            v["edges"] = json!(ids);
        }
        Ok(v)
    }
}
