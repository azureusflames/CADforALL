//! Sketch commands: create_sketch, add_sketch_entities, add_sketch_constraint, get_sketch.
//!
//! Entities are drawn from simple specs (see [`spec`]); constraints refer to
//! entities by index (see [`refs`]). Every command is one undo step, and a
//! change that makes the sketch over-constrained / unsolvable is rejected.

pub mod constraints;
pub mod query;
pub mod refs;
pub mod spec;
pub mod text_spec;
pub mod underlay_cmd;

use crate::engine::Ctx;
use crate::protocol::command::{AddSketchConstraint, AddSketchEntities, CreateSketch, SketchArg};
use crate::protocol::{CmdError, CmdResult};
use cad_model::feature::{FeatureKind, SketchFeature};
use cad_model::regen::Evaluator;
use cad_model::FeatureId;
use cad_sketch::{ConstraintKind, Geometry, Sketch, SolveStatus};
use refs::Scope;
use serde_json::{json, Value};
use spec::{ConstraintSpec, Created, EntitySpec};

/// Add Coincident constraints between distinct points created at the same spot
/// (e.g. separate lines that share end points) so the solver keeps them joined.
fn auto_coincide(sk: &mut Sketch, first_new: u64) {
    let tol = 1e-7 * sk.characteristic_size().max(1.0);
    let pts: Vec<(u64, cad_core::DVec2)> = sk
        .entities
        .values()
        .filter(|e| !e.external)
        .filter_map(|e| match e.geom {
            Geometry::Point { pos } => Some((e.id, pos)),
            _ => None,
        })
        .collect();
    let curve_pts: std::collections::BTreeSet<u64> = sk.entities.values().filter(|e| !e.geom.is_point()).flat_map(|e| e.geom.point_refs()).collect();
    // Chain each group of coincident points to its first point (no redundant triangles).
    let mut root: std::collections::BTreeMap<u64, u64> = std::collections::BTreeMap::new();
    for (i, (a, pa)) in pts.iter().enumerate() {
        if !curve_pts.contains(a) || root.contains_key(a) {
            continue;
        }
        for (b, pb) in &pts[i + 1..] {
            if (*a < first_new && *b < first_new) || (pa - pb).length() > tol || !curve_pts.contains(b) || root.contains_key(b) {
                continue;
            }
            root.insert(*b, *a);
            let already = sk.constraints.values().any(|c| matches!(c.kind, ConstraintKind::Coincident { a: x, b: y } if (x == *a && y == *b) || (x == *b && y == *a)));
            if !already {
                sk.add_constraint(ConstraintKind::Coincident { a: *a, b: *b });
            }
        }
    }
}

fn created_json(c: &[Created]) -> Vec<Value> {
    c.iter()
        .enumerate()
        .map(|(i, x)| {
            let parts: serde_json::Map<String, Value> = x.parts.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
            json!({"index": i, "kind": x.kind, "id": x.main, "curves": x.curves, "parts": parts})
        })
        .collect()
}

