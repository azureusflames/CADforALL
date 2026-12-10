//! `extrude`: sketch regions (or planar faces) → solid, with sensible defaults.

use crate::engine::Ctx;
use crate::protocol::command::Extrude;
use crate::protocol::{CmdError, CmdResult};
use cad_model::feature::{EndCondition, ExtrudeFeature, FeatureKind, OpKind};
use cad_model::{Expr, PlaneRef};
use serde_json::Value;

impl Ctx<'_> {
    pub fn extrude(&mut self, a: Extrude) -> CmdResult<Value> {
        let faces = match &a.faces {
            Some(sel) => self.select_faces(sel)?,
            None => Vec::new(),
        };
        let (sketch, regions) = if faces.is_empty() || a.sketch.is_some() || a.regions.is_some() {
            let sk = self.sketch_id(a.sketch.as_ref())?;
            (Some(sk), self.region_refs(sk, a.regions.as_ref())?)
        } else {
            (None, Vec::new())
        };
        let op = self.body_op(a.op.as_deref(), a.targets.as_ref(), self.default_op())?;
        let end = if a.through_all {
            EndCondition::ThroughAll
        } else if let Some(sel) = &a.up_to {
            let face = self.select_one_face(sel)?;
            let offset = a.offset.as_ref().map(|q| q.expr()).unwrap_or_else(|| "0 mm".into());
            EndCondition::UpToFace { face, offset: Expr::new(offset) }
        } else {
            let d = a.depth.as_ref().ok_or_else(|| {
                CmdError::bad("extrude needs \"depth\" (e.g. \"10 mm\"), \"through_all\": true, or \"up_to\": <face selector>")
            })?;
            let v = self.eval_length(d)?;
            if v <= 0.0 {
                return Err(CmdError::invalid("depth must be positive").with_hint("use \"direction\": \"reverse\" to extrude the other way"));
            }
            if a.symmetric { EndCondition::Symmetric(Expr::new(d.expr())) } else { EndCondition::Blind(Expr::new(d.expr())) }
        };
        let mut second = match &a.second_depth {
            Some(q) => {
                self.eval_length(q)?;
                Some(EndCondition::Blind(Expr::new(q.expr())))
            }
            None => None,
        };
        if let Some(d) = &a.draft {
            self.eval_angle(d)?;
        }
        let flip = self.extrude_flip(a.direction.as_deref(), op.kind, sketch, !faces.is_empty())?;
        // Through-all cuts from a datum plane go both ways unless a direction was given.
        let auto_dir = a.direction.as_deref().is_none_or(|d| d.eq_ignore_ascii_case("auto"));
        if a.through_all && auto_dir && second.is_none() && faces.is_empty() && matches!(op.kind, OpKind::Remove | OpKind::Intersect) {
            let on_face = sketch.and_then(|s| self.feature(s).ok()).is_some_and(|f| matches!(&f.kind, FeatureKind::Sketch(s) if matches!(s.plane, PlaneRef::Face(_))));
            if !on_face {
                second = Some(EndCondition::ThroughAll);
            }
        }
        let def = ExtrudeFeature { regions, faces, end, second, flip, draft: a.draft.as_ref().map(|q| Expr::new(q.expr())), op };
        let id = self.add_checked(FeatureKind::Extrude(def), a.name, a.keep_on_error)?;
        self.feature_result(id)
    }

    /// Direction: "normal" / "reverse", or "auto": cuts and intersections go
    /// into the material (against a face's outward normal, or toward the
    /// bodies for sketches on datum planes); adds go along the normal.
    fn extrude_flip(&self, dir: Option<&str>, op: OpKind, sketch: Option<cad_model::FeatureId>, faces: bool) -> CmdResult<bool> {
        match dir.map(|d| d.trim().to_ascii_lowercase()).as_deref() {
            Some("normal") | Some("forward") => return Ok(false),
            Some("reverse") | Some("reversed") | Some("flip") | Some("opposite") => return Ok(true),
            None | Some("auto") => {}
            Some(other) => return Err(CmdError::bad(format!("unknown direction \"{other}\"")).with_hint("use auto, normal or reverse")),
        }
        if !matches!(op, OpKind::Remove | OpKind::Intersect) {
            return Ok(false);
        }
        if faces {
            return Ok(true);
        }
        let Some(sk) = sketch else { return Ok(false) };
        let on_face = matches!(&self.feature(sk)?.kind, FeatureKind::Sketch(s) if matches!(s.plane, PlaneRef::Face(_)));
        if on_face {
            return Ok(true);
        }
        let Some(solved) = self.state().sketches.get(&sk) else { return Ok(false) };
        let mut bb = cad_core::BBox3::EMPTY;
        for b in &self.state().bodies {
            bb = bb.union(&b.solid.bbox());
        }
        Ok(!bb.is_empty() && solved.plane.signed_distance(bb.center()) < 0.0)
    }
}
