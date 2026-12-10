//! `list_standard_parts`, `insert_standard_part`, `fit`.

use super::refs::PlaneOut;
use crate::engine::Ctx;
use crate::protocol::args::Qty;
use crate::protocol::command::{Fit, InsertStandardPart, ListStandardParts};
use crate::protocol::{CmdError, CmdResult};
use cad_model::feature::{FeatureKind, FitFeature, FitPreset, FitSide, OpKind, PartKind, StandardPartFeature, ThreadDisplay};
use cad_model::regen::features::fit::fit_removals;
use cad_model::regen::Evaluator;
use cad_model::{Expr, FaceRef};
use cad_parts::{Category, PartSpec};
use serde_json::{json, Value};

fn ex(q: &Qty) -> Expr {
    Expr::new(q.expr())
}

fn part_kind(s: &str) -> CmdResult<PartKind> {
    PartKind::from_keyword(s).ok_or_else(|| {
        let all: Vec<&str> = PartKind::ALL.iter().map(|k| k.keyword()).collect();
        CmdError::invalid(format!("unknown standard part \"{s}\"")).with_hint(format!("one of: {} (or a standard number like \"ISO 4762\")", all.join(", ")))
    })
}

fn check_size(k: PartKind, size: &str) -> CmdResult<String> {
    k.sizes()
        .into_iter()
        .find(|s| s.eq_ignore_ascii_case(size.trim()))
        .map(str::to_string)
        .ok_or_else(|| CmdError::invalid(format!("unknown size \"{size}\" for {}", k.keyword())).with_hint(format!("sizes: {}", k.sizes().join(", "))))
}

