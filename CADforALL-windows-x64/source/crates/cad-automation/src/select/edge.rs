//! Edge selectors.
//!
//! An edge selector is an edge id string, `"all"`, a list (union), or an
//! object whose fields are ANDed: `{"body", "type", "radius", "length",
//! "parallel_to", "perpendicular_to", "axis", "of_face", "between",
//! "created_by", "near", "extreme", "along", "or"}`.

use super::dir::{parse_dir, parse_point};
use super::ids::{edge_id, is_edge_id};
use crate::engine::Ctx;
use crate::protocol::args::{BodyRef, FeatureRef, Qty};
use crate::protocol::{CmdError, CmdResult};
use cad_core::{DVec3, EdgeTag};
use cad_kernel::{EdgeInfo, EdgeKind};
use cad_model::{BodyId, EdgeRef};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct EdgeQuery {
    pub body: Option<BodyRef>,
    /// "line" | "circle" (full circles and arcs) | "arc" (partial) | "full_circle" | "other"
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub radius: Option<Qty>,
    pub length: Option<Qty>,
    /// Straight edges parallel to this direction.
    pub parallel_to: Option<Value>,
    /// Straight edges perpendicular to this direction.
    pub perpendicular_to: Option<Value>,
    /// Circular edges whose axis is parallel to this direction.
    pub axis: Option<Value>,
    /// Edges bounding the faces matched by this face selector.
    pub of_face: Option<Value>,
    /// Edges shared by a face of selector 1 and a face of selector 2.
    pub between: Option<[Value; 2]>,
    pub created_by: Option<FeatureRef>,
    pub near: Option<Value>,
    pub extreme: Option<String>,
    pub along: Option<Value>,
    pub tolerance_deg: Option<f64>,
    pub or: Option<Vec<Value>>,
}

#[derive(Clone)]
pub struct EdgeCand {
    pub body: BodyId,
    pub tag: EdgeTag,
    pub info: EdgeInfo,
    pub mid: DVec3,
}

impl EdgeCand {
    pub fn edge_ref(&self) -> EdgeRef {
        EdgeRef { body: self.body, tag: self.tag }
    }
    pub fn line_dir(&self) -> Option<DVec3> {
        match &self.info.kind {
            EdgeKind::Line { a, b } => Some((*b - *a).normalize_or_zero()),
            _ => None,
        }
    }
    pub fn is_full_circle(&self) -> bool {
        match &self.info.kind {
            EdgeKind::Circle { radius, .. } => (self.info.length - std::f64::consts::TAU * radius).abs() < 1e-3 * radius.max(1.0),
            _ => false,
        }
    }
}

pub fn edge_kind_name(e: &EdgeCand) -> &'static str {
    match &e.info.kind {
        EdgeKind::Line { .. } => "line",
        EdgeKind::Circle { .. } if e.is_full_circle() => "circle",
        EdgeKind::Circle { .. } => "arc",
        EdgeKind::Other => "other",
    }
}

