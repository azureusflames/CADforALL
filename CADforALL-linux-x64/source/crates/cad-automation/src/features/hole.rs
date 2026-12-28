//! `hole`: Hole feature from friendly parameters (face + points or a
//! sketch, type, size "M6", fit, depth / through).

use super::parse_thread_mode;
use crate::engine::Ctx;
use crate::protocol::args::Qty;
use crate::protocol::command::Hole;
use crate::protocol::{CmdError, CmdResult};
use cad_core::{DVec2, DVec3};
use cad_mech::hole::{FitClass, HolePurpose, HoleType, ScrewHead};
use cad_model::feature::{FeatureKind, HoleEnd, HoleFeature, HoleLocation, ThreadMode, ThreadStandard};
use cad_model::regen::features::hole::{face_point_coords, hole_dims};
use cad_model::regen::Evaluator;
use cad_model::{Expr, FeatureId, SketchEntityRef};
use cad_sketch::Geometry;
use serde_json::{json, Value};

fn kw<T>(v: Option<&str>, parse: fn(&str) -> Option<T>, what: &str, hint: &str) -> CmdResult<Option<T>> {
    match v {
        None => Ok(None),
        Some(s) => parse(s).map(Some).ok_or_else(|| CmdError::bad(format!("unknown {what} \"{s}\"")).with_hint(hint.to_string())),
    }
}

impl Ctx<'_> {
    /// Standalone points of a sketch, else the centres of its circles / arcs.
    fn sketch_hole_points(&self, sketch: FeatureId) -> CmdResult<Vec<HoleLocation>> {
        let sk = self.state().sketches.get(&sketch).ok_or_else(|| CmdError::invalid("the sketch did not solve"))?;
        let used: std::collections::HashSet<u64> = sk.sketch.entities.values().flat_map(|e| e.geom.point_refs()).collect();
        let loc = |entity| HoleLocation::SketchPoint(SketchEntityRef { sketch, entity });
        let mut pts: Vec<HoleLocation> =
            sk.sketch.entities.values().filter(|e| matches!(e.geom, Geometry::Point { .. }) && !used.contains(&e.id) && !e.construction).map(|e| loc(e.id)).collect();
        if pts.is_empty() {
            pts = sk.sketch.entities.values().filter(|e| matches!(e.geom, Geometry::Circle { .. } | Geometry::Arc { .. }) && !e.construction).map(|e| loc(e.id)).collect();
        }
        if pts.is_empty() {
            return Err(CmdError::invalid("the sketch has no points or circles").with_hint("add point entities where the holes go"));
        }
        Ok(pts)
    }

    fn hole_locations(&self, a: &Hole) -> CmdResult<Vec<HoleLocation>> {
        let mut out = Vec::new();
        if let Some(sel) = &a.face {
            let face = self.select_one_face(sel)?;
            let pts = match &a.points {
                Some(p) if !p.is_empty() => p.clone(),
                _ => {
                    let body = self.state().body(face.body).ok_or_else(|| CmdError::not_found("face body not found"))?;
                    let c = cad_kernel::face_info(&body.solid, face.tag).ok_or_else(|| CmdError::not_found("face not found"))?.centroid;
                    vec![vec![self.len(c.x), self.len(c.y), self.len(c.z)]]
                }
            };
            for p in pts {
                let local = match p.as_slice() {
                    [x, y] => DVec2::new(self.mm(*x), self.mm(*y)),
                    [x, y, z] => face_point_coords(self.state(), &face, DVec3::new(self.mm(*x), self.mm(*y), self.mm(*z))).map_err(|e| CmdError::invalid(e.to_string()))?,
                    _ => return Err(CmdError::bad("each point must be [x, y] (face frame) or [x, y, z] (world)")),
                };
                out.push(HoleLocation::FacePoint {
                    face,
                    x: Expr::new(format!("{} mm", r6(local.x))),
                    y: Expr::new(format!("{} mm", r6(local.y))),
                });
            }
        } else if a.points.is_some() {
            return Err(CmdError::bad("`points` need a `face`").with_hint("e.g. \"face\": \"top\""));
        }
        if let Some(s) = &a.sketch {
            out.extend(self.sketch_hole_points(self.sketch_id(Some(s))?)?);
        }
        if out.is_empty() {
            return Err(CmdError::bad("give hole locations").with_hint("\"face\": \"top\" with \"points\": [[x, y], ...], or \"sketch\": <sketch with points>"));
        }
        Ok(out)
    }

    pub fn hole(&mut self, a: Hole) -> CmdResult<Value> {
        let mut h = HoleFeature { locations: self.hole_locations(&a)?, ..HoleFeature::default() };
        if let Some(t) = kw(a.hole_type.as_deref(), HoleType::from_keyword, "type", "simple, counterbore, countersink or counterdrill")? {
            h.hole_type = t;
        }
        if let Some(p) = kw(a.purpose.as_deref(), HolePurpose::from_keyword, "purpose", "clearance, tapped or custom")? {
            h.purpose = p;
        }
        if a.tapped {
            h.purpose = HolePurpose::Tapped;
        }
        if a.diameter.is_some() && a.purpose.is_none() && !a.tapped && a.size.is_none() {
            h.purpose = HolePurpose::Custom;
        }
        if let Some(s) = kw(a.standard.as_deref(), ThreadStandard::from_keyword, "standard", "metric, metric_fine, unc or unf")? {
            h.standard = s;
        }
        if let Some(s) = &a.size {
            h.size = s.trim().to_string();
            if a.standard.is_none() && (h.size.contains('/') || h.size.starts_with('#')) {
                h.standard = ThreadStandard::Unc;
            }
        }
        if let Some(f) = kw(a.fit.as_deref(), FitClass::from_keyword, "fit", "close, normal or loose")? {
            h.fit = f;
        }
        h.head = kw(a.head.as_deref(), ScrewHead::from_keyword, "head", "socket_head, button_head, cheese_head or countersunk")?
            .unwrap_or(if h.hole_type == HoleType::Countersink { ScrewHead::Countersunk } else { ScrewHead::SocketHead });
        h.diameter = Qty::opt_expr(&a.diameter);
        h.cbore_diameter = Qty::opt_expr(&a.cbore_diameter);
        h.cbore_depth = Qty::opt_expr(&a.cbore_depth);
        h.csink_diameter = Qty::opt_expr(&a.csink_diameter);
        h.csink_angle = Qty::opt_expr(&a.csink_angle);
        h.cdrill_diameter = Qty::opt_expr(&a.cdrill_diameter);
        h.cdrill_depth = Qty::opt_expr(&a.cdrill_depth);
        h.cdrill_angle = Qty::opt_expr(&a.cdrill_angle);
        h.end = match a.end.as_deref().map(|s| s.trim().to_ascii_lowercase().replace([' ', '-'], "_")) {
            None if a.depth.is_some() => HoleEnd::Blind,
            None => HoleEnd::ThroughAll,
            Some(s) => match s.as_str() {
                "through" | "through_all" | "thru" => HoleEnd::ThroughAll,
                "blind" | "depth" => HoleEnd::Blind,
                "up_to_next" | "next" => HoleEnd::UpToNext,
                _ => return Err(CmdError::bad(format!("unknown end \"{s}\"")).with_hint("through, blind or up_to_next")),
            },
        };
        if let Some(d) = &a.depth {
            h.depth = d.to_expr();
        }
        h.flat_bottom = a.flat_bottom;
        if let Some(t) = &a.tip_angle {
            h.tip_angle = t.to_expr();
        }
        h.tap_depth = Qty::opt_expr(&a.tap_depth);
        h.thread_mode = parse_thread_mode(a.thread.as_deref(), ThreadMode::Cosmetic, "thread")?;
        h.flip = a.flip;
        if let Some(t) = &a.targets {
            h.targets = t.iter().map(|b| self.body_id(b)).collect::<CmdResult<_>>()?;
        }
        let dims = hole_dims(&Evaluator::new(&self.session.doc), &h).map_err(|e| CmdError::invalid(e.to_string()).with_hint("check size / standard / overrides"))?;
        let count = h.locations.len();
        let id = self.add_checked(FeatureKind::Hole(Box::new(h)), a.name, a.keep_on_error)?;
        let mut v = self.feature_result(id)?;
        let callout = self.state().holes.iter().rev().find(|r| r.feature == id).map(|r| r.callout(true)).unwrap_or_default();
        v["hole"] = json!({
            "count": count,
            "diameter": self.len(dims.diameter),
            "cbore_diameter": dims.cbore.map(|c| self.len(c.diameter)),
            "cbore_depth": dims.cbore.map(|c| self.len(c.depth)),
            "csink_diameter": dims.csink.map(|c| self.len(c.diameter)),
            "csink_angle_deg": dims.csink.map(|c| r6(c.angle.to_degrees())),
            "thread": dims.thread.as_ref().filter(|_| dims.purpose == HolePurpose::Tapped).map(|t| t.name.clone()),
            "callout": callout,
        });
        Ok(v)
    }
}

