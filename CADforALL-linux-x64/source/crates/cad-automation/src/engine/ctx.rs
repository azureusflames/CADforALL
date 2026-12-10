//! Per-command context: lookups (studio, features, bodies), units and the
//! "add a feature, undo it again if it fails" helper.

use super::Engine;
use crate::protocol::args::{BodyRef, FeatureRef, Qty};
use crate::protocol::{CmdError, CmdResult, ErrorCode};
use cad_core::{DVec3, LengthUnit};
use cad_model::feature::{Feature, FeatureKind};
use cad_model::regen::{Evaluator, RegenState};
use cad_model::{BodyId, Expr, FeatureId, ItemId, PartStudio, Session};
use serde_json::{json, Value};
use std::sync::OnceLock;

pub struct Ctx<'a> {
    pub engine: &'a mut Engine,
    pub session: &'a mut Session,
}

fn empty_state() -> &'static RegenState {
    static E: OnceLock<RegenState> = OnceLock::new();
    E.get_or_init(RegenState::default)
}

/// Round for compact JSON output (6 decimals).
pub fn r6(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    let x = (v * 1e6).round() / 1e6;
    if x == 0.0 { 0.0 } else { x }
}

impl Ctx<'_> {
    // ---- studio / state -------------------------------------------------

    pub fn studio_id(&self) -> CmdResult<ItemId> {
        let doc = &self.session.doc;
        if let Some(id) = self.engine.studio
            && doc.studio(id).is_some()
        {
            return Ok(id);
        }
        doc.studios.first().map(|s| s.id).ok_or_else(|| CmdError::not_found("the document has no part studio"))
    }

    pub fn studio(&self) -> CmdResult<&PartStudio> {
        let id = self.studio_id()?;
        Ok(self.session.doc.studio(id).expect("studio exists"))
    }

    /// Regeneration result of the active studio.
    pub fn state(&self) -> &RegenState {
        self.studio_id().ok().and_then(|id| self.session.result(id)).unwrap_or(empty_state())
    }

    // ---- lookups ----------------------------------------------------------

    pub fn feature_id(&self, r: &FeatureRef) -> CmdResult<FeatureId> {
        let st = self.studio()?;
        let found = match r {
            FeatureRef::Id(n) => st.feature(FeatureId(*n)).map(|f| f.id),
            FeatureRef::Name(s) => {
                let t = s.trim();
                let by_id = t.strip_prefix('F').or(t.strip_prefix('f')).and_then(|n| n.parse::<u64>().ok()).or(t.parse::<u64>().ok());
                by_id
                    .and_then(|n| st.feature(FeatureId(n)).map(|f| f.id))
                    .or_else(|| st.features.iter().find(|f| f.name == t).map(|f| f.id))
                    .or_else(|| st.features.iter().find(|f| f.name.eq_ignore_ascii_case(t)).map(|f| f.id))
            }
        };
        found.ok_or_else(|| {
            let names: Vec<String> = st.features.iter().map(|f| format!("{} ({})", f.name, f.id.0)).collect();
            CmdError::not_found(format!("no feature {}", show_ref(r)))
                .with_hint(if names.is_empty() { "the feature history is empty".into() } else { format!("existing features: {}", names.join(", ")) })
        })
    }

    pub fn feature(&self, id: FeatureId) -> CmdResult<&Feature> {
        self.studio()?.feature(id).ok_or_else(|| CmdError::not_found(format!("no feature {}", id.0)))
    }

    /// The last sketch feature (for commands that default to "the last sketch").
    pub fn last_sketch(&self) -> CmdResult<FeatureId> {
        let st = self.studio()?;
        st.features[..st.active_len()]
            .iter()
            .rev()
            .find(|f| matches!(f.kind, FeatureKind::Sketch(_)))
            .map(|f| f.id)
            .ok_or_else(|| CmdError::not_found("there is no sketch").with_hint("create one with create_sketch first"))
    }

    pub fn sketch_id(&self, r: Option<&FeatureRef>) -> CmdResult<FeatureId> {
        let id = match r {
            Some(r) => self.feature_id(r)?,
            None => self.last_sketch()?,
        };
        match self.feature(id)?.kind {
            FeatureKind::Sketch(_) => Ok(id),
            _ => Err(CmdError::invalid(format!("feature {} is not a sketch", id.0))),
        }
    }

    pub fn body_id(&self, r: &BodyRef) -> CmdResult<BodyId> {
        let st = self.state();
        let names = self.body_names();
        let found = match r {
            BodyRef::Id(n) => st.body(BodyId(*n)).map(|b| b.id),
            BodyRef::Name(s) => {
                let t = s.trim();
                let num = t.strip_prefix("body:").or(t.strip_prefix('B')).or(t.strip_prefix('b')).unwrap_or(t);
                num.parse::<u64>()
                    .ok()
                    .and_then(|n| st.body(BodyId(n)).map(|b| b.id))
                    .or_else(|| names.iter().find(|(_, n)| n.eq_ignore_ascii_case(t)).map(|(id, _)| *id))
            }
        };
        found.ok_or_else(|| {
            let list: Vec<String> = names.iter().map(|(id, n)| format!("{n} ({})", id.0)).collect();
            CmdError::not_found(format!("no body {r:?}"))
                .with_hint(if list.is_empty() { "there are no bodies yet".into() } else { format!("bodies: {}", list.join(", ")) })
        })
    }

    /// Explicit bodies, or every body when `None`.
    pub fn bodies_or_all(&self, r: Option<&Vec<BodyRef>>) -> CmdResult<Vec<BodyId>> {
        match r {
            Some(v) if !v.is_empty() => v.iter().map(|b| self.body_id(b)).collect(),
            _ => {
                let all: Vec<BodyId> = self.state().bodies.iter().map(|b| b.id).collect();
                if all.is_empty() {
                    return Err(CmdError::not_found("there are no bodies").with_hint("create a solid first (extrude, revolve, primitive)"));
                }
                Ok(all)
            }
        }
    }

    /// (id, display name) of every body, honouring renamed parts.
    pub fn body_names(&self) -> Vec<(BodyId, String)> {
        let props = self.studio().map(|s| s.body_props.clone()).unwrap_or_default();
        self.state()
            .bodies
            .iter()
            .map(|b| {
                let n = props.iter().find(|p| p.body == b.id).and_then(|p| p.name.clone()).unwrap_or_else(|| b.name.clone());
                (b.id, n)
            })
            .collect()
    }

    // ---- units --------------------------------------------------------------

    pub fn lu(&self) -> LengthUnit {
        self.session.doc.units.length
    }
    /// Document length → mm.
    pub fn mm(&self, v: f64) -> f64 {
        self.lu().to_internal(v)
    }
    /// mm → document length (rounded).
    pub fn len(&self, mm: f64) -> f64 {
        r6(self.lu().from_internal(mm))
    }
    pub fn area(&self, mm2: f64) -> f64 {
        let k = self.lu().to_mm();
        r6(mm2 / (k * k))
    }
    pub fn vol(&self, mm3: f64) -> f64 {
        let k = self.lu().to_mm();
        r6(mm3 / (k * k * k))
    }
    pub fn pt(&self, p: DVec3) -> Value {
        json!([self.len(p.x), self.len(p.y), self.len(p.z)])
    }
    pub fn dir(&self, d: DVec3) -> Value {
        json!([r6(d.x), r6(d.y), r6(d.z)])
    }
    pub fn p3_mm(&self, p: [f64; 3]) -> DVec3 {
        DVec3::new(self.mm(p[0]), self.mm(p[1]), self.mm(p[2]))
    }

    /// Evaluate a length quantity (mm), validating the expression now.
    pub fn eval_length(&self, q: &Qty) -> CmdResult<f64> {
        Evaluator::new(&self.session.doc).length(&Expr::new(q.expr())).map_err(expr_err)
    }
    pub fn eval_angle(&self, q: &Qty) -> CmdResult<f64> {
        Evaluator::new(&self.session.doc).angle(&Expr::new(q.expr())).map_err(expr_err)
    }
    pub fn eval_count(&self, q: &Qty) -> CmdResult<usize> {
        Evaluator::new(&self.session.doc).count(&Expr::new(q.expr())).map_err(expr_err)
    }

    // ---- adding features ---------------------------------------------------

    /// Add a feature as one undo step. If the feature fails to regenerate and
    /// `keep` is false, the step is undone and a `feature_failed` error returned.
    pub fn add_checked(&mut self, kind: FeatureKind, name: Option<String>, keep: bool) -> CmdResult<FeatureId> {
        let studio = self.studio_id()?;
        let id = self.session.add_feature(studio, kind, name).ok_or_else(|| CmdError::not_found("no part studio"))?;
        self.check_feature(id, keep, "added")?;
        Ok(id)
    }

    /// Add several features in ONE undo step; the last one is checked.
    pub fn add_many_checked(&mut self, items: Vec<(FeatureKind, Option<String>)>, keep: bool) -> CmdResult<Vec<FeatureId>> {
        let studio = self.studio_id()?;
        let ids = self.session.edit("Add features", |doc| {
            let mut ids = Vec::new();
            for (kind, name) in items {
                let id = doc.alloc_feature_id();
                let st = doc.studio_mut(studio).expect("studio");
                let name = name.unwrap_or_else(|| st.default_name(&kind));
                st.insert_at_rollback(Feature { id, name, suppressed: false, kind });
                ids.push(id);
            }
            ids
        });
        for id in &ids {
            self.check_feature(*id, keep, "added")?;
        }
        Ok(ids)
    }

    /// After an edit that created/changed feature `id`: undo if it failed.
    pub fn check_feature(&mut self, id: FeatureId, keep: bool, what: &str) -> CmdResult<()> {
        let err = self.state().errors.get(&id).cloned();
        if let Some(e) = err
            && !keep
        {
            self.session.undo();
            self.session.history.redo_clear();
            return Err(CmdError::new(ErrorCode::FeatureFailed, format!("the feature failed to regenerate and was not {what}: {e}"))
                .with_hint(failure_hint(&e)));
        }
        Ok(())
    }

    /// Short JSON summary of a feature.
    pub fn feature_summary(&self, f: &Feature) -> Value {
        let st = self.state();
        let idx = self.studio().ok().and_then(|s| s.index_of(f.id)).unwrap_or(0);
        let active = self.studio().map(|s| idx < s.active_len()).unwrap_or(true);
        let mut v = json!({"id": f.id.0, "name": f.name, "type": f.kind.type_name(), "index": idx});
        if f.suppressed {
            v["suppressed"] = json!(true);
        }
        if !active {
            v["rolled_back"] = json!(true);
        }
        if let Some(e) = st.errors.get(&f.id) {
            v["error"] = json!(e);
        }
        if let Some(w) = st.warnings.get(&f.id) {
            v["warning"] = json!(w);
        }
        v
    }
}

pub fn show_ref(r: &FeatureRef) -> String {
    match r {
        FeatureRef::Id(n) => format!("with id {n}"),
        FeatureRef::Name(s) => format!("named \"{s}\""),
    }
}

pub fn expr_err(e: impl std::fmt::Display) -> CmdError {
    CmdError::invalid(e.to_string()).with_hint("quantities are expressions like \"10 mm\", \"#width/2\", \"30 deg\"; bare numbers use the document units")
}

fn failure_hint(e: &str) -> String {
    let l = e.to_ascii_lowercase();
    if l.contains("does not touch") {
        "the tool misses every body: check the direction (\"direction\":\"reverse\"), depth or sketch position".into()
    } else if l.contains("expression") {
        "fix the expression; variables are written #name".into()
    } else if l.contains("missing reference") || l.contains("no longer exists") {
        "a referenced face/edge/region no longer exists; list_faces/list_edges/get_sketch give current ids".into()
    } else if l.contains("no profile") {
        "the sketch has no closed region; check get_sketch for open chains".into()
    } else {
        "change the parameters (smaller radius/thickness, other edges) or pass \"keep_on_error\": true to keep the failing feature".into()
    }
}
