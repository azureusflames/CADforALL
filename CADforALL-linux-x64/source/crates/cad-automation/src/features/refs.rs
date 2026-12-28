//! Friendly plane / axis / region / operation arguments → model references.

use crate::engine::Ctx;
use crate::protocol::args::{BodyRef, FeatureRef, Qty};
use crate::protocol::{CmdError, CmdResult};
use crate::select::ids::{is_edge_id, is_face_id};
use cad_kernel::FaceKind;
use cad_model::feature::{BodyOp, FeatureKind, OpKind, PlaneDef, PlaneFeature};
use cad_model::{AxisRef, Expr, FeatureId, PlaneRef, RegionRef, SketchEntityRef};
use serde_json::Value;

/// A resolved plane: an existing reference, or a construction plane to create first.
pub enum PlaneOut {
    Ref(PlaneRef),
    NewPlane(PlaneFeature),
}

const PLANE_HINT: &str = "planes: \"Top\" (XY), \"Front\" (XZ), \"Right\" (YZ), a face id, {\"face\": selector}, {\"feature\": \"Plane 1\"}, {\"offset\": {\"base\": \"Top\", \"distance\": \"20 mm\"}}";

impl Ctx<'_> {
    /// Resolve a plane argument (default Top).
    pub fn plane_spec(&self, v: Option<&Value>) -> CmdResult<PlaneOut> {
        let Some(v) = v else { return Ok(PlaneOut::Ref(PlaneRef::Top)) };
        match v {
            Value::String(s) => self.plane_name(s).map(PlaneOut::Ref),
            Value::Object(o) if o.len() == 1 => {
                let (k, val) = o.iter().next().expect("one");
                match k.as_str() {
                    "face" => Ok(PlaneOut::Ref(PlaneRef::Face(self.planar_face(val)?))),
                    "feature" => {
                        let f: FeatureRef = serde_json::from_value(val.clone()).map_err(|e| CmdError::bad(e.to_string()))?;
                        Ok(PlaneOut::Ref(self.plane_feature(&f)?))
                    }
                    "offset" => {
                        let base = val.get("base").cloned().unwrap_or(Value::String("Top".into()));
                        let dist: Qty = val
                            .get("distance")
                            .map(|d| serde_json::from_value(d.clone()))
                            .transpose()
                            .map_err(|e| CmdError::bad(e.to_string()))?
                            .ok_or_else(|| CmdError::bad("offset plane needs \"distance\""))?;
                        self.eval_length(&dist)?;
                        let PlaneOut::Ref(base) = self.plane_spec(Some(&base))? else {
                            return Err(CmdError::bad("an offset plane's base must be an existing plane or face"));
                        };
                        Ok(PlaneOut::NewPlane(PlaneFeature { def: PlaneDef::Offset { base, distance: Expr::new(dist.expr()) }, flip: false }))
                    }
                    "three_points" => {
                        let pts: [[f64; 3]; 3] = serde_json::from_value(val.clone()).map_err(|_| CmdError::bad("three_points needs [[x,y,z],[x,y,z],[x,y,z]]"))?;
                        let pts = pts.map(|p| self.p3_mm(p).to_array());
                        Ok(PlaneOut::NewPlane(PlaneFeature { def: PlaneDef::ThreePoints { points: pts }, flip: false }))
                    }
                    _ => Err(CmdError::bad(format!("unknown plane key \"{k}\"")).with_hint(PLANE_HINT)),
                }
            }
            _ => Err(CmdError::bad(format!("invalid plane {v}")).with_hint(PLANE_HINT)),
        }
    }

    /// A plane that must already exist (no new construction plane allowed).
    pub fn plane_ref(&self, v: &Value) -> CmdResult<PlaneRef> {
        match self.plane_spec(Some(v))? {
            PlaneOut::Ref(p) => Ok(p),
            PlaneOut::NewPlane(_) => Err(CmdError::bad("an offset plane is not allowed here; create it first with create_sketch or add_feature")),
        }
    }

    fn plane_name(&self, s: &str) -> CmdResult<PlaneRef> {
        match s.trim().to_ascii_lowercase().as_str() {
            "top" | "xy" => return Ok(PlaneRef::Top),
            "front" | "xz" => return Ok(PlaneRef::Front),
            "right" | "yz" => return Ok(PlaneRef::Right),
            _ => {}
        }
        if is_face_id(s) {
            return Ok(PlaneRef::Face(self.planar_face(&Value::String(s.into()))?));
        }
        self.plane_feature(&FeatureRef::Name(s.into())).map_err(|_| CmdError::bad(format!("unknown plane \"{s}\"")).with_hint(PLANE_HINT))
    }

    fn plane_feature(&self, f: &FeatureRef) -> CmdResult<PlaneRef> {
        let id = self.feature_id(f)?;
        match self.feature(id)?.kind {
            FeatureKind::Plane(_) => Ok(PlaneRef::Feature(id)),
            _ => Err(CmdError::invalid(format!("feature {} is not a construction plane", id.0))),
        }
    }

    fn planar_face(&self, sel: &Value) -> CmdResult<cad_model::FaceRef> {
        let f = self.select_one_face(sel)?;
        let info = self.state().body(f.body).and_then(|b| cad_kernel::face_info(&b.solid, f.tag));
        match info.map(|i| i.kind) {
            Some(FaceKind::Plane { .. }) => Ok(f),
            _ => Err(CmdError::invalid("the selected face is not planar").with_hint("pick a flat face, e.g. {\"type\":\"plane\",\"normal\":\"+Z\",\"extreme\":\"max\"}")),
        }
    }

    /// Resolve an axis argument plus whether a negative principal axis
    /// (`"-X"`, `"-Y"`, `"-Z"`) was requested.
    pub fn axis_spec_signed(&self, v: &Value, sketch: Option<FeatureId>) -> CmdResult<(AxisRef, bool)> {
        let hint = "axes: \"X\", \"Y\", \"Z\" (or \"-X\", \"-Y\", \"-Z\"), an edge id, {\"edge\": selector}, {\"face\": selector} (cylinder axis / plane normal), {\"sketch_line\": <entity id>, \"sketch\": ..}, {\"feature\": \"Axis 1\"}";
        match v {
            Value::String(s) => match s.trim().to_ascii_uppercase().as_str() {
                "X" | "+X" => Ok((AxisRef::X, false)),
                "-X" => Ok((AxisRef::X, true)),
                "Y" | "+Y" => Ok((AxisRef::Y, false)),
                "-Y" => Ok((AxisRef::Y, true)),
                "Z" | "+Z" => Ok((AxisRef::Z, false)),
                "-Z" => Ok((AxisRef::Z, true)),
                _ if is_edge_id(s) => Ok((AxisRef::Edge(self.resolve_edge_id(s)?), false)),
                _ if is_face_id(s) => Ok((AxisRef::Face(self.resolve_face_id(s)?), false)),
                _ => Err(CmdError::bad(format!("unknown axis \"{s}\"")).with_hint(hint)),
            },
            Value::Object(o) => {
                if let Some(e) = o.get("edge") {
                    return Ok((AxisRef::Edge(self.select_one_edge(e)?), false));
                }
                if let Some(f) = o.get("face") {
                    return Ok((AxisRef::Face(self.select_one_face(f)?), false));
                }
                if let Some(f) = o.get("feature") {
                    let f: FeatureRef = serde_json::from_value(f.clone()).map_err(|e| CmdError::bad(e.to_string()))?;
                    return Ok((AxisRef::Feature(self.feature_id(&f)?), false));
                }
                if let Some(l) = o.get("sketch_line") {
                    let sk = match o.get("sketch") {
                        Some(s) => self.sketch_id(Some(&serde_json::from_value(s.clone()).map_err(|e| CmdError::bad(e.to_string()))?))?,
                        None => sketch.map(Ok).unwrap_or_else(|| self.last_sketch())?,
                    };
                    let entity = l.as_u64().ok_or_else(|| CmdError::bad("sketch_line must be a sketch entity id (see get_sketch)"))?;
                    let solved = self.state().sketches.get(&sk).ok_or_else(|| CmdError::not_found("the sketch is not solved"))?;
                    if !solved.sketch.geometry(entity).is_some_and(|g| g.is_line()) {
                        return Err(CmdError::invalid(format!("sketch entity {entity} is not a line")));
                    }
                    return Ok((AxisRef::SketchLine(SketchEntityRef { sketch: sk, entity }), false));
                }
                Err(CmdError::bad(format!("invalid axis {v}")).with_hint(hint))
            }
            _ => Err(CmdError::bad(format!("invalid axis {v}")).with_hint(hint)),
        }
    }

    /// Resolve an unsigned axis argument. Rejects `"-X"`, `"-Y"`, `"-Z"` when
    /// the caller cannot preserve axis negation.
    pub fn axis_spec(&self, v: &Value, sketch: Option<FeatureId>) -> CmdResult<AxisRef> {
        let (ax, neg) = self.axis_spec_signed(v, sketch)?;
        if neg {
            return Err(CmdError::bad(format!("signed axis {v} is not supported here; use \"X\", \"Y\" or \"Z\"")));
        }
        Ok(ax)
    }

    /// Regions of `sketch`: "auto" (default; skips discs that fill holes), "all",
    /// "text" (every letter of every text, without letter counters), or ids.
    pub fn region_refs(&self, sketch: FeatureId, v: Option<&Value>) -> CmdResult<Vec<RegionRef>> {
        let solved = self.state().sketches.get(&sketch).ok_or_else(|| {
            CmdError::not_found(format!("sketch {} is not solved in the current state", sketch.0)).with_hint("is it after the rollback bar or failing? see list_features")
        })?;
        if solved.regions.is_empty() {
            return Err(CmdError::invalid(format!("sketch {} has no closed regions", sketch.0)).with_hint("close the profile; get_sketch shows open_chains"));
        }
        let islands = crate::sketch::query::island_regions(&solved.regions);
        let mk = |id: u64| RegionRef { sketch, region: id };
        let mode = v.and_then(|x| x.as_str()).map(|s| s.trim().to_ascii_lowercase());
        match (v, mode.as_deref()) {
            (None, _) | (_, Some("auto")) => Ok(solved.regions.iter().filter(|r| !islands.contains(&r.id)).map(|r| mk(r.id)).collect()),
            (_, Some("all")) => Ok(solved.regions.iter().map(|r| mk(r.id)).collect()),
            (_, Some("text")) => {
                let ids = cad_sketch::text_regions(&solved.sketch, &solved.regions, None);
                if ids.is_empty() {
                    return Err(CmdError::invalid(format!("sketch {} has no text regions", sketch.0)));
                }
                Ok(ids.into_iter().map(mk).collect())
            }
            (Some(Value::Array(items)), _) => items
                .iter()
                .map(|it| {
                    let id = match it {
                        Value::String(s) => s.trim().parse::<u64>().ok(),
                        Value::Number(n) => n.as_u64(),
                        _ => None,
                    }
                    .ok_or_else(|| CmdError::bad(format!("invalid region id {it}")))?;
                    if solved.regions.iter().any(|r| r.id == id) {
                        Ok(mk(id))
                    } else {
                        Err(CmdError::not_found(format!("sketch {} has no region {id}", sketch.0)).with_hint("get_sketch lists region ids"))
                    }
                })
                .collect(),
            _ => Err(CmdError::bad("\"regions\" must be \"auto\", \"all\" or a list of region ids")),
        }
    }

    pub fn body_op(&self, op: Option<&str>, targets: Option<&Vec<BodyRef>>, default: OpKind) -> CmdResult<BodyOp> {
        let kind = match op.map(|s| s.trim().to_ascii_lowercase()) {
            None => default,
            Some(s) => match s.as_str() {
                "new" => OpKind::New,
                "add" | "union" | "join" => OpKind::Add,
                "remove" | "cut" | "subtract" | "difference" => OpKind::Remove,
                "intersect" | "intersection" => OpKind::Intersect,
                _ => return Err(CmdError::bad(format!("unknown op \"{s}\"")).with_hint("use new, add, remove or intersect")),
            },
        };
        let targets = match targets {
            Some(t) => t.iter().map(|b| self.body_id(b)).collect::<CmdResult<_>>()?,
            None => Vec::new(),
        };
        Ok(BodyOp { kind, targets })
    }

    /// Default op: "new" when there are no bodies yet, else "add".
    pub fn default_op(&self) -> OpKind {
        if self.state().bodies.is_empty() { OpKind::New } else { OpKind::Add }
    }
}