impl Ctx<'_> {
    pub fn list_standard_parts(&mut self, a: ListStandardParts) -> CmdResult<Value> {
        let Some(p) = &a.part else {
            let cats: Vec<Value> = Category::ALL
                .iter()
                .map(|c| {
                    let parts: Vec<Value> = c.parts().iter().map(|k| json!({"part": k.keyword(), "label": k.label(), "sizes": k.sizes(), "has_length": k.has_length()})).collect();
                    json!({"category": c.label(), "parts": parts})
                })
                .collect();
            return Ok(json!({"categories": cats}));
        };
        let k = part_kind(p)?;
        let Some(size) = &a.size else {
            return Ok(json!({"part": k.keyword(), "label": k.label(), "sizes": k.sizes(), "default_size": k.default_size(), "has_length": k.has_length(), "has_thread": k.has_thread()}));
        };
        let size = check_size(k, size)?;
        let mut spec = PartSpec::new(k);
        spec.size = size.clone();
        spec.length = k.default_length(&size).unwrap_or(0.0);
        let info: Vec<Value> = cad_parts::part_info(&spec)
            .map_err(|e| CmdError::invalid(e.to_string()))?
            .into_iter()
            .map(|l| json!({"label": l.label, "value": l.mm.map(|v| self.len(v)), "text": l.text}))
            .collect();
        let lengths: Vec<Value> = k.lengths(&size).iter().map(|o| json!({"value": self.len(o.mm), "label": o.label})).collect();
        Ok(json!({"part": k.keyword(), "size": size, "lengths": lengths, "default_length": spec.length, "dimensions": info}))
    }

    fn standard_part_feature(&self, a: &InsertStandardPart) -> CmdResult<StandardPartFeature> {
        let k = part_kind(&a.part)?;
        let mut f = StandardPartFeature::of(k);
        if let Some(s) = &a.size {
            f.size = check_size(k, s)?;
            if k.has_length() {
                f.length = Expr::new(format!("{} mm", k.default_length(&f.size).unwrap_or(10.0)));
            }
        }
        if let Some(l) = &a.length {
            if !k.has_length() {
                return Err(CmdError::invalid(format!("{} has no length", k.keyword())));
            }
            self.eval_length(l)?;
            f.length = ex(l);
        }
        f.thread = match a.thread.as_deref().map(|s| s.trim().to_ascii_lowercase()) {
            None => ThreadDisplay::Cosmetic,
            Some(s) if s == "cosmetic" => ThreadDisplay::Cosmetic,
            Some(s) if s == "modeled" || s == "modelled" => ThreadDisplay::Modeled,
            Some(s) => return Err(CmdError::bad(format!("unknown thread \"{s}\"")).with_hint("cosmetic or modeled")),
        };
        f.detailed = a.detailed;
        Ok(f)
    }

    pub fn insert_standard_part(&mut self, a: InsertStandardPart) -> CmdResult<Value> {
        let mut f = self.standard_part_feature(&a)?;
        if let Some(asm) = &a.assembly {
            let aid = self.assembly_id(asm)?;
            let at = a.at.map(|p| self.p3_mm(p)).unwrap_or_default();
            let r = cad_model::parts::insert_into_assembly(self.session, aid, &f, cad_core::DMat4::from_translation(at)).map_err(CmdError::invalid)?;
            return Ok(json!({
                "assembly": aid.0, "instance": r.instance.0, "connector": r.connector.0,
                "part_studio": r.studio.0, "feature": r.feature.0,
                "note": "connector: origin on the part axis at the head underside / seating face, z along the axis out of that face; fasten it to a hole edge connector without flip"
            }));
        }
        if let Some(h) = &a.hole {
            f.hole = Some(self.select_one_face(h)?);
        } else {
            f.plane = match self.plane_spec(a.plane.as_ref())? {
                PlaneOut::Ref(p) => p,
                PlaneOut::NewPlane(_) => return Err(CmdError::bad("use \"offset\" with Top/Front/Right or a face; offset planes are not supported here")),
            };
        }
        if let Some([x, y]) = &a.position {
            f.position = [ex(x), ex(y)];
        }
        if let Some(q) = &a.offset {
            f.offset = ex(q);
        }
        if let Some(q) = &a.rotation {
            f.rotation = ex(q);
        }
        f.flip = a.flip;
        f.op = self.body_op(a.op.as_deref(), a.targets.as_ref(), OpKind::New)?;
        let spec = cad_model::regen::features::standard_part::part_spec(&Evaluator::new(&self.session.doc), &f).map_err(|e| CmdError::invalid(e.to_string()))?;
        let name = a.name.clone().or_else(|| Some(spec.designation()));
        let id = self.add_checked(FeatureKind::StandardPart(f), name, a.keep_on_error)?;
        let mut v = self.feature_result(id)?;
        v["part"] = json!({"designation": spec.designation(), "size": spec.size, "length": self.len(spec.length)});
        Ok(v)
    }

    fn assembly_id(&self, v: &Value) -> CmdResult<cad_model::ItemId> {
        let doc = &self.session.doc;
        let found = match v {
            Value::Number(n) => doc.assemblies.iter().find(|a| Some(a.id.0) == n.as_u64()),
            Value::String(s) => doc.assemblies.iter().find(|a| a.name.eq_ignore_ascii_case(s.trim())),
            _ => None,
        };
        found.map(|a| a.id).ok_or_else(|| {
            let names: Vec<&str> = doc.assemblies.iter().map(|a| a.name.as_str()).collect();
            CmdError::not_found(format!("no assembly {v}")).with_hint(format!("assemblies: {names:?}"))
        })
    }

    pub fn fit(&mut self, a: Fit) -> CmdResult<Value> {
        let faces = |s: &Self, v: &Option<Value>| -> CmdResult<Vec<FaceRef>> { v.as_ref().map(|v| s.select_faces(v)).transpose().map(Option::unwrap_or_default) };
        let mut f = FitFeature { hole_faces: faces(self, &a.hole)?, shaft_faces: faces(self, &a.shaft)?, ..FitFeature::default() };
        if f.hole_faces.is_empty() && f.shaft_faces.is_empty() {
            return Err(CmdError::bad("give \"hole\" and/or \"shaft\" face selectors"));
        }
        if let Some(p) = &a.preset {
            f.preset = FitPreset::from_keyword(p).ok_or_else(|| {
                CmdError::invalid(format!("unknown fit preset \"{p}\"")).with_hint("press, tight, snug, sliding, loose, custom, H7/g6, H7/h6, H7/p6, H11/c11")
            })?;
        }
        f.gap = match &a.gap {
            Some(q) => {
                self.eval_length(q)?;
                if !f.preset.is_iso() && f.preset != FitPreset::Custom && a.preset.is_none() {
                    f.preset = FitPreset::Custom;
                }
                ex(q)
            }
            None => Expr::new(format!("{} mm", f.preset.default_gap().unwrap_or(0.0))),
        };
        if let Some(s) = &a.side {
            f.side = FitSide::from_keyword(s).ok_or_else(|| CmdError::bad(format!("unknown side \"{s}\"")).with_hint("hole, shaft or split"))?;
        }
        let (rh, rs) = fit_removals(&Evaluator::new(&self.session.doc), self.state(), &f).map_err(|e| CmdError::invalid(e.to_string()))?;
        let id = self.add_checked(FeatureKind::Fit(f.clone()), a.name, a.keep_on_error)?;
        let mut v = self.feature_result(id)?;
        v["fit"] = json!({
            "preset": f.preset.keyword(), "side": f.side.keyword(),
            "hole_removal": self.len(rh), "shaft_removal": self.len(rs),
            "note": "removal = material removed along the face normal per side (cylinders: radius change); negative adds material"
        });
        Ok(v)
    }
}
