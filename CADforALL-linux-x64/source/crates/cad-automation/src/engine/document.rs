//! Document-level commands: new / open / save / info / units / studio.

use super::Ctx;
use crate::protocol::args::FeatureRef;
use crate::protocol::command::{NewDocument, PathArg, SaveArgs, SetResolution, SetUnits, StudioArg};
use crate::protocol::{CmdError, CmdResult, ErrorCode, PROTOCOL_VERSION};
use cad_core::{AngleUnit, BBox3, LengthUnit};
use cad_model::document::DocumentUnits;
use cad_model::regen::Body;
use cad_model::{Document, Session};
use serde_json::{json, Value};

pub fn parse_length_unit(s: &str) -> CmdResult<LengthUnit> {
    let t = s.trim().to_ascii_lowercase();
    let t = match t.as_str() {
        "millimeter" | "millimeters" | "millimetre" | "millimetres" => "mm",
        "centimeter" | "centimeters" | "centimetre" => "cm",
        "meter" | "meters" | "metre" | "metres" => "m",
        "inch" | "inches" => "in",
        "foot" | "feet" => "ft",
        other => other,
    };
    LengthUnit::from_suffix(t).ok_or_else(|| CmdError::invalid(format!("unknown length unit \"{s}\"")).with_hint("use mm, cm, m, in or ft"))
}

pub fn parse_angle_unit(s: &str) -> CmdResult<AngleUnit> {
    match s.trim().to_ascii_lowercase().as_str() {
        "deg" | "degree" | "degrees" => Ok(AngleUnit::Degree),
        "rad" | "radian" | "radians" => Ok(AngleUnit::Radian),
        _ => Err(CmdError::invalid(format!("unknown angle unit \"{s}\"")).with_hint("use deg or rad")),
    }
}

pub fn angle_suffix(a: AngleUnit) -> &'static str {
    a.suffix()
}

fn bbox_json(c: &Ctx, b: &BBox3) -> Value {
    if b.is_empty() {
        return Value::Null;
    }
    json!({"min": c.pt(b.min), "max": c.pt(b.max), "size": c.pt(b.size())})
}

