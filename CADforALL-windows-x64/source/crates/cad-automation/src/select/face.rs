//! Face selectors.
//!
//! A face selector is a face id string, a shorthand (`"top"`, `"bottom"`,
//! `"front"`, `"back"`, `"left"`, `"right"`, `"all"`), a list of selectors
//! (union), or an object whose fields are all ANDed:
//! `{"body", "type", "normal", "radius", "created_by", "role", "near",
//!   "extreme", "along", "largest", "smallest", "or"}`.

use super::dir::{parse_dir, parse_point};
use super::ids::{face_id, is_face_id};
use crate::engine::Ctx;
use crate::protocol::args::{BodyRef, FeatureRef, Qty};
use crate::protocol::{CmdError, CmdResult};
use cad_core::{DVec3, FaceTag};
use cad_kernel::{FaceInfo, FaceKind};
use cad_model::{BodyId, FaceRef};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct FaceQuery {
    pub body: Option<BodyRef>,
    /// "plane" | "cylinder" | "cone" | "sphere" | "torus" | "other"
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// Outward normal of planar faces, e.g. "+Z" or [0,0,1].
    pub normal: Option<Value>,
    /// Angular tolerance for `normal` in degrees (default 1).
    pub tolerance_deg: Option<f64>,
    /// Cylinder/sphere radius (cone: none; torus: minor radius).
    pub radius: Option<Qty>,
    /// Faces created by this feature.
    pub created_by: Option<FeatureRef>,
    /// "start_cap" | "end_cap" | "side" | "fillet" | "chamfer" | "shell_inner" | "primitive" | "copy" | "split" | "imported"
    pub role: Option<String>,
    /// Keep only the face closest to this point.
    pub near: Option<Value>,
    /// "max" | "min": keep the faces furthest along `along` (default: `normal`, else +Z).
    pub extreme: Option<String>,
    pub along: Option<Value>,
    pub largest: Option<bool>,
    pub smallest: Option<bool>,
    /// Union of sub-selectors (other fields still filter the union).
    pub or: Option<Vec<Value>>,
}

/// A candidate face with its geometric info.
#[derive(Clone)]
pub struct FaceCand {
    pub body: BodyId,
    pub tag: FaceTag,
    pub info: FaceInfo,
}

impl FaceCand {
    pub fn face_ref(&self) -> FaceRef {
        FaceRef { body: self.body, tag: self.tag }
    }
    pub fn plane_normal(&self) -> Option<DVec3> {
        match &self.info.kind {
            FaceKind::Plane { plane } => Some(plane.normal),
            _ => None,
        }
    }
}

pub fn kind_name(k: &FaceKind) -> &'static str {
    match k {
        FaceKind::Plane { .. } => "plane",
        FaceKind::Cylinder { .. } => "cylinder",
        FaceKind::Cone { .. } => "cone",
        FaceKind::Sphere { .. } => "sphere",
        FaceKind::Torus { .. } => "torus",
        FaceKind::Other => "other",
    }
}

pub fn role_name(r: cad_core::Role) -> &'static str {
    use cad_core::Role::*;
    match r {
        StartCap => "start_cap",
        EndCap => "end_cap",
        Side => "side",
        Fillet => "fillet",
        Chamfer => "chamfer",
        ShellInner => "shell_inner",
        Imported => "imported",
        Primitive => "primitive",
        Split => "split",
        Copy => "copy",
    }
}

fn shorthand(s: &str) -> Option<FaceQuery> {
    let n = match s.trim().to_ascii_lowercase().as_str() {
        "top" => "+Z",
        "bottom" => "-Z",
        "front" => "-Y",
        "back" => "+Y",
        "right" => "+X",
        "left" => "-X",
        _ => return None,
    };
    Some(FaceQuery { kind: Some("plane".into()), normal: Some(json!(n)), extreme: Some("max".into()), ..Default::default() })
}

