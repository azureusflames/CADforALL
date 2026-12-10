//! `add_image_underlay`: put a reference picture on a sketch plane (ADR-031).

use crate::engine::Ctx;
use crate::protocol::args::{FeatureRef, P2};
use crate::protocol::{CmdError, CmdResult};
use base64::Engine;
use cad_core::DVec2;
use cad_model::feature::FeatureKind;
use cad_sketch::underlay::ImageUnderlay;
use serde::Deserialize;
use serde_json::{json, Value};

/// Two picture points that are really `distance` apart.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Calibration {
    pub points: [P2; 2],
    pub distance: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddImageUnderlay {
    /// Sketch id or name (default: the last sketch).
    #[serde(default)]
    pub sketch: Option<FeatureRef>,
    /// PNG/JPEG file path (relative to the script) …
    #[serde(default)]
    pub path: Option<String>,
    /// … or the file bytes base64-encoded.
    #[serde(default)]
    pub base64: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    /// Width of the picture (document units), default 100 mm.
    #[serde(default)]
    pub width: Option<f64>,
    /// Centre of the picture (sketch coordinates), default [0, 0].
    #[serde(default)]
    pub center: Option<P2>,
    /// Degrees CCW.
    #[serde(default)]
    pub rotation: f64,
    /// 0..1, default 0.6.
    #[serde(default)]
    pub opacity: Option<f32>,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub show_outside_edit: bool,
    /// Scale so that two points (sketch coordinates after placement) are `distance` apart.
    #[serde(default)]
    pub calibrate: Option<Calibration>,
}

impl Ctx<'_> {
    pub fn add_image_underlay(&mut self, a: AddImageUnderlay) -> CmdResult<Value> {
        let id = self.sketch_id(a.sketch.as_ref())?;
        let FeatureKind::Sketch(mut def) = self.feature(id)?.kind.clone() else {
            return Err(CmdError::invalid(format!("feature {} is not a sketch", id.0)));
        };
        let (bytes, default_name) = match (&a.path, &a.base64) {
            (Some(p), None) => {
                let path = self.engine.path(p);
                let b = std::fs::read(&path).map_err(|e| CmdError::io(format!("cannot read {}: {e}", path.display())))?;
                (b, path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "image".into()))
            }
            (None, Some(b)) => {
                let b = base64::engine::general_purpose::STANDARD.decode(b.trim()).map_err(|e| CmdError::invalid(format!("bad base64: {e}")))?;
                (b, "image".to_string())
            }
            _ => return Err(CmdError::bad("give exactly one of \"path\" or \"base64\"")),
        };
        let k = self.lu().to_mm();
        let p = |v: P2| DVec2::new(v[0] * k, v[1] * k);
        let uid = def.sketch.alloc_id();
        let name = a.name.clone().unwrap_or(default_name);
        let width = a.width.unwrap_or(100.0 / k) * k;
        let (mut u, warning) =
            ImageUnderlay::from_bytes(uid, &name, bytes, width, p(a.center.unwrap_or([0.0, 0.0]))).map_err(|e| CmdError::invalid(e.to_string()))?;
        u.rotate_about_center(a.rotation.to_radians());
        if let Some(o) = a.opacity {
            u.opacity = o.clamp(0.0, 1.0);
        }
        u.locked = a.locked;
        u.show_outside_edit = a.show_outside_edit;
        if let Some(c) = &a.calibrate {
            u.calibrate(p(c.points[0]), p(c.points[1]), c.distance * k).map_err(|e| CmdError::invalid(e.to_string()))?;
        }
        let out = self.underlay_json(&u);
        def.sketch.underlays.push(u);
        let studio = self.studio_id()?;
        self.session.update_feature(studio, id, FeatureKind::Sketch(def));
        let mut v = json!({"sketch": id.0, "underlay": out});
        if let Some(w) = warning {
            v["warning"] = json!(w);
        }
        Ok(v)
    }

    pub fn underlay_json(&self, u: &ImageUnderlay) -> Value {
        let c = u.corners();
        let l = |x: f64| self.len(x);
        json!({"id": u.id, "name": u.name, "pixels": [u.width_px, u.height_px], "bytes": u.data.len(),
               "size": [l(u.size().x), l(u.size().y)], "corners": c.iter().map(|p| json!([l(p.x), l(p.y)])).collect::<Vec<_>>(),
               "rotation": (u.rotation.to_degrees() * 1e6).round() / 1e6, "opacity": u.opacity, "locked": u.locked,
               "visible": u.visible, "show_outside_edit": u.show_outside_edit})
    }
}
