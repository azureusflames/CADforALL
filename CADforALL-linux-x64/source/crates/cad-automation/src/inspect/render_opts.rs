//! `render_view` options: `section` (clip + caps + hatch) and `overlay`
//! (print-check colours), applied to the CPU render scene.

use crate::engine::Ctx;
use crate::protocol::args::Qty;
use crate::protocol::{CmdError, CmdResult};
use crate::render::raster::Rgb;
use crate::render::Scene;
use crate::select::dir::{parse_dir, parse_point};
use cad_core::DVec3;
use cad_inspect::print::report::{analyze, overlay_colors, OverlayKind};
use cad_inspect::section::{body_caps, clip_polyline, clip_triangle, hatch_lines, ClipPlane, SectionMode, SectionSpec};
use serde_json::Value;

const CAP: Rgb = [205, 125, 75];
const HATCH: Rgb = [95, 50, 25];

const SECTION_HINT: &str = "section: \"Front\"|\"Top\"|\"Right\", {\"plane\": name | {\"face\": selector}, \"normal\": [x,y,z], \"origin\": [x,y,z], \"offset\": Q, \"flip\": bool}, or {\"planes\": [...up to 3], \"mode\": \"keep_inside\"|\"cut_corner\"}";

impl Ctx<'_> {
    fn section_plane(&self, v: &Value) -> CmdResult<ClipPlane> {
        let named = |s: &str| -> CmdResult<(DVec3, DVec3)> {
            match s.to_ascii_lowercase().as_str() {
                "front" => Ok((DVec3::ZERO, -DVec3::Y)),
                "top" => Ok((DVec3::ZERO, DVec3::Z)),
                "right" => Ok((DVec3::ZERO, DVec3::X)),
                _ => Err(CmdError::bad(format!("unknown section plane \"{s}\"")).with_hint(SECTION_HINT)),
            }
        };
        let (mut origin, mut normal, mut offset, mut flip) = (DVec3::ZERO, -DVec3::Y, 0.0, false);
        match v {
            Value::String(s) => (origin, normal) = named(s)?,
            Value::Object(o) => {
                for (k, val) in o {
                    match k.as_str() {
                        "plane" => match val {
                            Value::String(s) => (origin, normal) = named(s)?,
                            Value::Object(p) if p.contains_key("face") => {
                                let f = self.select_one_face(&p["face"])?;
                                let b = self.state().body(f.body).ok_or_else(|| CmdError::not_found("face body"))?;
                                let info = cad_kernel::face_info(&b.solid, f.tag).ok_or_else(|| CmdError::not_found("face"))?;
                                (origin, normal) = (info.centroid, info.normal);
                            }
                            _ => return Err(CmdError::bad("section plane must be a name or {\"face\": selector}").with_hint(SECTION_HINT)),
                        },
                        "normal" => normal = parse_dir(val)?,
                        "origin" => origin = self.p3_mm(parse_point(val)?),
                        "offset" => {
                            let q: Qty = serde_json::from_value(val.clone()).map_err(|e| CmdError::bad(e.to_string()))?;
                            offset = self.eval_length(&q)?;
                        }
                        "flip" => flip = val.as_bool().unwrap_or(false),
                        _ => return Err(CmdError::bad(format!("unknown section field \"{k}\"")).with_hint(SECTION_HINT)),
                    }
                }
            }
            _ => return Err(CmdError::bad("invalid section").with_hint(SECTION_HINT)),
        }
        let p = origin + normal * offset;
        Ok(ClipPlane::new(p, if flip { -normal } else { normal }))
    }

    pub(crate) fn section_spec(&self, v: &Value) -> CmdResult<SectionSpec> {
        if let Some(list) = v.get("planes") {
            let arr = list.as_array().filter(|a| (1..=3).contains(&a.len())).ok_or_else(|| CmdError::bad("planes: 1 to 3 plane specs").with_hint(SECTION_HINT))?;
            let mode = match v.get("mode").and_then(|m| m.as_str()) {
                None | Some("keep_inside") => SectionMode::KeepInside,
                Some("cut_corner") => SectionMode::CutCorner,
                Some(m) => return Err(CmdError::bad(format!("unknown section mode \"{m}\"")).with_hint(SECTION_HINT)),
            };
            return Ok(SectionSpec { planes: arr.iter().map(|p| self.section_plane(p)).collect::<CmdResult<_>>()?, mode });
        }
        Ok(SectionSpec::single(self.section_plane(v)?))
    }

    /// Colour the scene's body triangles (they come first, body by body, in
    /// mesh order) with a print-check overlay.
    pub(crate) fn apply_overlay(&self, scene: &mut Scene, v: &Value) -> CmdResult<Value> {
        let (kind, extra) = match v {
            Value::String(s) => (s.as_str(), None),
            Value::Object(o) => (o.get("type").and_then(|t| t.as_str()).unwrap_or(""), Some(v.clone())),
            _ => ("", None),
        };
        let kind = match kind {
            "overhang" | "overhangs" => OverlayKind::Overhang,
            "thickness" | "wall_thickness" => OverlayKind::Thickness,
            _ => return Err(CmdError::bad("overlay must be \"overhang\" or \"thickness\" (or {\"type\": .., \"build_direction\", \"overhang_angle\", \"min_wall\"})")),
        };
        let mut args = serde_json::json!({});
        if let Some(Value::Object(o)) = extra {
            for (k, val) in o {
                if k != "type" {
                    args[k] = val;
                }
            }
        }
        let pc: super::params::PrintCheck = serde_json::from_value(args).map_err(|e| CmdError::bad(format!("overlay: {e}")))?;
        let s = self.print_settings(&super::settings::common!(pc))?;
        let mut i = 0;
        for b in &self.state().bodies {
            let r = analyze(&b.solid, &s);
            for c in overlay_colors(&b.solid, &r, kind, &s) {
                if let (Some(c), Some(t)) = (c, scene.tris.get_mut(i)) {
                    t.1 = c;
                }
                i += 1;
            }
        }
        let legend = match kind {
            OverlayKind::Overhang => cad_inspect::print::palette::overhang_legend(s.overhang_angle_deg),
            OverlayKind::Thickness => cad_inspect::print::palette::thickness_legend(s.min_wall),
        };
        Ok(Value::Array(legend.into_iter().map(|(c, l)| serde_json::json!({"rgb": c, "meaning": l})).collect()))
    }

    /// Clip the scene and add caps / hatching. Returns the cap area (mm²).
    pub(crate) fn apply_section(&self, scene: &mut Scene, spec: &SectionSpec) -> f64 {
        let tris = std::mem::take(&mut scene.tris);
        for (t, c) in tris {
            scene.tris.extend(clip_triangle(t, spec).into_iter().map(|p| (p, c)));
        }
        let lines = std::mem::take(&mut scene.lines);
        for (pl, c, w, top) in lines {
            if top {
                scene.lines.push((pl, c, w, top));
            } else {
                scene.lines.extend(clip_polyline(&pl, spec).into_iter().map(|p| (p, c, w, top)));
            }
        }
        let mut area = 0.0;
        for b in &self.state().bodies {
            let diag = b.solid.mesh.bbox().diagonal();
            for cap in body_caps(&b.solid.mesh, spec) {
                area += cap.area;
                scene.tris.extend(cap.triangles.iter().map(|t| (*t, CAP)));
                let bounds = SectionSpec { planes: spec.cap_bounds(cap.plane), mode: SectionMode::KeepInside };
                for l in &cap.loops {
                    let mut closed = l.clone();
                    closed.push(l[0]);
                    scene.lines.extend(clip_polyline(&closed, &bounds).into_iter().map(|p| (p, HATCH, 1.4, false)));
                }
                for s in hatch_lines(&cap, spec, (diag / 50.0).max(0.2)) {
                    scene.lines.push((s.to_vec(), HATCH, 0.8, false));
                }
            }
        }
        area
    }
}
