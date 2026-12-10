//! `get_sketch` output: entities, constraints, DOF status and regions.

use crate::engine::{r6, Ctx};
use crate::protocol::{CmdError, CmdResult};
use cad_core::{DVec2, Plane};
use cad_model::feature::FeatureKind;
use cad_model::FeatureId;
use cad_sketch::{Geometry, Sketch, SketchRegion, SolveStatus};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const CHORD: f64 = 1e-3;

fn point_in_poly(p: DVec2, poly: &[DVec2]) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + n - 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

/// Regions that exactly fill a hole of another region ("islands"): a plate
/// with circles yields the plate-with-holes region plus one disc per hole.
pub fn island_regions(regions: &[SketchRegion]) -> BTreeSet<u64> {
    let mut out = BTreeSet::new();
    for r in regions {
        for q in regions {
            if q.id == r.id {
                continue;
            }
            let in_hole = q.region.holes.iter().any(|h| point_in_poly(r.sample_point, &h.polyline(CHORD)));
            if in_hole && (r.area - hole_area(q, r.sample_point)).abs() <= 1e-2 * r.area.max(1e-12) {
                out.insert(r.id);
            }
        }
    }
    out
}

fn hole_area(q: &SketchRegion, p: DVec2) -> f64 {
    q.region.holes.iter().find(|h| point_in_poly(p, &h.polyline(CHORD))).map(|h| h.signed_area(CHORD).abs()).unwrap_or(-1.0)
}

/// Region id as a string (u64 hashes exceed JSON-safe integers).
pub fn region_id_str(id: u64) -> String {
    id.to_string()
}

fn kind_name(v: &Value) -> String {
    let key = v.as_object().and_then(|o| o.keys().next().cloned()).unwrap_or_default();
    let mut s = String::new();
    for (i, ch) in key.chars().enumerate() {
        if ch.is_uppercase() && i > 0 {
            s.push('_');
        }
        s.push(ch.to_ascii_lowercase());
    }
    s
}