impl Ctx<'_> {
    pub fn edge_candidates(&self, body: Option<BodyId>) -> Vec<EdgeCand> {
        let mut out = Vec::new();
        for b in &self.state().bodies {
            if body.is_some_and(|id| id != b.id) {
                continue;
            }
            for e in &b.solid.edges {
                if let Some(info) = cad_kernel::edge_info(&b.solid, e.tag) {
                    let n = e.points.len().max(1) as f64;
                    let mid = e.points.iter().copied().fold(DVec3::ZERO, |a, p| a + p) / n;
                    out.push(EdgeCand { body: b.id, tag: e.tag, info, mid });
                }
            }
        }
        out
    }

    pub fn query_edges(&self, sel: &Value) -> CmdResult<Vec<EdgeCand>> {
        match sel {
            Value::String(s) if is_edge_id(s) => {
                let r = self.resolve_edge_id(s)?;
                Ok(self.edge_candidates(Some(r.body)).into_iter().filter(|c| c.tag == r.tag).collect())
            }
            Value::String(s) if s.eq_ignore_ascii_case("all") => Ok(self.edge_candidates(None)),
            Value::String(s) => Err(CmdError::bad(format!("unknown edge selector \"{s}\""))
                .with_hint("use an edge id from list_edges, \"all\", or an object like {\"of_face\":\"top\"} or {\"type\":\"circle\",\"radius\":\"5 mm\"}")),
            Value::Array(items) => {
                let mut out: Vec<EdgeCand> = Vec::new();
                for it in items {
                    for c in self.query_edges(it)? {
                        if !out.iter().any(|o| o.body == c.body && o.tag == c.tag) {
                            out.push(c);
                        }
                    }
                }
                Ok(out)
            }
            Value::Object(_) => {
                let q: EdgeQuery = serde_json::from_value(sel.clone()).map_err(|e| {
                    CmdError::bad(format!("invalid edge selector: {e}")).with_hint(
                        "fields: body, type, radius, length, parallel_to, perpendicular_to, axis, of_face, between, created_by, near, extreme, along, tolerance_deg, or",
                    )
                })?;
                self.run_edge_query(&q)
            }
            _ => Err(CmdError::bad(format!("invalid edge selector {sel}"))),
        }
    }

    fn run_edge_query(&self, q: &EdgeQuery) -> CmdResult<Vec<EdgeCand>> {
        let body = q.body.as_ref().map(|b| self.body_id(b)).transpose()?;
        let mut c: Vec<EdgeCand> = match &q.or {
            Some(subs) => self.query_edges(&Value::Array(subs.clone()))?.into_iter().filter(|e| body.is_none_or(|b| b == e.body)).collect(),
            None => self.edge_candidates(body),
        };
        let cos = q.tolerance_deg.unwrap_or(1.0).to_radians().cos();
        if let Some(fs) = &q.of_face {
            let faces = self.query_faces(fs)?;
            c.retain(|e| faces.iter().any(|f| f.body == e.body && (f.tag == e.tag.a || f.tag == e.tag.b)));
        }
        if let Some([s1, s2]) = &q.between {
            let f1 = self.query_faces(s1)?;
            let f2 = self.query_faces(s2)?;
            let has = |fs: &[super::face::FaceCand], e: &EdgeCand, t| fs.iter().any(|f| f.body == e.body && f.tag == t);
            c.retain(|e| (has(&f1, e, e.tag.a) && has(&f2, e, e.tag.b)) || (has(&f1, e, e.tag.b) && has(&f2, e, e.tag.a)));
        }
        if let Some(f) = &q.created_by {
            let id = self.feature_id(f)?.0;
            c.retain(|e| e.tag.a.feature == id || e.tag.b.feature == id);
        }
        if let Some(k) = &q.kind {
            let k = k.trim().to_ascii_lowercase();
            c.retain(|e| {
                let n = edge_kind_name(e);
                match k.as_str() {
                    "circle" | "circular" => n == "circle" || n == "arc",
                    "full_circle" => n == "circle",
                    "line" | "straight" | "linear" => n == "line",
                    other => n == other,
                }
            });
        }
        if let Some(r) = &q.radius {
            let want = self.eval_length(r)?;
            let tol = (want * 0.01).max(0.01);
            c.retain(|e| matches!(e.info.kind, EdgeKind::Circle { radius, .. } if (radius - want).abs() <= tol));
        }
        if let Some(l) = &q.length {
            let want = self.eval_length(l)?;
            let tol = (want * 0.005).max(0.01);
            c.retain(|e| (e.info.length - want).abs() <= tol);
        }
        if let Some(d) = &q.parallel_to {
            let d = parse_dir(d)?;
            c.retain(|e| e.line_dir().is_some_and(|ld| ld.dot(d).abs() >= cos));
        }
        if let Some(d) = &q.perpendicular_to {
            let d = parse_dir(d)?;
            let sin = (1.0 - cos * cos).sqrt();
            c.retain(|e| e.line_dir().is_some_and(|ld| ld.dot(d).abs() <= sin.max(1e-6)));
        }
        if let Some(d) = &q.axis {
            let d = parse_dir(d)?;
            c.retain(|e| matches!(e.info.kind, EdgeKind::Circle { axis, .. } if axis.normalize_or_zero().dot(d).abs() >= cos));
        }
        if let Some(e) = &q.extreme {
            let along = q.along.as_ref().map(parse_dir).transpose()?.unwrap_or(DVec3::Z);
            let sign = match e.trim().to_ascii_lowercase().as_str() {
                "max" => 1.0,
                "min" => -1.0,
                _ => return Err(CmdError::bad("\"extreme\" must be \"max\" or \"min\"")),
            };
            super::face::keep_extreme(&mut c, |x| sign * x.mid.dot(along));
        }
        if let Some(p) = &q.near {
            let p = self.p3_mm(parse_point(p)?);
            let st = self.state();
            let dist = |x: &EdgeCand| {
                let pts = st.body(x.body).map(|b| cad_kernel::edge_sample_points(&b.solid, x.tag)).unwrap_or_default();
                pts.iter().map(|s| s.distance(p)).fold(x.mid.distance(p), f64::min)
            };
            if let Some(best) = c.iter().min_by(|a, b| dist(a).total_cmp(&dist(b))).cloned() {
                c = vec![best];
            }
        }
        Ok(c)
    }

    pub fn select_edges(&self, sel: &Value) -> CmdResult<Vec<EdgeRef>> {
        let c = self.query_edges(sel)?;
        if c.is_empty() {
            let n = self.edge_candidates(None).len();
            return Err(CmdError::not_found(format!("no edge matches selector {sel}"))
                .with_hint(format!("the model has {n} edges; call list_edges (optionally with \"select\") to inspect them")));
        }
        Ok(c.iter().map(EdgeCand::edge_ref).collect())
    }

    pub fn select_one_edge(&self, sel: &Value) -> CmdResult<EdgeRef> {
        let v = self.select_edges(sel)?;
        if v.len() > 1 {
            let ids: Vec<String> = v.iter().take(8).map(|e| edge_id(e.body, e.tag)).collect();
            return Err(CmdError::invalid(format!("selector {sel} matches {} edges, exactly one is needed", v.len()))
                .with_hint(format!("narrow it (\"near\", \"extreme\") or use one id: {}", ids.join(", "))));
        }
        Ok(v[0])
    }
}