impl Ctx<'_> {
    /// Every face of `body` (or of all bodies).
    pub fn face_candidates(&self, body: Option<BodyId>) -> Vec<FaceCand> {
        let mut out = Vec::new();
        for b in &self.state().bodies {
            if body.is_some_and(|id| id != b.id) {
                continue;
            }
            for f in &b.solid.faces {
                if let Some(info) = cad_kernel::face_info(&b.solid, f.tag) {
                    out.push(FaceCand { body: b.id, tag: f.tag, info });
                }
            }
        }
        out
    }

    /// Faces matching a selector (possibly none).
    pub fn query_faces(&self, sel: &Value) -> CmdResult<Vec<FaceCand>> {
        match sel {
            Value::String(s) if is_face_id(s) => {
                let r = self.resolve_face_id(s)?;
                Ok(self.face_candidates(Some(r.body)).into_iter().filter(|c| c.tag == r.tag).collect())
            }
            Value::String(s) if s.eq_ignore_ascii_case("all") => Ok(self.face_candidates(None)),
            Value::String(s) => match shorthand(s) {
                Some(q) => self.run_face_query(&q),
                None => Err(CmdError::bad(format!("unknown face selector \"{s}\""))
                    .with_hint("use a face id from list_faces, \"top\"/\"bottom\"/\"front\"/\"back\"/\"left\"/\"right\"/\"all\", or an object like {\"type\":\"plane\",\"normal\":\"+Z\",\"extreme\":\"max\"}")),
            },
            Value::Array(items) => {
                let mut out: Vec<FaceCand> = Vec::new();
                for it in items {
                    for c in self.query_faces(it)? {
                        push_unique(&mut out, c, |o, c| o.body == c.body && o.tag == c.tag);
                    }
                }
                Ok(out)
            }
            Value::Object(_) => {
                let q: FaceQuery = serde_json::from_value(sel.clone()).map_err(|e| {
                    CmdError::bad(format!("invalid face selector: {e}"))
                        .with_hint("fields: body, type, normal, tolerance_deg, radius, created_by, role, near, extreme, along, largest, smallest, or")
                })?;
                self.run_face_query(&q)
            }
            _ => Err(CmdError::bad(format!("invalid face selector {sel}"))),
        }
    }

    fn run_face_query(&self, q: &FaceQuery) -> CmdResult<Vec<FaceCand>> {
        let body = q.body.as_ref().map(|b| self.body_id(b)).transpose()?;
        let mut c = match &q.or {
            Some(subs) => self.query_faces(&Value::Array(subs.clone()))?.into_iter().filter(|f| body.is_none_or(|b| b == f.body)).collect(),
            None => self.face_candidates(body),
        };
        if let Some(f) = &q.created_by {
            let id = self.feature_id(f)?;
            c.retain(|x| x.tag.feature == id.0);
        }
        if let Some(r) = &q.role {
            let r = r.trim().to_ascii_lowercase();
            c.retain(|x| role_name(x.tag.role) == r);
        }
        if let Some(k) = &q.kind {
            let k = k.trim().to_ascii_lowercase();
            let k = if k == "planar" || k == "flat" { "plane".to_string() } else { k };
            c.retain(|x| kind_name(&x.info.kind) == k);
        }
        let normal = q.normal.as_ref().map(parse_dir).transpose()?;
        if let Some(n) = normal {
            let cos = q.tolerance_deg.unwrap_or(1.0).to_radians().cos();
            c.retain(|x| x.plane_normal().is_some_and(|pn| pn.dot(n) >= cos));
        }
        if let Some(r) = &q.radius {
            let want = self.eval_length(r)?;
            let tol = (want * 0.01).max(0.01);
            c.retain(|x| face_radius(&x.info.kind).is_some_and(|fr| (fr - want).abs() <= tol));
        }
        if let Some(e) = &q.extreme {
            let along = match &q.along {
                Some(a) => parse_dir(a)?,
                None => normal.unwrap_or(DVec3::Z),
            };
            let sign = parse_extreme_sign(e)?;
            keep_extreme(&mut c, |x| sign * x.info.centroid.dot(along));
        }
        if q.largest == Some(true) {
            keep_extreme(&mut c, |x| x.info.area);
            c.truncate(1);
        }
        if q.smallest == Some(true) {
            keep_extreme(&mut c, |x| -x.info.area);
            c.truncate(1);
        }
        if let Some(p) = &q.near {
            let p = self.p3_mm(parse_point(p)?);
            let st = self.state();
            keep_nearest(&mut c, |x| {
                let pts = st.body(x.body).map(|b| cad_kernel::face_sample_points(&b.solid, x.tag)).unwrap_or_default();
                pts.iter().map(|s| s.distance(p)).fold(x.info.centroid.distance(p), f64::min)
            });
        }
        Ok(c)
    }

    /// Faces matching a selector; at least one, else an actionable error.
    pub fn select_faces(&self, sel: &Value) -> CmdResult<Vec<FaceRef>> {
        let c = self.query_faces(sel)?;
        if c.is_empty() {
            let all = self.face_candidates(None);
            let mut kinds: Vec<String> = all.iter().map(|x| kind_name(&x.info.kind).to_string()).collect();
            kinds.sort();
            kinds.dedup();
            return Err(CmdError::not_found(format!("no face matches selector {sel}")).with_hint(format!(
                "the model has {} faces (types: {}); call list_faces to see normals/centroids",
                all.len(),
                kinds.join(", ")
            )));
        }
        Ok(c.iter().map(FaceCand::face_ref).collect())
    }

    /// Exactly one face.
    pub fn select_one_face(&self, sel: &Value) -> CmdResult<FaceRef> {
        let v = self.select_faces(sel)?;
        if v.len() > 1 {
            let ids: Vec<String> = v.iter().take(8).map(|f| face_id(f.body, f.tag)).collect();
            return Err(CmdError::invalid(format!("selector {sel} matches {} faces, exactly one is needed", v.len()))
                .with_hint(format!("narrow it (add \"near\", \"largest\", \"extreme\") or use one id: {}", ids.join(", "))));
        }
        Ok(v[0])
    }
}

pub fn face_radius(k: &FaceKind) -> Option<f64> {
    match k {
        FaceKind::Cylinder { radius, .. } | FaceKind::Sphere { radius, .. } => Some(*radius),
        FaceKind::Torus { minor, .. } => Some(*minor),
        _ => None,
    }
}

/// Keep the items whose score is within tolerance of the maximum.
pub fn keep_extreme<T>(c: &mut Vec<T>, score: impl Fn(&T) -> f64) {
    let Some(max) = c.iter().map(&score).reduce(f64::max) else { return };
    let tol = 1e-4 + max.abs() * 1e-9;
    c.retain(|x| score(x) >= max - tol);
}

pub fn parse_extreme_sign(s: &str) -> CmdResult<f64> {
    match s.trim().to_ascii_lowercase().as_str() {
        "max" => Ok(1.0),
        "min" => Ok(-1.0),
        _ => Err(CmdError::bad("\"extreme\" must be \"max\" or \"min\"")),
    }
}

pub fn keep_nearest<T: Clone>(c: &mut Vec<T>, dist: impl Fn(&T) -> f64) {
    if let Some(best) = c.iter().min_by(|a, b| dist(a).total_cmp(&dist(b))).cloned() {
        *c = vec![best];
    }
}

pub fn push_unique<T>(out: &mut Vec<T>, item: T, same: impl Fn(&T, &T) -> bool) {
    if !out.iter().any(|o| same(o, &item)) {
        out.push(item);
    }
}
