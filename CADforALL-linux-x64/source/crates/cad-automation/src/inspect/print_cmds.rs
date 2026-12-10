//! `print_check`, `suggest_orientation`, `split_for_bed`.

use super::params::{PrintCheck, SplitForBed, SuggestOrientation};
use super::settings::{common, Common};
use crate::engine::{r6, Ctx};
use crate::protocol::{CmdError, CmdResult};
use crate::select::ids::face_id;
use cad_inspect::print::report::analyze;
use cad_inspect::print::PrintSettings;
use cad_kernel::Solid;
use cad_mesh::Mesh;
use cad_model::feature::DowelDef;
use cad_model::{BodyId, Expr};
use serde_json::{json, Value};
use std::sync::Arc;

impl Ctx<'_> {
    fn print_bodies(&self, c: &Common) -> CmdResult<Vec<(BodyId, String, Arc<Solid>)>> {
        let ids = self.bodies_or_all(c.bodies)?;
        let names = self.body_names();
        Ok(ids
            .into_iter()
            .filter_map(|id| {
                let b = self.state().body(id)?;
                let n = names.iter().find(|x| x.0 == id).map(|x| x.1.clone()).unwrap_or_default();
                Some((id, n, b.solid.clone()))
            })
            .collect())
    }

    fn face_ids(&self, id: BodyId, s: &Solid, faces: &[usize]) -> Vec<String> {
        faces.iter().filter_map(|f| s.faces.get(*f)).map(|f| face_id(id, f.tag)).collect()
    }

    pub fn print_check(&mut self, a: PrintCheck) -> CmdResult<Value> {
        let c = common!(a);
        let s = self.print_settings(&c)?;
        let mut out = Vec::new();
        let mut warn_total = 0;
        for (id, name, solid) in self.print_bodies(&c)? {
            let r = analyze(&solid, &s);
            let sm = &r.summary;
            let warnings = r.warnings(&s);
            warn_total += warnings.len();
            let small: Vec<Value> = r
                .small_features
                .iter()
                .map(|f| json!({"face": face_id(id, f.tag), "kind": f.kind, "diameter": self.len(f.diameter)}))
                .collect();
            out.push(json!({
                "body": id.0,
                "name": name,
                "volume": self.vol(sm.volume),
                "area": self.area(sm.area),
                "filament_m": r6(sm.filament_m),
                "filament_g": r6(sm.filament_g),
                "size": [self.len(sm.size[0]), self.len(sm.size[1]), self.len(sm.size[2])],
                "fits_bed": sm.fits_bed,
                "watertight": sm.watertight,
                "manifold": sm.manifold,
                "open_edges": sm.open_edges,
                "shells": sm.shells,
                "overhang": {
                    "support_area": self.area(r.overhang.support_area),
                    "overhang_area": self.area(r.overhang.overhang_area),
                    "flat_underside_area": self.area(r.overhang.flat_area),
                    "bed_contact_area": self.area(r.overhang.bed_area),
                    "faces": self.face_ids(id, &solid, &r.overhang_faces),
                },
                "thickness": {
                    "min": r.thickness.min_thickness.map(|t| self.len(t)),
                    "thin_area": self.area(r.thickness.thin_area),
                    "faces": self.face_ids(id, &solid, &r.thin_faces),
                },
                "small_features": small,
                "warnings": warnings,
            }));
        }
        Ok(json!({
            "settings": self.settings_json(&s),
            "bodies": out,
            "printable": warn_total == 0,
            "note": "overhang faces need support for the given build direction; thickness faces have walls thinner than min_wall (inward ray casting). Draw them with render_view {\"overlay\": \"overhang\"|\"thickness\"}.",
        }))
    }

    fn settings_json(&self, s: &PrintSettings) -> Value {
        json!({
            "build_direction": self.dir(s.up()),
            "overhang_angle": s.overhang_angle_deg,
            "min_wall": self.len(s.min_wall),
            "min_hole": self.len(s.min_hole),
            "min_pin": self.len(s.min_pin),
            "bed": [self.len(s.bed[0]), self.len(s.bed[1]), self.len(s.bed[2])],
            "density": s.density,
            "filament_diameter": s.filament_diameter,
        })
    }

    pub fn suggest_orientation(&mut self, a: SuggestOrientation) -> CmdResult<Value> {
        let c = common!(a);
        let s = self.print_settings(&c)?;
        let bodies = self.print_bodies(&c)?;
        let mut mesh = Mesh::default();
        for b in &bodies {
            mesh.append(&b.2.mesh);
        }
        let ranked = cad_inspect::print::orient::rank_orientations(&mesh, &s);
        let single = (bodies.len() == 1).then(|| (bodies[0].0, bodies[0].2.clone()));
        let cands: Vec<Value> = ranked
            .iter()
            .take(3)
            .enumerate()
            .map(|(i, cnd)| {
                let (ax, ay) = cad_inspect::print::frame::rotation_to_z(cnd.up);
                let face = cnd.face_id.zip(single.as_ref()).and_then(|(f, (id, s))| s.faces.get(f as usize).map(|x| face_id(*id, x.tag)));
                json!({
                    "rank": i + 1,
                    "build_direction": self.dir(cnd.up),
                    "label": cnd.label,
                    "face_down": face,
                    "support_area": self.area(cnd.support_area),
                    "height": self.len(cnd.height),
                    "bed_contact_area": self.area(cnd.bed_area),
                    "fits_bed": cnd.fits_bed,
                    "score": r6(cnd.score),
                    "rotation": {"about_x_deg": r6(ax.to_degrees()), "about_y_deg": r6(ay.to_degrees())},
                })
            })
            .collect();
        let mut v = json!({"candidates": cands, "note": "lower score is better: support footprint, height and bed contact are weighed; apply with {\"apply\": 1}"});
        if let Some(k) = a.apply {
            let cnd = ranked.get(k.wrapping_sub(1)).ok_or_else(|| CmdError::invalid(format!("apply must be 1..{}", ranked.len().min(3))))?;
            if a.rotate.unwrap_or(true) {
                let refs: Vec<(BodyId, &Solid)> = bodies.iter().map(|b| (b.0, b.2.as_ref())).collect();
                let feats = cad_model::print_ops::orient_features(&refs, cnd.up).into_iter().map(|(k, n)| (k, Some(n))).collect();
                let ids = self.add_many_checked(feats, false)?;
                v["applied"] = json!({"features": ids.iter().map(|f| f.0).collect::<Vec<_>>(), "build_direction": [0.0, 0.0, 1.0]});
            } else {
                v["applied"] = json!({"features": [], "build_direction": self.dir(cnd.up)});
            }
        }
        Ok(v)
    }

    fn dowel_def(&self, v: &Value) -> CmdResult<Option<DowelDef>> {
        match v {
            Value::Bool(false) | Value::Null => Ok(None),
            Value::Bool(true) => Ok(Some(DowelDef::default())),
            Value::Object(o) => {
                let mut d = DowelDef::default();
                for (k, val) in o {
                    let q = || -> CmdResult<Expr> {
                        let q: crate::protocol::args::Qty = serde_json::from_value(val.clone()).map_err(|e| CmdError::bad(e.to_string()))?;
                        self.eval_length(&q)?;
                        Ok(Expr::new(q.expr()))
                    };
                    match k.as_str() {
                        "diameter" => d.diameter = q()?,
                        "length" => d.length = q()?,
                        "clearance" => d.clearance = q()?,
                        "per_island" => d.per_island = val.as_u64().unwrap_or(2) as u32,
                        "pins" => d.pins = val.as_bool().unwrap_or(true),
                        _ => return Err(CmdError::bad(format!("unknown dowels field \"{k}\"")).with_hint("diameter, length, clearance, per_island, pins")),
                    }
                }
                Ok(Some(d))
            }
            _ => Err(CmdError::bad("dowels must be true/false or an object")),
        }
    }

    pub fn split_for_bed(&mut self, a: SplitForBed) -> CmdResult<Value> {
        let c = common!(a);
        let s = self.print_settings(&c)?;
        let bodies = self.print_bodies(&c)?;
        let mut mesh = Mesh::default();
        for b in &bodies {
            mesh.append(&b.2.mesh);
        }
        let plan = cad_inspect::print::bed::plan_split(&mesh, s.up(), s.bed, s.bed_margin);
        let cuts: Vec<Value> = plan.planes.iter().map(|p| json!({"normal": self.dir(p.normal), "offset": self.len(p.offset), "section_area": self.area(p.section_area)})).collect();
        let mut v = json!({
            "fits": plan.fits,
            "size": [self.len(plan.size[0]), self.len(plan.size[1]), self.len(plan.size[2])],
            "pieces": plan.pieces,
            "cuts": cuts,
        });
        if plan.fits || !a.apply.unwrap_or(true) {
            return Ok(v);
        }
        let dowels = self.dowel_def(a.dowels.as_ref().unwrap_or(&Value::Null))?;
        let kind = cad_model::print_ops::split_feature(bodies.iter().map(|b| b.0).collect(), &plan.planes, dowels);
        let id = self.add_checked(kind, None, false)?;
        let parts: Vec<Value> = self
            .state()
            .bodies
            .iter()
            .filter(|b| b.last_feature == id)
            .map(|b| {
                let ok = cad_inspect::print::orient::fits_bed(&b.solid.mesh, s.up(), s.bed, s.bed_margin);
                json!({"body": b.id.0, "name": b.name, "fits_bed": ok, "volume": self.vol(b.solid.volume())})
            })
            .collect();
        v["feature"] = json!(id.0);
        v["parts"] = json!(parts);
        Ok(v)
    }
}