impl Ctx<'_> {
    fn ensure_replace_allowed(&self, what: &str) -> CmdResult<()> {
        if self.engine.allow_replace_document {
            return Ok(());
        }
        Err(CmdError::new(ErrorCode::Unsupported, format!("{what} is not allowed over the live link (it would replace the user's open document)"))
            .with_hint("ask the user to open/create the document in the GUI, or use cadforall-cli without --live"))
    }

    pub fn new_document(&mut self, a: NewDocument) -> CmdResult<Value> {
        self.ensure_replace_allowed("new_document")?;
        let mut doc = Document::new(a.name.unwrap_or_else(|| "Untitled".into()));
        if let Some(u) = a.units {
            doc.units.length = parse_length_unit(&u)?;
        }
        *self.session = Session::new(doc);
        self.engine.studio = None;
        self.info()
    }

    pub fn open(&mut self, a: PathArg) -> CmdResult<Value> {
        self.ensure_replace_allowed("open")?;
        let p = self.engine.path(&a.path);
        let s = Session::open(p.clone()).map_err(|e| CmdError::io(format!("cannot open {}: {e}", p.display())))?;
        *self.session = s;
        self.engine.studio = None;
        self.info()
    }

    pub fn save(&mut self, a: SaveArgs) -> CmdResult<Value> {
        let p = a.path.map(|p| self.engine.path(&p));
        if p.is_none() && self.session.path.is_none() {
            return Err(CmdError::invalid("the document has no file path yet").with_hint("pass \"path\": \"name.cadfa\""));
        }
        self.session.save(p).map_err(|e| CmdError::io(format!("save failed: {e}")))?;
        Ok(json!({"saved": self.session.path.as_ref().map(|p| p.display().to_string())}))
    }

    pub fn set_units(&mut self, a: SetUnits) -> CmdResult<Value> {
        let mut u = self.session.doc.units.clone();
        if let Some(l) = &a.length {
            u.length = parse_length_unit(l)?;
        }
        if let Some(an) = &a.angle {
            u.angle = parse_angle_unit(an)?;
        }
        let units = DocumentUnits { length: u.length, angle: u.angle };
        self.session.edit("Change units", |d| d.units = units);
        Ok(json!({"length": u.length.suffix(), "angle": u.angle.suffix()}))
    }

    pub fn set_resolution(&mut self, a: SetResolution) -> CmdResult<Value> {
        use cad_model::{ModelResolution, ResolutionPreset};
        let cur = self.session.doc.resolution;
        let custom = a.chord_tol.is_some() || a.angle_tol.is_some();
        let preset = match &a.preset {
            Some(p) => ResolutionPreset::parse(p).ok_or_else(|| {
                CmdError::invalid(format!("unknown resolution preset {p:?}")).with_hint("use coarse, normal, fine, ultra or custom (with chord_tol / angle_tol)")
            })?,
            None if custom => ResolutionPreset::Custom,
            None => return Err(CmdError::invalid("give \"preset\" or chord_tol / angle_tol")),
        };
        let mut r = ModelResolution { preset, ..cur };
        if let Some(c) = a.chord_tol {
            if !(c.is_finite() && c > 0.0) {
                return Err(CmdError::invalid("chord_tol must be a positive number of mm"));
            }
            r.chord_mm = c.max(cad_kernel::resolution::MIN_CHORD_TOL);
        }
        if let Some(d) = a.angle_tol {
            if !(d.is_finite() && d > 0.0) {
                return Err(CmdError::invalid("angle_tol must be a positive number of degrees"));
            }
            r.angle_deg = d.clamp(0.3, 45.0);
        }
        let t = std::time::Instant::now();
        self.session.set_resolution(r);
        let tris: usize = self.state().bodies.iter().map(|b| b.solid.mesh.triangles.len()).sum();
        Ok(json!({"resolution": resolution_json(&r), "triangles": tris, "regen_ms": t.elapsed().as_millis() as u64}))
    }

    pub fn set_active_studio(&mut self, a: StudioArg) -> CmdResult<Value> {
        let doc = &self.session.doc;
        let found = match &a.studio {
            FeatureRef::Id(n) => doc.studios.iter().find(|s| s.id.0 == *n),
            FeatureRef::Name(n) => doc.studios.iter().find(|s| s.name.eq_ignore_ascii_case(n) || s.id.0.to_string() == *n),
        };
        let st = found.ok_or_else(|| CmdError::not_found(format!("no part studio {:?}", a.studio)))?;
        self.engine.studio = Some(st.id);
        Ok(json!({"active_studio": {"id": st.id.0, "name": st.name}}))
    }

    pub fn body_json(&self, b: &Body, name: &str) -> Value {
        let mp = cad_kernel::mass_properties(&b.solid, 1.0);
        json!({
            "id": b.id.0,
            "name": name,
            "volume": self.vol(mp.volume),
            "area": self.area(mp.area),
            "centroid": self.pt(mp.centroid),
            "bbox": bbox_json(self, &b.solid.bbox()),
            "faces": b.solid.faces.len(),
            "edges": b.solid.edges.len(),
            "last_feature": b.last_feature.0,
        })
    }

    pub fn bodies_json(&self) -> Vec<Value> {
        let names = self.body_names();
        self.state().bodies.iter().zip(names).map(|(b, (_, n))| self.body_json(b, &n)).collect()
    }

    pub fn info(&mut self) -> CmdResult<Value> {
        let s = &*self.session;
        let studio = self.studio()?;
        let features: Vec<Value> = studio.features.iter().map(|f| self.feature_summary(f)).collect();
        let mut all = BBox3::EMPTY;
        for b in &self.state().bodies {
            all = all.union(&b.solid.bbox());
        }
        Ok(json!({
            "protocol": PROTOCOL_VERSION,
            "name": s.doc.name,
            "path": s.path.as_ref().map(|p| p.display().to_string()),
            "dirty": s.is_dirty(),
            "units": {"length": s.doc.units.length.suffix(), "angle": angle_suffix(s.doc.units.angle)},
            "resolution": resolution_json(&s.doc.resolution),
            "active_studio": {"id": studio.id.0, "name": studio.name},
            "studios": s.doc.studios.iter().map(|st| json!({"id": st.id.0, "name": st.name, "features": st.features.len()})).collect::<Vec<_>>(),
            "assemblies": s.doc.assemblies.iter().map(|a| a.name.clone()).collect::<Vec<_>>(),
            "drawings": s.doc.drawings.iter().map(|d| d.name.clone()).collect::<Vec<_>>(),
            "variables": self.variables_json(),
            "features": features,
            "rollback_index": studio.rollback,
            "bodies": self.bodies_json(),
            "bbox": bbox_json(self, &all),
            "can_undo": s.history.can_undo(),
            "can_redo": s.history.can_redo(),
            "tolerance_note": format!("lengths in {}, areas {}², volumes {}³; values rounded to 6 decimals", s.doc.units.length.suffix(), s.doc.units.length.suffix(), s.doc.units.length.suffix()),
        }))
    }
}

/// JSON form of a model resolution.
pub fn resolution_json(r: &cad_model::ModelResolution) -> Value {
    let k = r.to_kernel();
    json!({
        "preset": r.preset.label().to_ascii_lowercase(),
        "summary": r.summary(),
        "chord_tol": if r.preset == cad_model::ResolutionPreset::Custom { json!(r.chord_mm) } else { Value::Null },
        "angle_tol": k.angle_tol.to_degrees(),
    })
}