fn r6(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

#[cfg(test)]
mod tests {
    use crate::Engine;
    use cad_model::Session;

    #[test]
    fn inch_hole_face_points_and_negative_pattern_axes_work() {
        let mut e = Engine::new();
        let mut s = Session::default();
        let cmds = [
            r#"{"cmd": "set_units", "length": "in", "angle": "deg"}"#,
            r#"{"cmd": "primitive", "shape": "box", "size": [4.0, 4.0, 1.0]}"#,
            r#"{"cmd": "hole", "face": "top", "points": [[1.0, 0.0]], "diameter": 0.5, "end": "through"}"#,
            r#"{"cmd": "primitive", "shape": "box", "size": [0.5, 0.5, 0.5], "position": [0.0, 0.0, 2.0], "op": "new"}"#,
            r#"{"cmd": "pattern", "type": "linear", "bodies": ["Part 2"], "direction": "-X", "count": 2, "spacing": 1.0}"#,
        ];
        let res: Vec<serde_json::Value> = cmds.iter().map(|c| e.execute_str(&mut s, c)).collect();
        assert!(res.iter().all(|r| r["ok"].as_bool() == Some(true)), "{res:?}");
        // Plate is 4x4x1 in (101.6 x 101.6 x 25.4 mm); 0.5 in hole removes pi * 0.25^2 * 1 = 0.19635 in^3 -> ~15.80365 in^3.
        let hole_vol = res[2]["result"]["bodies"][0]["volume"].as_f64().unwrap();
        assert!((hole_vol - (16.0 - std::f64::consts::PI * 0.25 * 0.25)).abs() < 0.02, "hole_vol={hole_vol}");
        // Pattern along -X creates copy centered at x = -1 in (`bbox.min[0] == -1.25`).
        let pat_bodies = res[4]["result"]["bodies"].as_array().unwrap();
        assert!(pat_bodies.iter().any(|b| (b["bbox"]["min"][0].as_f64().unwrap() + 1.25).abs() < 1e-4), "{pat_bodies:?}");
    }
}