impl Ctx<'_> {
    fn p2(&self, p: DVec2) -> Value {
        json!([self.len(p.x), self.len(p.y)])
    }

    fn entity_json(&self, sk: &Sketch, id: u64) -> Value {
        let e = &sk.entities[&id];
        let pos = |pid: u64| self.p2(sk.point_pos(pid).unwrap_or_default());
        let mut v = match &e.geom {
            Geometry::Point { pos: p } => json!({"type": "point", "pos": self.p2(*p)}),
            Geometry::Line { p1, p2 } => json!({"type": "line", "start": pos(*p1), "end": pos(*p2), "points": [p1, p2]}),
            Geometry::Circle { center, radius } => json!({"type": "circle", "center": pos(*center), "radius": self.len(*radius), "points": [center]}),
            Geometry::Arc { center, start, end, ccw } => {
                let c = sk.point_pos(*center).unwrap_or_default();
                let (s, en) = (sk.point_pos(*start).unwrap_or_default(), sk.point_pos(*end).unwrap_or_default());
                let ang = |p: DVec2| r6((p - c).y.atan2((p - c).x).to_degrees());
                json!({"type": "arc", "center": self.p2(c), "radius": self.len((s - c).length()), "start": self.p2(s), "end": self.p2(en),
                       "start_angle": ang(s), "end_angle": ang(en), "ccw": ccw, "points": [center, start, end]})
            }
            Geometry::Ellipse { center, major, minor_radius } => {
                json!({"type": "ellipse", "center": pos(*center), "major_end": pos(*major), "minor_radius": self.len(*minor_radius)})
            }
            Geometry::Spline { points, .. } => json!({"type": "spline", "points": points.iter().map(|p| pos(*p)).collect::<Vec<_>>()}),
            Geometry::Text(t) => {
                let mut v = json!({"type": "text", "text": t.text, "anchor": pos(t.anchor), "points": [t.anchor], "height": self.len(t.height),
                       "font": t.font, "rotation": r6(t.rotation.to_degrees()), "bold": t.bold, "italic": t.italic,
                       "align": format!("{:?}", t.halign).to_lowercase(), "valign": format!("{:?}", t.valign).to_lowercase(), "spacing": self.len(t.spacing)});
                if !t.height_expr.is_empty() {
                    v["height_expr"] = json!(t.height_expr);
                }
                if let Some(l) = sk.text_layout(id) {
                    v["glyphs"] = json!(l.glyphs.len());
                    v["frame"] = json!(l.frame.iter().map(|p| self.p2(*p)).collect::<Vec<_>>());
                } else {
                    v["error"] = json!("font could not be loaded");
                }
                v
            }
        };
        v["id"] = json!(id);
        if e.construction {
            v["construction"] = json!(true);
        }
        if e.external {
            v["fixed_datum"] = json!(true);
        }
        v
    }

    fn constraint_json(&self, c: &cad_sketch::Constraint) -> Value {
        let kv = serde_json::to_value(&c.kind).unwrap_or_default();
        let mut v = json!({"id": c.id, "type": kind_name(&kv), "refs": c.kind.refs()});
        if let Some(d) = &c.dimension {
            let val = if c.kind.is_angular() { r6(d.value.to_degrees()) } else { self.len(d.value) };
            v["value"] = json!(val);
            if d.driven {
                v["driven"] = json!(true);
            } else {
                v["expr"] = json!(d.expr);
            }
        }
        v
    }

    pub fn regions_json(&self, regions: &[SketchRegion], plane: Option<&Plane>) -> Vec<Value> {
        let islands = island_regions(regions);
        regions
            .iter()
            .map(|r| {
                let mut ents: Vec<u64> = r.region.outer.segments.iter().map(|s| s.source).collect();
                ents.dedup();
                let poly = r.region.outer.polyline(CHORD);
                let (mut lo, mut hi) = (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN));
                for p in &poly {
                    lo = lo.min(*p);
                    hi = hi.max(*p);
                }
                let mut v = json!({
                    "id": region_id_str(r.id),
                    "area": self.area(r.area),
                    "sample_point": self.p2(r.sample_point),
                    "bbox": {"min": self.p2(lo), "max": self.p2(hi)},
                    "outer_entities": ents,
                    "holes": r.region.holes.len(),
                });
                if let Some(pl) = plane {
                    v["sample_point_3d"] = self.pt(pl.to_world(r.sample_point));
                }
                if islands.contains(&r.id) {
                    v["fills_hole"] = json!(true);
                }
                v
            })
            .collect()
    }

    pub fn sketch_json(&self, id: FeatureId) -> CmdResult<Value> {
        let f = self.feature(id)?;
        let FeatureKind::Sketch(def) = &f.kind else {
            return Err(CmdError::invalid(format!("feature {} is not a sketch", id.0)));
        };
        let solved = self.state().sketches.get(&id);
        let sk = solved.map(|s| &s.sketch).unwrap_or(&def.sketch);
        let regions = match solved {
            Some(s) => s.regions.clone(),
            None => cad_sketch::regions(sk),
        };
        let report = cad_sketch::analyze(sk);
        let analysis = cad_sketch::analyze_regions(sk);
        let mut status = json!({"text": report.to_string(), "dof": report.dof, "fully_constrained": report.is_fully_constrained()});
        if let SolveStatus::OverConstrained { conflicting } = &report.status {
            status["conflicting_constraints"] = json!(conflicting);
        }
        let open: Vec<&cad_sketch::ChainInfo> = analysis.chains.iter().filter(|c| !c.closed).collect();
        let mut v = json!({
            "id": id.0,
            "name": f.name,
            "plane_ref": serde_json::to_value(def.plane).unwrap_or_default(),
            "status": status,
            "entities": sk.entities.keys().map(|e| self.entity_json(sk, *e)).collect::<Vec<_>>(),
            "constraints": sk.constraints.values().map(|c| self.constraint_json(c)).collect::<Vec<_>>(),
            "regions": self.regions_json(&regions, solved.map(|s| &s.plane)),
        });
        if let Some(s) = solved {
            v["plane"] = json!({"origin": self.pt(s.plane.origin), "x_dir": self.dir(s.plane.x_dir), "y_dir": self.dir(s.plane.y_dir), "normal": self.dir(s.plane.normal)});
        } else {
            v["note"] = json!("sketch is not solved in the current model state (rolled back or failed)");
        }
        if !def.sketch.underlays.is_empty() {
            v["underlays"] = json!(def.sketch.underlays.iter().map(|u| self.underlay_json(u)).collect::<Vec<_>>());
        }
        if !open.is_empty() {
            v["open_chains"] = json!(open.iter().map(|c| &c.entities).collect::<Vec<_>>());
        }
        if let Some(e) = self.state().errors.get(&id) {
            v["error"] = json!(e);
        }
        Ok(v)
    }
}