impl Ctx<'_> {
    /// Draw entities, add constraints, solve; error if the result does not solve.
    fn edit_sketch(&self, sk: &mut Sketch, entities: &[EntitySpec], cons: &[ConstraintSpec], ints_are_indices: bool) -> CmdResult<(Vec<Created>, Vec<u64>)> {
        let k = self.lu().to_mm();
        let first_new = sk.next_id;
        let mut created = Vec::new();
        for (i, e) in entities.iter().enumerate() {
            let c = e.build(sk, k).map_err(|err| CmdError { message: format!("entity {i}: {}", err.message), ..err })?;
            created.push(c);
        }
        auto_coincide(sk, first_new);
        let eval = Evaluator::new(&self.session.doc);
        let scope = Scope { created: &created, ints_are_indices };
        let cids = constraints::apply(sk, cons, &scope, &eval)?;
        eval.apply_sketch_dimensions(sk).map_err(crate::engine::ctx_expr_err)?;
        let report = cad_sketch::solve(sk);
        match &report.status {
            SolveStatus::OverConstrained { conflicting } => {
                return Err(CmdError::invalid(format!("the sketch would be over-constrained (conflicting constraint ids: {conflicting:?})"))
                    .with_hint("remove redundant constraints/dimensions; nothing was changed"));
            }
            SolveStatus::Failed => {
                return Err(CmdError::invalid("the sketch constraints cannot be solved")
                    .with_hint("check dimension values (e.g. impossible distances); nothing was changed"));
            }
            _ => {}
        }
        Ok((created, cids))
    }

    fn sketch_result(&self, id: FeatureId, created: &[Created], cids: &[u64]) -> CmdResult<Value> {
        let full = self.sketch_json(id)?;
        let mut out = json!({
            "sketch": id.0,
            "name": full["name"],
            "plane": full.get("plane").cloned().unwrap_or(Value::Null),
            "entities": created_json(created),
            "constraints": cids,
            "status": full["status"],
            "regions": full["regions"],
        });
        if let Some(o) = full.get("open_chains") {
            out["open_chains"] = o.clone();
        }
        Ok(out)
    }

    pub fn create_sketch(&mut self, a: CreateSketch) -> CmdResult<Value> {
        let plane = self.plane_spec(a.plane.as_ref())?;
        let mut sk = Sketch::default();
        let (created, cids) = self.edit_sketch(&mut sk, &a.entities, &a.constraints, true)?;
        let id = match plane {
            crate::features::refs::PlaneOut::Ref(p) => self.add_checked(FeatureKind::Sketch(SketchFeature { plane: p, sketch: sk }), a.name, false)?,
            crate::features::refs::PlaneOut::NewPlane(pf) => {
                let pid = FeatureId(self.session.doc.next_id);
                let skf = FeatureKind::Sketch(SketchFeature { plane: cad_model::PlaneRef::Feature(pid), sketch: sk });
                let ids = self.add_many_checked(vec![(FeatureKind::Plane(pf), None), (skf, a.name)], false)?;
                ids[1]
            }
        };
        self.sketch_result(id, &created, &cids)
    }

    fn sketch_def(&self, id: FeatureId) -> CmdResult<SketchFeature> {
        match &self.feature(id)?.kind {
            FeatureKind::Sketch(s) => Ok(s.clone()),
            _ => Err(CmdError::invalid(format!("feature {} is not a sketch", id.0))),
        }
    }

    fn commit_sketch(&mut self, id: FeatureId, def: SketchFeature) -> CmdResult<()> {
        let studio = self.studio_id()?;
        let had_error = self.state().errors.contains_key(&id);
        self.session.update_feature(studio, id, FeatureKind::Sketch(def));
        if !had_error {
            self.check_feature(id, false, "changed")?;
        }
        Ok(())
    }

    pub fn add_sketch_entities(&mut self, a: AddSketchEntities) -> CmdResult<Value> {
        let id = self.sketch_id(Some(&a.sketch))?;
        let mut def = self.sketch_def(id)?;
        let (created, cids) = self.edit_sketch(&mut def.sketch, &a.entities, &a.constraints, true)?;
        self.commit_sketch(id, def)?;
        self.sketch_result(id, &created, &cids)
    }

    pub fn add_sketch_constraint(&mut self, a: AddSketchConstraint) -> CmdResult<Value> {
        let id = self.sketch_id(Some(&a.sketch))?;
        let mut def = self.sketch_def(id)?;
        let (_, cids) = self.edit_sketch(&mut def.sketch, &[], &a.constraints, false)?;
        self.commit_sketch(id, def)?;
        self.sketch_result(id, &[], &cids)
    }

    pub fn get_sketch(&mut self, a: SketchArg) -> CmdResult<Value> {
        let id = self.sketch_id(a.sketch.as_ref())?;
        self.sketch_json(id)
    }
}
